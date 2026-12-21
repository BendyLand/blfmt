use std::borrow::Cow;
use std::fmt::Write;
use tree_sitter::{Node, Tree};
use crate::{ast, ast_utils, c_format, comment_utils, options, preproc_utils, spacing_utils, utils};

pub struct CAst;

const CTX: CAst = CAst;

impl ast::AstLang for CAst {
    const IS_CPP: bool = false;
    const LANG: &'static str = "c";

    fn parse_wrapped_block(&self, wrapped: &str) -> Tree {
        c_format::parse_existing_c_file(wrapped)
    }

    fn handle_null<'a>(&self, node: Node, src: &'a str) -> &'a str {
        node.utf8_text(src.as_bytes()).unwrap_or("NULL")
    }

    fn dispatch_node<'a>(&self, node: Node, src: &'a str) -> Option<Cow<'a, str>> {
        match node.grammar_name() {
            "macro_type_specifier" => Some(Cow::Owned(handle_macro_type_specifier(node, src))),
            "generic_expression" => Some(Cow::Owned(ast::handle_generic_expression(&CTX, node, src))),
            "linkage_specification" => Some(Cow::Owned(ast::handle_linkage_specification(&CTX, node, src))),
            _ => None,
        }
    }
}

pub fn traverse_c_ast(ast_tree: &Tree, src: &str, style: utils::Style) -> String {
    traverse_c_ast_with_width(ast_tree, src, style, options::DEFAULT_C_MAX_WIDTH)
}

pub fn traverse_c_ast_with_width(ast_tree: &Tree, src: &str, style: utils::Style, max_width: usize) -> String {
    let root = ast_tree.root_node();
    let mut result = String::with_capacity(src.len() + src.len() / 8 + 64);
    let mut last_group_kind = "";
    let mut pending_incomplete_decl = false;
    let mut skip_until_byte: usize = 0;
    for child in root.children(&mut root.walk()) {
        if child.start_byte() < skip_until_byte {
            continue;
        }
        match child.grammar_name() {
            "preproc_include" => {
                pending_incomplete_decl = false;
                if last_group_kind != "preproc_include" { result += "\n"; }
                let preproc_include = ast::handle_preproc_include(child, src);
                let _ = write!(result, "{}\n", preproc_include);
                last_group_kind = "preproc_include";
            },
            "declaration" => {
                if let Some((mut recovered, end_b)) =
                    ast_utils::try_recover_attributed_init_decl(&CTX, child, root.end_byte(), src)
                {
                    skip_until_byte = end_b;
                    if recovered.contains(" *") {
                        recovered = spacing_utils::remove_pointer_spaces_owned(recovered);
                    }
                    if pending_incomplete_decl {
                        ast_utils::merge_incomplete_decl_into_result(&mut result, &recovered);
                    } else {
                        if last_group_kind.contains("preproc") {
                            result += "\n";
                        }
                        let _ = write!(result, "{}\n", recovered);
                    }
                    pending_incomplete_decl = false;
                    last_group_kind = "declaration";
                    continue;
                }
                let missing_semi = ast_utils::node_has_missing_semicolon(child);
                let mut declaration = ast::handle_declaration(&CTX, child, src);
                if declaration.contains(" *") { declaration = spacing_utils::remove_pointer_spaces_owned(declaration); }
                if pending_incomplete_decl {
                    ast_utils::merge_incomplete_decl_into_result(&mut result, &declaration);
                } else {
                    if last_group_kind.contains("preproc") { result += "\n"; }
                    let _ = write!(result, "{}\n", declaration);
                }
                pending_incomplete_decl = missing_semi;
                last_group_kind = "declaration";
            },
            "function_definition" => {
                let function_definition = ast::handle_function_definition(&CTX, child, src);
                if pending_incomplete_decl {
                    ast_utils::merge_incomplete_decl_into_result(&mut result, &function_definition);
                    result += "\n";
                    pending_incomplete_decl = false;
                } else {
                    if last_group_kind != "function_definition" { result += "\n"; }
                    let _ = write!(result, "{}\n\n", function_definition);
                }
                last_group_kind = "function_definition";
            },
            "expression_statement" => {
                let missing_semi = ast_utils::node_has_missing_semicolon(child);
                let expression_statement = ast::handle_expression_statement(&CTX, child, src);
                if pending_incomplete_decl {
                    ast_utils::merge_incomplete_decl_into_result(&mut result, &expression_statement);
                    pending_incomplete_decl = missing_semi;
                } else {
                    let _ = write!(result, "{}\n\n", expression_statement);
                    pending_incomplete_decl = missing_semi;
                    last_group_kind = "expression_statement";
                }
            },
            "compound_statement" => {
                let compound_statement = ast::handle_compound_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", compound_statement);
                last_group_kind = "compound_statement";
            },
            "if_statement" => {
                let if_statement = ast::handle_if_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", if_statement);
                last_group_kind = "if_statement";
            },
            "switch_statement" => {
                let switch_statement = ast::handle_switch_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", switch_statement);
                last_group_kind = "switch_statement";
            },
            "continue_statement" => {
                let continue_statement = "continue;\n";
                result += continue_statement;
                last_group_kind = "continue_statement";
            },
            "break_statement" => {
                let break_statement = "break;\n";
                result += break_statement;
                last_group_kind = "break_statement";
            },
            "return_statement" => {
                let return_statement = ast::handle_return_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", return_statement);
                last_group_kind = "return_statement";
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, child, src);
                if !result.trim().is_empty() && comment_utils::trailing_comment_gap(child.start_byte(), src).is_some() {
                    comment_utils::append_comment_to_result(&mut result, &comment, child.start_byte(), src, "", "\n", true);
                } else {
                    if last_group_kind == "declaration" || last_group_kind == "preproc_include" {
                        result += "\n";
                    }
                    let _ = write!(result, "{}\n", comment);
                    last_group_kind = "comment";
                }
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, child, src);
                let _ = write!(result, "{}\n\n", error);
                last_group_kind = "ERROR";
            },
            "type_definition" => {
                if last_group_kind.contains("preproc") { result += "\n"; }
                let type_definition = ast::handle_type_definition(&CTX, child, src);
                let _ = write!(result, "{}\n\n", type_definition);
                last_group_kind = "type_definition";
            },
            "struct_specifier" => {
                let struct_specifier = ast::handle_struct_specifier(&CTX, child, src);
                let _ = write!(result, "{};\n\n", struct_specifier.trim_end());
                last_group_kind = "struct_specifier";
            },
            "union_specifier" => {
                let union_specifier = ast::handle_union_specifier(&CTX, child, src);
                let _ = write!(result, "{};\n\n", union_specifier.trim_end());
                last_group_kind = "union_specifier";
            },
            "enum_specifier" => {
                let enum_specifier = ast::handle_enum_specifier(&CTX, child, src);
                let _ = write!(result, "{};\n\n", enum_specifier.trim_end());
                last_group_kind = "enum_specifier";
            },
            "preproc_def" => {
                if !last_group_kind.is_empty()
                    && last_group_kind != "comment"
                    && last_group_kind != "declaration"
                    && (!last_group_kind.contains("preproc") || last_group_kind == "preproc_include" || last_group_kind == "preproc_call")
                {
                    result += "\n";
                }
                let (preproc_def, end_b) = preproc_utils::consume_define_node(child, src);
                skip_until_byte = end_b;
                let _ = write!(result, "{}\n", preproc_def);
                last_group_kind = "preproc_def";
            },
            "preproc_ifdef" => {
                let preproc_ifdef = ast::handle_preproc_ifdef(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_ifdef);
                last_group_kind = "preproc_ifdef";
            },
            "preproc_if" => {
                let preproc_if = ast::handle_preproc_if(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_if);
                last_group_kind = "preproc_if";
            },
            "preproc_elif" => {
                let preproc_elif = ast::handle_preproc_elif(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_elif);
                last_group_kind = "preproc_elif";
            },
            "preproc_elifdef" => {
                let preproc_elifdef = ast::handle_preproc_elifdef(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_elifdef);
                last_group_kind = "preproc_elifdef";
            },
            "preproc_function_def" => {
                if !last_group_kind.is_empty()
                    && last_group_kind != "comment"
                    && last_group_kind != "declaration"
                    && (!last_group_kind.contains("preproc") || last_group_kind == "preproc_include" || last_group_kind == "preproc_call")
                {
                    result += "\n";
                }
                let (preproc_function_def, end_b) = preproc_utils::consume_define_node(child, src);
                skip_until_byte = end_b;
                let _ = write!(result, "{}\n", preproc_function_def);
                last_group_kind = "preproc_function_def";
            },
            "preproc_call" => {
                let preproc_call = ast::handle_preproc_call(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_call);
                last_group_kind = "preproc_call";
            },
            "sized_type_specifier" => {
                let sized_type_specifier = ast::handle_sized_type_specifier(&CTX, child, src);
                let _ = write!(result, "{}\n\n", sized_type_specifier);
                last_group_kind = "sized_type_specifier";
            },
            "declaration_list" => {
                let declaration_list = ast::handle_declaration_list(&CTX, child, src);
                let _ = write!(result, "{}\n\n", declaration_list);
                last_group_kind = "declaration_list";
            },
            "linkage_specification" => {
                pending_incomplete_decl = false;
                let linkage_specification = ast::handle_linkage_specification(&CTX, child, src);
                let _ = write!(result, "{}\n\n", linkage_specification);
                last_group_kind = "linkage_specification";
            },
            "macro_type_specifier" => {
                pending_incomplete_decl = false;
                if last_group_kind.contains("preproc") {
                    result += "\n";
                }
                let macro_type_specifier = handle_macro_type_specifier(child, src);
                let has_semi = child
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    let _ = write!(result, "{};\n\n", macro_type_specifier);
                } else {
                    let _ = write!(result, "{}\n\n", macro_type_specifier);
                }
                last_group_kind = "macro_type_specifier";
            },
            "for_statement" => {
                let for_statement = ast::handle_for_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", for_statement);
                last_group_kind = "for_statement";
            },
            "while_statement" => {
                let while_statement = ast::handle_while_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", while_statement);
                last_group_kind = "while_statement";
            },
            "do_statement" => {
                let do_statement = ast::handle_do_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", do_statement);
                last_group_kind = "do_statement";
            },
            "labeled_statement" => {
                let labeled_statement = ast::handle_labeled_statement(&CTX, child, src);
                let _ = write!(result, "{}\n", labeled_statement);
                last_group_kind = "labeled_statement";
            },
            "attributed_statement" => {
                let attributed_statement = ast::handle_attributed_statement(&CTX, child, src);
                let _ = write!(result, "{}\n", attributed_statement);
                last_group_kind = "attributed_statement";
            },
            "goto_statement" => {
                let goto_statement = ast::handle_goto_statement(&CTX, child, src);
                let _ = write!(result, "{}\n", goto_statement);
                last_group_kind = "goto_statement";
            },
            "case_statement" => {
                let case_statement = ast::handle_case_statement(&CTX, child, src);
                let _ = write!(result, "{}\n", case_statement);
                last_group_kind = "case_statement";
            },
            "seh_try_statement" => {
                let seh_try_statement = ast::handle_seh_try_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", seh_try_statement);
                last_group_kind = "seh_try_statement";
            },
            "seh_leave_statement" => {
                let seh_leave_statement = ast::handle_seh_leave_statement(&CTX, child, src);
                let _ = write!(result, "{}\n", seh_leave_statement);
                last_group_kind = "seh_leave_statement";
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, child, src);
                let _ = write!(result, "{}\n", identifier);
                last_group_kind = "identifier";
            },
            "primitive_type" => {
                let primitive_type = ast::handle_primitive_type(child, src);
                let _ = write!(result, "{} ", primitive_type);
                last_group_kind = "primitive_type";
            },
            "preproc_else" => {
                let preproc_else = ast::handle_preproc_else(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_else);
                last_group_kind = "preproc_else";
            },
            "#endif" => {
                if !child.is_missing() {
                    result += "#endif\n\n";
                    last_group_kind = "preproc_ifdef";
                }
            },
            "}" => {
                if !child.is_missing() {
                    result += "}\n\n";
                    last_group_kind = "}";
                }
            },
            ";" => (), // handled in functions above
            _ => {
                eprintln!("Unknown c grammar name 1: {}\n", &child.grammar_name());
                std::process::exit(1);
            },
        }
    }
    if result.is_empty() {
        panic!("Fatal: Unable to parse language grammar");
    }
    utils::post_process_formatted_code(result, style, max_width, false)
}

fn handle_macro_type_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => result += ast::handle_identifier(&CTX, node, src),
            "(" => result += "(",
            ")" => result += ")",
            "," => result += ", ",
            "type_descriptor" => result += ast::handle_type_descriptor(&CTX, node, src).as_str(),
            "number_literal" => result += ast::handle_number_literal(node, src),
            "string_literal" => result += &ast::handle_string_literal(&CTX, node, src),
            "binary_expression" => result += ast::handle_binary_expression(&CTX, node, src).as_str(),
            "call_expression" => result += ast::handle_call_expression(&CTX, node, src).as_str(),
            "ERROR" => {
                let raw_err = ast::handle_error(&CTX, node, src);
                let spaced = ast_utils::normalize_inline_error_chunk(&raw_err);
                ast_utils::append_error_token(&mut result, &spaced, node.end_byte(), src);
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (c macro_type_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}
