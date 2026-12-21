use std::borrow::Cow;
use std::fmt::Write;
use tree_sitter::{Node, Tree};
use crate::{ast, ast_utils, comment_utils, cpp_format, preproc_utils, spacing_utils, utils};

pub struct CppAst;

const CTX: CppAst = CppAst;

impl ast::AstLang for CppAst {
    const IS_CPP: bool = true;
    const LANG: &'static str = "cpp";

    fn parse_wrapped_block(&self, wrapped: &str) -> Tree {
        cpp_format::parse_existing_cpp_file(wrapped)
    }

    fn handle_null<'a>(&self, node: Node, src: &'a str) -> &'a str {
        handle_null(node, src)
    }

    fn dispatch_node<'a>(&self, node: Node, src: &'a str) -> Option<Cow<'a, str>> {
        match node.grammar_name() {
            "abstract_reference_declarator" => Some(Cow::Owned(handle_abstract_reference_declarator(node, src))),
            "access_specifier" => Some(Cow::Owned(handle_access_specifier(node, src))),
            "alias_declaration" => Some(Cow::Owned(handle_alias_declaration(node, src))),
            "base_class_clause" => Some(Cow::Owned(handle_base_class_clause(node, src))),
            "class_specifier" => Some(Cow::Owned(handle_class_specifier(node, src))),
            "co_await_expression" => Some(Cow::Owned(handle_co_await_expression(node, src))),
            "co_return_statement" => Some(Cow::Owned(handle_co_return_statement(node, src))),
            "co_yield_statement" => Some(Cow::Owned(handle_co_yield_statement(node, src))),
            "compound_requirement" => Some(Cow::Owned(handle_compound_requirement(node, src))),
            "concept_definition" => Some(Cow::Owned(handle_concept_definition(node, src))),
            "condition_clause" => Some(Cow::Owned(handle_condition_clause(node, src))),
            "constraint_conjunction" => Some(Cow::Owned(handle_constraint_conjunction(node, src))),
            "constraint_disjunction" => Some(Cow::Owned(handle_constraint_disjunction(node, src))),
            "decltype" => Some(Cow::Owned(handle_decltype(node, src))),
            "default_method_clause" => Some(Cow::Owned(handle_default_method_clause(node, src))),
            "delete_expression" => Some(Cow::Owned(handle_delete_expression(node, src))),
            "delete_method_clause" => Some(Cow::Owned(handle_delete_method_clause(node, src))),
            "dependent_name" => Some(Cow::Owned(handle_dependent_name(node, src))),
            "dependent_type" => Some(Cow::Owned(handle_dependent_type(node, src))),
            "destructor_name" => Some(Cow::Owned(handle_destructor_name(node, src))),
            "explicit_function_specifier" => Some(Cow::Owned(handle_explicit_function_specifier(node, src))),
            "field_initializer_list" => Some(Cow::Owned(handle_field_initializer_list(node, src))),
            "fold_expression" => Some(Cow::Owned(handle_fold_expression(node, src))),
            "for_range_loop" => Some(Cow::Owned(handle_for_range_loop(node, src))),
            "friend_declaration" => Some(Cow::Owned(handle_friend_declaration(node, src))),
            "generic_expression" => Some(Cow::Owned(ast::handle_generic_expression(&CTX, node, src))),
            "lambda_default_capture" => Some(Cow::Borrowed(handle_lambda_default_capture(node, src))),
            "lambda_expression" => Some(Cow::Owned(handle_lambda_expression(node, src))),
            "linkage_specification" => Some(Cow::Owned(ast::handle_linkage_specification(&CTX, node, src))),
            "namespace_alias_definition" => Some(Cow::Owned(handle_namespace_alias_definition(node, src))),
            "namespace_definition" => Some(Cow::Owned(handle_namespace_definition(node, src))),
            "new_declarator" => Some(Cow::Owned(handle_new_declarator(node, src))),
            "new_expression" => Some(Cow::Owned(handle_new_expression(node, src))),
            "noexcept" => Some(Cow::Owned(ast::handle_noexcept(&CTX, node, src))),
            "operator_cast" => Some(Cow::Owned(handle_operator_cast(node, src))),
            "operator_name" => Some(Cow::Owned(handle_operator_name(node, src))),
            "optional_parameter_declaration" => Some(Cow::Owned(handle_optional_parameter_declaration(node, src))),
            "parameter_pack_expansion" => Some(Cow::Owned(handle_parameter_pack_expansion(node, src))),
            "placeholder_type_specifier" => Some(Cow::Owned(handle_placeholder_type_specifier(node, src))),
            "pointer_type_declarator" => Some(Cow::Owned(handle_pointer_type_declarator(node, src))),
            "pure_virtual_clause" => Some(Cow::Owned(handle_pure_virtual_clause(node, src))),
            "qualified_identifier" => Some(handle_qualified_identifier(node, src)),
            "ref_qualifier" => Some(Cow::Borrowed(handle_ref_qualifier(node, src))),
            "reference_declarator" => Some(Cow::Owned(handle_reference_declarator(node, src))),
            "requirement_seq" => Some(Cow::Owned(handle_requirement_seq(node, src))),
            "requires_clause" => Some(Cow::Owned(handle_requires_clause(node, src))),
            "requires_expression" => Some(Cow::Owned(handle_requires_expression(node, src))),
            "simple_requirement" => Some(Cow::Owned(handle_simple_requirement(node, src))),
            "static_assert_declaration" => Some(Cow::Owned(handle_static_assert_declaration(node, src))),
            "structured_binding_declarator" => Some(Cow::Owned(handle_structured_binding_declarator(node, src))),
            "subscript_argument_list" => Some(Cow::Owned(handle_subscript_argument_list(node, src))),
            "template_declaration" => Some(Cow::Owned(handle_template_declaration(node, src))),
            "template_function" => Some(Cow::Owned(handle_template_function(node, src))),
            "template_instantiation" => Some(Cow::Owned(handle_template_instantiation(node, src))),
            "template_method" => Some(Cow::Owned(handle_template_method(node, src))),
            "template_template_parameter_declaration" => Some(Cow::Owned(handle_template_template_parameter_declaration(node, src))),
            "template_type" => Some(Cow::Owned(handle_template_type(node, src))),
            "throw_specifier" => Some(Cow::Owned(handle_throw_specifier(node, src))),
            "throw_statement" => Some(Cow::Owned(handle_throw_statement(node, src))),
            "trailing_return_type" => Some(Cow::Owned(handle_trailing_return_type(node, src))),
            "try_statement" => Some(Cow::Owned(handle_try_statement(node, src))),
            "type_requirement" => Some(Cow::Owned(handle_type_requirement(node, src))),
            "using_declaration" => Some(Cow::Owned(handle_using_declaration(node, src))),
            "user_defined_literal" => Some(Cow::Borrowed(handle_user_defined_literal(node, src))),
            "variadic_parameter_declaration" => Some(Cow::Owned(handle_variadic_parameter_declaration(node, src))),
            "virtual_specifier" => Some(Cow::Borrowed(handle_virtual_specifier(node, src))),
            _ => None,
        }
    }

    fn handle_function_declarator_subnode(
        &self,
        subnode: Node,
        src: &str,
        temp: &mut String,
    ) -> bool {
        match subnode.grammar_name() {
            "~" => *temp += "~",
            "()" => *temp += "()",
            "::" => {
                if subnode.is_missing() {
                    if !temp.is_empty() && !temp.ends_with(' ') {
                        *temp += " ";
                    }
                } else {
                    *temp += "::";
                }
            },
            "<<" => *temp += "operator<<",
            ">>" => *temp += "operator>>",
            "^" => *temp += "operator^",
            "&" => *temp += "operator&",
            "<" => *temp += "operator<",
            "<=" => *temp += "operator<=",
            ">" => *temp += "operator>",
            ">=" => *temp += "operator>=",
            "+" => *temp += "operator+",
            "-" => *temp += "operator-",
            "*" => *temp += "operator*",
            "/" => *temp += "operator/",
            "%" => *temp += "operator%",
            "&&" => *temp += "operator&&",
            "|" => *temp += "operator|",
            "||" => *temp += "operator||",
            "!" => *temp += "operator!",
            "[]" => *temp += "operator[]",
            "[" => *temp += "[",
            "]" => *temp += "]",
            "=" => *temp += "operator=",
            "==" => *temp += "operator==",
            "!=" => *temp += "operator!=",
            "|=" => *temp += "operator|=",
            "&=" => *temp += "operator&=",
            "^=" => *temp += "operator^=",
            "+=" => *temp += "operator+=",
            "-=" => *temp += "operator-=",
            "*=" => *temp += "operator*=",
            "/=" => *temp += "operator/=",
            "%=" => *temp += "operator%=",
            "<<=" => *temp += "operator<<=",
            ">>=" => *temp += "operator>>=",
            "<=>" => *temp += "operator<=>",
            "->" => *temp += "operator->",
            "operator" => *temp += "operator",
            "const" => *temp += " const",
            "volatile" => *temp += " volatile",
            "mutable" => *temp += " mutable",
            "constexpr" => *temp += " constexpr",
            "consteval" => *temp += " consteval",
            "override" => *temp += " override",
            "final" => *temp += " final",
            "noexcept" => {
                *temp += " ";
                *temp += &ast::handle_noexcept(&CTX, subnode, src);
            },
            "virtual_specifier" => {
                *temp += " ";
                *temp += handle_virtual_specifier(subnode, src);
            },
            "throw_specifier" => {
                let _ = write!(temp, " {}", handle_throw_specifier(subnode, src));
            },
            "template_method" => {
                *temp += &handle_template_method(subnode, src);
            },
            "structured_binding_declarator" => {
                *temp += &handle_structured_binding_declarator(subnode, src);
            },
            "ref_qualifier" => {
                *temp += " ";
                *temp += handle_ref_qualifier(subnode, src);
            },
            "requires_clause" => {
                let _ = write!(temp, " {}", handle_requires_clause(subnode, src));
            },
            "reference_declarator" => {
                *temp += &handle_reference_declarator(subnode, src);
            },
            "trailing_return_type" => {
                let _ = write!(temp, " {}", handle_trailing_return_type(subnode, src));
            },
            "type_descriptor" => {
                *temp += &ast::handle_type_descriptor(&CTX, subnode, src);
            },
            "argument_list" => {
                *temp += &ast::handle_argument_list(&CTX, subnode, src);
            },
            "__attribute__" => {
                *temp += ast::handle_attribute(subnode, src);
            },
            "pointer_type_declarator" => {
                *temp += &handle_pointer_type_declarator(subnode, src);
            },
            "variadic_parameter_declaration" => {
                let s = handle_variadic_parameter_declaration(subnode, src);
                *temp += &spacing_utils::remove_pointer_spaces_owned(s);
            },
            "optional_parameter_declaration" => {
                let s = handle_optional_parameter_declaration(subnode, src);
                *temp += &spacing_utils::remove_pointer_spaces_owned(s);
            },
            "qualified_identifier" => {
                *temp += &handle_qualified_identifier(subnode, src);
            },
            "template_function" => {
                *temp += &handle_template_function(subnode, src);
            },
            "operator_name" => {
                *temp += &handle_operator_name(subnode, src);
            },
            "destructor_name" => {
                *temp += &handle_destructor_name(subnode, src);
            },
            "template_type" => {
                *temp += &handle_template_type(subnode, src);
            },
            "operator_cast" => {
                *temp += &handle_operator_cast(subnode, src);
            },
            "dependent_name" => {
                *temp += subnode.utf8_text(src.as_bytes()).unwrap_or("");
            },
            "template" => {
                *temp += "template ";
            },
            "attribute_specifier" | "attribute_declaration" | "ms_call_modifier" => {
                let _ = write!(temp, "{} ", subnode.utf8_text(src.as_bytes()).unwrap_or("").trim());
            },
            "..." => {
                if temp.ends_with(' ') || temp.ends_with('(') {
                    *temp += "...";
                } else {
                    *temp += " ...";
                }
            },
            _ => return false,
        }
        true
    }
}

pub fn traverse_cpp_ast(ast_tree: &Tree, src: &str, style: utils::Style) -> String {
    traverse_cpp_ast_with_width(ast_tree, src, style, crate::options::DEFAULT_C_MAX_WIDTH)
}

pub fn traverse_cpp_ast_with_width(ast_tree: &Tree, src: &str, style: utils::Style, max_width: usize) -> String {
    let root = ast_tree.root_node();
    let mut result = String::with_capacity(src.len() + src.len() / 8 + 64);
    let mut last_group_kind: &str = "";
    let mut pending_incomplete_decl = false;
    let mut skip_until_byte: usize = 0;
    for child in root.children(&mut root.walk()) {
        if child.start_byte() < skip_until_byte {
            continue;
        }
        match child.grammar_name() {
            "preproc_include" => {
                pending_incomplete_decl = false;
                if !last_group_kind.contains("preproc") { result += "\n"; }
                let preproc_include = ast::handle_preproc_include(child, src);
                let _ = write!(result, "{}\n", preproc_include);
                last_group_kind = "preproc_include";
            },
            "declaration" => {
                if let Some((recovered, end_b)) =
                    ast_utils::try_recover_attributed_init_decl(&CTX, child, root.end_byte(), src)
                {
                    skip_until_byte = end_b;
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
                let declaration = ast::handle_declaration(&CTX, child, src);
                if declaration.trim() == ";"
                    && last_group_kind == "ERROR"
                    && !result.trim_end().ends_with(';')
                    && !result.trim_end().ends_with('}')
                {
                    while result.ends_with('\n') {
                        result.pop();
                    }
                    result += ";\n\n";
                    pending_incomplete_decl = false;
                    last_group_kind = "declaration";
                    continue;
                }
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
                pending_incomplete_decl = false;
                let should_add_space = {
                    last_group_kind.contains("preproc")    ||
                    last_group_kind == "using_declaration" ||
                    last_group_kind == "declaration"
                };
                if should_add_space { result += "\n"; }
                let function_definition = ast::handle_function_definition(&CTX, child, src);
                let _ = write!(result, "{}\n\n", function_definition);
                last_group_kind = "function_definition";
            },
            "expression_statement" => {
                let missing_semi = ast_utils::node_has_missing_semicolon(child);
                let expression_statement = ast::handle_expression_statement(&CTX, child, src);
                if expression_statement.trim() == ";"
                    && last_group_kind == "ERROR"
                    && !result.trim_end().ends_with(';')
                    && !result.trim_end().ends_with('}')
                {
                    while result.ends_with('\n') {
                        result.pop();
                    }
                    result += ";\n\n";
                    pending_incomplete_decl = false;
                    last_group_kind = "expression_statement";
                    continue;
                }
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
                    if last_group_kind.contains("preproc") { result += "\n"; }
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
                if last_group_kind.contains("preproc") { result += "\n"; }
                let struct_specifier = ast::handle_struct_specifier(&CTX, child, src);
                let _ = write!(result, "{};\n\n", struct_specifier.trim_end());
                last_group_kind = "struct_specifier";
            },
            "union_specifier" => {
                if last_group_kind.contains("preproc") { result += "\n"; }
                let union_specifier = ast::handle_union_specifier(&CTX, child, src);
                let _ = write!(result, "{};\n\n", union_specifier.trim_end());
                last_group_kind = "union_specifier";
            },
            "preproc_def" => {
                if !last_group_kind.is_empty()
                    && last_group_kind != "comment"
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
                if !last_group_kind.contains("preproc") { result += "\n"; }
                let preproc_ifdef = ast::handle_preproc_ifdef(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_ifdef);
                last_group_kind = "preproc_ifdef";
            },
            "preproc_if" => {
                if !last_group_kind.contains("preproc") { result += "\n"; }
                let preproc_if = ast::handle_preproc_if(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_if);
                last_group_kind = "preproc_if";
            },
            "preproc_elif" => {
                if !last_group_kind.contains("preproc") { result += "\n"; }
                let preproc_elif = ast::handle_preproc_elif(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_elif);
                last_group_kind = "preproc_elif";
            },
            "preproc_elifdef" => {
                if !last_group_kind.contains("preproc") { result += "\n"; }
                let preproc_elifdef = ast::handle_preproc_elifdef(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_elifdef);
                last_group_kind = "preproc_elifdef";
            },
            "preproc_function_def" => {
                if !last_group_kind.is_empty()
                    && last_group_kind != "comment"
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
                if !last_group_kind.contains("preproc") || last_group_kind == "preproc_include" {
                    result += "\n";
                }
                let preproc_call = ast::handle_preproc_call(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_call);
                last_group_kind = "preproc_call";
            },
            "sized_type_specifier" => {
                let sized_type_specifier = ast::handle_sized_type_specifier(&CTX, child, src);
                let _ = write!(result, "{}\n\n", sized_type_specifier);
                last_group_kind = "sized_type_specifier";
            },
            "using_declaration" => {
                let using_declaration = handle_using_declaration(child, src);
                if last_group_kind != "using_declaration" { result += "\n"; }
                let _ = write!(result, "{}\n", using_declaration);
                last_group_kind = "using_declaration";
            },
            "enum_specifier" => {
                let enum_specifier = ast::handle_enum_specifier(&CTX, child, src);
                if last_group_kind.contains("preproc") { result += "\n"; }
                let _ = write!(result, "{};\n\n", enum_specifier.trim_end());
                last_group_kind = "enum_specifier";
            },
            "class_specifier" => {
                let class_specifier = handle_class_specifier(child, src);
                if last_group_kind.contains("preproc") { result += "\n"; }
                let _ = write!(result, "{};\n\n", class_specifier.trim_end());
                last_group_kind = "class_specifier";
            },
            "template_declaration" => {
                if last_group_kind.contains("preproc") { result += "\n"; }
                let template_declaration = handle_template_declaration(child, src);
                let _ = write!(result, "{}\n\n", template_declaration);
                last_group_kind = "template_declaration";
            },
            "template_instantiation" => {
                let template_instantiation = handle_template_instantiation(child, src);
                let _ = write!(result, "{}\n", template_instantiation);
                last_group_kind = "template_instantiation";
            },
            "linkage_specification" => {
                let linkage_specification = ast::handle_linkage_specification(&CTX, child, src);
                let _ = write!(result, "{}\n\n", linkage_specification);
                last_group_kind = "linkage_specification";
            },
            "friend_declaration" => {
                let friend_declaration = handle_friend_declaration(child, src);
                let _ = write!(result, "{}\n", friend_declaration);
                last_group_kind = "friend_declaration";
            },
            "namespace_alias_definition" => {
                if last_group_kind != "namespace_alias_definition" { result += "\n"; }
                let namespace_alias_definition = handle_namespace_alias_definition(child, src);
                let _ = write!(result, "{}\n\n", namespace_alias_definition);
                last_group_kind = "namespace_alias_definition";
            },
            "namespace_definition" => {
                if last_group_kind != "namespace_definition" && last_group_kind != "comment" { result += "\n"; }
                let namespace_definition = handle_namespace_definition(child, src);
                let _ = write!(result, "{}\n\n", namespace_definition);
                last_group_kind = "namespace_definition";
            },
            "alias_declaration" => {
                if last_group_kind != "alias_declaration" { result += "\n"; }
                let alias_declaration = handle_alias_declaration(child, src);
                let _ = write!(result, "{}\n\n", alias_declaration);
                last_group_kind = "alias_declaration";
            },
            "concept_definition" => {
                if last_group_kind != "concept_definition" { result += "\n"; }
                let concept_definition = handle_concept_definition(child, src);
                let _ = write!(result, "{}\n\n", concept_definition);
                last_group_kind = "concept_definition";
            },
            "static_assert_declaration" => {
                if last_group_kind != "static_assert_declaration" { result += "\n"; }
                let static_assert_declaration = handle_static_assert_declaration(child, src);
                let _ = write!(result, "{}\n\n", static_assert_declaration);
                last_group_kind = "static_assert_declaration";
            },
            "namespace" => {
                if last_group_kind != "namespace" { result += "\n"; }
                let namespace = handle_namespace(child, src);
                let _ = write!(result, "{}\n\n", namespace);
                last_group_kind = "namespace";
            },
            "identifier" => {
                if result.ends_with("#ifdef ") || result.ends_with("#ifndef ") || result.ends_with("#if ") {
                    let identifier = ast::handle_identifier(&CTX, child, src);
                    let _ = write!(result, "{}\n", identifier);
                } else {
                    if last_group_kind != "identifier" { result += "\n"; }
                    let identifier = ast::handle_identifier(&CTX, child, src);
                    let _ = write!(result, "{}\n\n", identifier);
                }
                last_group_kind = "identifier";
            },
            "function_declarator" => {
                if last_group_kind != "function_declarator" { result += "\n"; }
                let function_declarator = ast::handle_function_declarator(&CTX, child, src);
                let _ = write!(result, "{}\n\n", function_declarator);
                last_group_kind = "function_declarator";
            },
            "for_statement" => {
                let for_statement = ast::handle_for_statement(&CTX, child, src);
                let _ = write!(result, "{}\n\n", for_statement);
                last_group_kind = "for_statement";
            },
            "for_range_loop" => {
                let for_range_loop = handle_for_range_loop(child, src);
                let _ = write!(result, "{}\n\n", for_range_loop);
                last_group_kind = "for_range_loop";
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
            "try_statement" => {
                let try_statement = handle_try_statement(child, src);
                let _ = write!(result, "{}\n\n", try_statement);
                last_group_kind = "try_statement";
            },
            "throw_statement" => {
                let throw_statement = handle_throw_statement(child, src);
                let _ = write!(result, "{}\n", throw_statement);
                last_group_kind = "throw_statement";
            },
            "co_return_statement" => {
                let co_return_statement = handle_co_return_statement(child, src);
                let _ = write!(result, "{}\n", co_return_statement);
                last_group_kind = "co_return_statement";
            },
            "co_yield_statement" => {
                let co_yield_statement = handle_co_yield_statement(child, src);
                let _ = write!(result, "{}\n", co_yield_statement);
                last_group_kind = "co_yield_statement";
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
            "decltype" => {
                let dt = handle_decltype(child, src);
                let _ = write!(result, "{}\n", dt);
                last_group_kind = "decltype";
            },
            "dependent_type" => {
                let dt = handle_dependent_type(child, src);
                let _ = write!(result, "{}\n", dt);
                last_group_kind = "dependent_type";
            },
            "placeholder_type_specifier" => {
                let pts = handle_placeholder_type_specifier(child, src);
                let _ = write!(result, "{} ", pts.trim());
                last_group_kind = "placeholder_type_specifier";
            },
            "qualified_identifier" => {
                let qi = handle_qualified_identifier(child, src);
                let _ = write!(result, "{}\n", qi);
                last_group_kind = "qualified_identifier";
            },
            "template_type" => {
                let tt = handle_template_type(child, src);
                let _ = write!(result, "{}\n", tt);
                last_group_kind = "template_type";
            },
            "preproc_else" => {
                let preproc_else = ast::handle_preproc_else(&CTX, child, src);
                let _ = write!(result, "{}\n\n", preproc_else);
                last_group_kind = "preproc_else";
            },
            "primitive_type" => {
                let primitive_type = ast::handle_primitive_type(child, src);
                let _ = write!(result, "{} ", primitive_type);
                last_group_kind = "primitive_type";
            },
            "template" => {
                if last_group_kind.contains("preproc") { result += "\n"; }
                result += "template ";
                last_group_kind = "template";
            },
            "template_parameter_list" => {
                let tpl = handle_template_parameter_list(child, src);
                let _ = write!(result, "{}\n", tpl);
                last_group_kind = "template_parameter_list";
            },
            "condition_clause" => {
                let cc = handle_condition_clause(child, src);
                let _ = write!(result, "{}\n", cc);
                last_group_kind = "condition_clause";
            },
            "else_clause" => {
                let ec = ast::handle_else_clause(&CTX, child, src);
                let _ = write!(result, "{}\n\n", ec);
                last_group_kind = "else_clause";
            },
            "string_literal" => {
                let sl = ast::handle_string_literal(&CTX, child, src);
                let _ = write!(result, "{}\n", sl);
                last_group_kind = "string_literal";
            },
            "preproc_defined" => {
                let pd = ast::handle_preproc_defined(&CTX, child, src);
                let _ = write!(result, "{}\n", pd);
                last_group_kind = "preproc_defined";
            },
            "#ifdef" => {
                if !last_group_kind.contains("preproc") { result += "\n"; }
                result += "#ifdef ";
                last_group_kind = "preproc_ifdef";
            },
            "#ifndef" => {
                if !last_group_kind.contains("preproc") { result += "\n"; }
                result += "#ifndef ";
                last_group_kind = "preproc_ifdef";
            },
            "#if" => {
                if !last_group_kind.contains("preproc") { result += "\n"; }
                result += "#if ";
                last_group_kind = "preproc_if";
            },
            "#endif" => {
                if !child.is_missing() {
                    result += "#endif\n\n";
                    last_group_kind = "preproc_ifdef";
                }
            },
            "#else" => {
                result += "#else\n";
                last_group_kind = "preproc_else";
            },
            "extern" => {
                result += "extern ";
                last_group_kind = "extern";
            },
            "if" => {
                result += "if ";
                last_group_kind = "if";
            },
            "else" => {
                result += "else ";
                last_group_kind = "else";
            },
            "while" => {
                result += "while ";
                last_group_kind = "while";
            },
            "\n" => (),
            ";" => (), // handled in functions above
            "{" => (), // handled in functions above
            "}" => {
                if !child.is_missing() {
                    result += "}\n\n";
                    last_group_kind = "}";
                }
            },
            _ => {
                eprintln!("Unknown cpp grammar name 1: {}\n", &child.grammar_name());
                std::process::exit(1);
            },
        }
    }
    if result.is_empty() {
        panic!("Fatal: Unable to parse language grammar");
    }
    utils::post_process_formatted_code(result, style, max_width, true)
}

fn handle_null<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("nullptr")
}

fn handle_using_declaration(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "using" => result += "using ",
            "namespace" => result += "namespace ",
            "enum" => result += "enum ",
            "typename" => result += "typename ",
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "attribute_specifier" | "attribute_declaration" => {
                let _ = write!(result, "{} ", ast::handle_attribute(node, src));
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "," => result += ", ",
            ";" => result += ";",
            _ => {
                eprintln!("Using declaration: {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_for_range_loop(root: Node, src: &str) -> String {
    let mut vec = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    let mut reached_compound = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "compound_statement" => {
                reached_compound = true;
                let compound_statement = ast::handle_compound_statement(&CTX, node, src);
                vec.push(Cow::from(compound_statement));
            },
            "if_statement" => {
                let if_statement = ast::handle_if_statement(&CTX, node, src);
                vec.push(Cow::from(if_statement));
            },
            "update_expression" => {
                let update_expression = ast::handle_update_expression(node, src);
                if !reached_compound { temp += &update_expression; }
                else { vec.push(Cow::from(update_expression)); }
            },
            "assignment_expression" => {
                let assignment_expression = ast::handle_assignment_expression(&CTX, node, src);
                vec.push(Cow::from(assignment_expression));
            },
            "binary_expression" => {
                let binary_expression = ast::handle_binary_expression(&CTX, node, src);
                if !reached_compound { let _ = write!(temp, " {}", binary_expression); }
                else { vec.push(Cow::from(binary_expression)); }
            },
            "declaration" => {
                let declaration = ast::handle_declaration(&CTX, node, src);
                if !reached_compound { temp += &declaration; }
                else { vec.push(Cow::from(declaration)); }
            },
            "expression_statement" => {
                let expression_statement = ast::handle_expression_statement(&CTX, node, src);
                vec.push(Cow::from(expression_statement));
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                let _ = write!(temp, "{} ", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                let _ = write!(temp, "{} ", qualified_identifier);
            },
            "primitive_type" => {
                let primitive_type = ast::handle_primitive_type(node, src);
                let _ = write!(temp, "{} ", primitive_type);
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                let _ = write!(temp, "{} ", template_type);
            },
            "field_expression" => {
                let field_expression = ast::handle_field_expression(&CTX, node, src);
                let _ = write!(temp, "{} ", field_expression);
            },
            "reference_declarator" => {
                let reference_declarator = handle_reference_declarator(node, src);
                let _ = write!(temp, "{} ", reference_declarator);
            },
            "type_qualifier" => {
                let type_qualifier = ast::handle_type_qualifier(&CTX, node, src);
                let _ = write!(temp, "{} ", type_qualifier);
            },
            "call_expression" => {
                let call_expression = ast::handle_call_expression(&CTX, node, src);
                let _ = write!(temp, "{} ", call_expression);
            },
            "pointer_declarator" => {
                let pointer_declarator = ast::handle_pointer_declarator(&CTX, node, src);
                let _ = write!(temp, "{} ", pointer_declarator);
            },
            "structured_binding_declarator" => {
                let structured_binding_declarator = handle_structured_binding_declarator(node, src);
                let _ = write!(temp, "{} ", structured_binding_declarator);
            },
            "sized_type_specifier" => {
                let sized_type_specifier = ast::handle_sized_type_specifier(&CTX, node, src);
                let _ = write!(temp, "{} ", sized_type_specifier);
            },
            "pointer_expression" => {
                let pointer_expression = ast::handle_pointer_expression(&CTX, node, src);
                let _ = write!(temp, "{} ", pointer_expression);
            },
            "subscript_expression" => {
                let subscript_expression = ast::handle_subscript_expression(&CTX, node, src);
                let _ = write!(temp, "{} ", subscript_expression);
            },
            "unary_expression" => {
                let unary_expression = ast::handle_unary_expression(&CTX, node, src);
                let _ = write!(temp, "{} ", unary_expression);
            },
            "parenthesized_expression" => {
                let parenthesized_expression = ast::handle_parenthesized_expression(&CTX, node, src);
                let _ = write!(temp, "{} ", parenthesized_expression);
            },
            "return_statement" => {
                let return_statement = ast::handle_return_statement(&CTX, node, src);
                vec.push(Cow::from(return_statement));
            },
            "break_statement" => vec.push(Cow::Borrowed("break;")),
            "continue_statement" => vec.push(Cow::Borrowed("continue;")),
            "while_statement" => {
                let while_statement = ast::handle_while_statement(&CTX, node, src);
                vec.push(Cow::from(while_statement));
            },
            "for_statement" => {
                let for_statement = ast::handle_for_statement(&CTX, node, src);
                vec.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = handle_for_range_loop(node, src);
                vec.push(Cow::from(for_range_loop));
            },
            "initializer_list" => {
                let initializer_list = ast::handle_initializer_list(&CTX, node, src);
                if !reached_compound {
                    let _ = write!(temp, "{} ", initializer_list);
                } else {
                    vec.push(Cow::from(initializer_list));
                }
            },
            "attributed_statement" => {
                let attributed_statement = ast::handle_attributed_statement(&CTX, node, src);
                vec.push(Cow::from(attributed_statement));
            },
            "do_statement" => {
                let do_statement = ast::handle_do_statement(&CTX, node, src);
                vec.push(Cow::from(do_statement));
            },
            "switch_statement" => {
                let switch_statement = ast::handle_switch_statement(&CTX, node, src);
                vec.push(Cow::from(switch_statement));
            },
            "goto_statement" => {
                let goto_statement = ast::handle_goto_statement(&CTX, node, src);
                vec.push(Cow::from(goto_statement));
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                if !reached_compound {
                    comment_utils::append_expr_comment(&mut temp, &comment, node.start_byte(), node.end_byte(), src);
                } else {
                    comment_utils::push_expr_comment(&mut vec, &comment, node.start_byte(), node.end_byte(), src);
                }
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                if !reached_compound {
                    let _ = write!(temp, "{} ", error);
                } else {
                    vec.push(Cow::from(error));
                }
            },
            "placeholder_type_specifier" => {
                let pts = handle_placeholder_type_specifier(node, src);
                let _ = write!(temp, "{} ", pts.trim());
            },
            "init_statement" => {
                let init_stmt = handle_init_statement(node, src);
                temp += &init_stmt;
                if !temp.ends_with(' ') {
                    temp += " ";
                }
            },
            "attributed_declarator" => {
                let _ = write!(temp, "{} ", ast::handle_attributed_declarator(&CTX, node, src));
            },
            "array_declarator" => {
                let _ = write!(temp, "{} ", ast::handle_array_declarator(&CTX, node, src));
            },
            "function_declarator" => {
                let _ = write!(temp, "{} ", ast::handle_function_declarator(&CTX, node, src));
            },
            "parenthesized_declarator" => {
                let _ = write!(temp, "{} ", ast::handle_parenthesized_declarator(&CTX, node, src));
            },
            "attribute_specifier" | "attribute_declaration" => {
                let _ = write!(temp, "{} ", ast::handle_attribute(node, src));
            },
            "ms_declspec_modifier" => {
                let _ = write!(temp, "{} ", ast::handle_ms_declspec_modifier(&CTX, node, src));
            },
            "storage_class_specifier" => {
                let _ = write!(temp, "{} ", ast::handle_storage_class_specifier(&CTX, node, src));
            },
            "class_specifier" => {
                let _ = write!(temp, "{} ", handle_class_specifier(node, src));
            },
            "struct_specifier" => {
                let _ = write!(temp, "{} ", ast::handle_struct_specifier(&CTX, node, src));
            },
            "union_specifier" => {
                let _ = write!(temp, "{} ", ast::handle_union_specifier(&CTX, node, src));
            },
            "enum_specifier" => {
                let _ = write!(temp, "{} ", ast::handle_enum_specifier(&CTX, node, src));
            },
            "decltype" => {
                let _ = write!(temp, "{} ", handle_decltype(node, src));
            },
            "dependent_type" => {
                let _ = write!(temp, "{} ", handle_dependent_type(node, src));
            },
            "destructor_name" => {
                let _ = write!(temp, "{} ", handle_destructor_name(node, src));
            },
            "operator_name" => {
                let _ = write!(temp, "{} ", handle_operator_name(node, src));
            },
            "virtual" => temp += "virtual ",
            "try_statement" => vec.push(Cow::from(handle_try_statement(node, src))),
            "throw_statement" => vec.push(Cow::from(handle_throw_statement(node, src))),
            "co_return_statement" => vec.push(Cow::from(handle_co_return_statement(node, src))),
            "co_yield_statement" => vec.push(Cow::from(handle_co_yield_statement(node, src))),
            "seh_try_statement" => vec.push(Cow::from(ast::handle_seh_try_statement(&CTX, node, src))),
            "seh_leave_statement" => vec.push(Cow::from(ast::handle_seh_leave_statement(&CTX, node, src))),
            "case_statement" => vec.push(Cow::from(ast::handle_case_statement(&CTX, node, src))),
            "labeled_statement" => vec.push(Cow::from(ast::handle_labeled_statement(&CTX, node, src))),
            ":" => temp += ": ",
            ";" => {
                if !reached_compound {
                    if !temp.trim_end().ends_with(';') {
                        temp.truncate(temp.trim_end().len());
                        temp += "; ";
                    }
                } else {
                    vec.push(Cow::Borrowed(";"));
                }
            },
            "(" => temp += "(",
            ")" => {
                reached_compound = true;
                temp.truncate(temp.trim_end().len());
                temp += ")";
                temp = spacing_utils::remove_pointer_spaces(&temp);
                temp = spacing_utils::remove_reference_spaces(&temp);
                vec.push(Cow::from(temp));
                temp = "".to_string();
            },
            "for" => temp += "for ",
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    if !reached_compound {
                        let _ = write!(temp, "{} ", expr);
                    } else {
                        vec.push(expr);
                    }
                } else {
                    eprintln!("You shouldn't be here (cpp for_range_loop): {} : {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    if let Some(formatted) = ast_utils::try_format_for_loop_body(&CTX, root, &vec, true, src) {
        return formatted;
    }
    vec.join(" ")
}

fn handle_qualified_identifier<'a>(root: Node, src: &'a str) -> Cow<'a, str> {
    if !root.has_error() {
        let raw = root.utf8_text(src.as_bytes()).unwrap_or("");
        if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b':') {
            return Cow::Borrowed(raw);
        }
    }
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()));
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                if result.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false) {
                    result.push(' ');
                }
                result += &identifier;
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                if result.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false) {
                    result.push(' ');
                }
                result += &template_type;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                if result.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false) {
                    result.push(' ');
                }
                result += &qualified_identifier;
            },
            "template_function" => {
                let template_function = handle_template_function(node, src);
                result += &template_function;
            },
            "template_method" => {
                let template_method = handle_template_method(node, src);
                result += &template_method;
            },
            "operator_name" => {
                let operator_name = handle_operator_name(node, src);
                result += &operator_name;
            },
            "destructor_name" => {
                let destructor_name = handle_destructor_name(node, src);
                result += &destructor_name;
            },
            "operator_cast" => {
                let operator_cast = handle_operator_cast(node, src);
                result += &operator_cast;
            },
            "dependent_name" => {
                let dependent_name = handle_dependent_name(node, src);
                result += &dependent_name;
            },
            "decltype" => {
                let dt = handle_decltype(node, src);
                result += &dt;
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "pointer_type_declarator" => {
                let ptd = handle_pointer_type_declarator(node, src);
                result += ptd.replacen("* ", "*", 1).as_str();
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                ast_utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            "typename" => result += "typename ",
            "template" => result += "template ",
            "::" => {
                if node.is_missing() {
                    if !result.is_empty() && !result.ends_with(' ') {
                        result += " ";
                    }
                } else {
                    result += "::";
                }
            },
            _ => {
                eprintln!("You shouldn't be here (cpp qualified_identifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    Cow::Owned(result)
}

fn handle_template_type(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "template_argument_list" => {
                let template_argument_list = handle_template_argument_list(node, src);
                result += &template_argument_list;
            },
            _ => {
                eprintln!("You shouldn't be here (cpp template_type): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_template_function(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "operator_name" => {
                let operator_name = handle_operator_name(node, src);
                result += &operator_name;
            },
            "template_argument_list" => {
                let template_argument_list = handle_template_argument_list(node, src);
                result += &template_argument_list;
            },
            _ => {
                eprintln!("You shouldn't be here (cpp template_function): {} : {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_template_argument_list(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "type_descriptor" => {
                let type_descriptor = ast::handle_type_descriptor(&CTX, node, src);
                result += &type_descriptor;
            },
            "template_function" => {
                let template_function = handle_template_function(node, src);
                result += &template_function;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "call_expression" => {
                let call_expression = ast::handle_call_expression(&CTX, node, src);
                result += &call_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = ast::handle_parenthesized_expression(&CTX, node, src);
                result += &parenthesized_expression;
            },
            "unary_expression" => {
                let unary_expression = ast::handle_unary_expression(&CTX, node, src);
                result += &unary_expression;
            },
            "field_expression" => {
                let field_expression = ast::handle_field_expression(&CTX, node, src);
                result += &field_expression;
            },
            "pointer_expression" => {
                let pointer_expression = ast::handle_pointer_expression(&CTX, node, src);
                result += &pointer_expression;
            },
            "binary_expression" => {
                let binary_expression = ast::handle_binary_expression(&CTX, node, src);
                result += &binary_expression;
            },
            "parameter_pack_expansion" => {
                let parameter_pack_expansion = handle_parameter_pack_expansion(node, src);
                result += &parameter_pack_expansion;
            },
            "number_literal" => {
                let number_literal = ast::handle_number_literal(node, src);
                result += &number_literal;
            },
            "true" => result += "true",
            "false" => result += "false",
            "null" => result += handle_null(node, src),
            "<" => result += "<",
            ">" => result += ">",
            "," => result += ", ",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp template_argument_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_condition_clause(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "binary_expression" => {
                let binary_expression = ast::handle_binary_expression(&CTX, node, src);
                result += &binary_expression;
            },
            "unary_expression" => {
                let unary_expression = ast::handle_unary_expression(&CTX, node, src);
                result += &unary_expression;
            },
            "call_expression" => {
                let call_expression = ast::handle_call_expression(&CTX, node, src);
                result += &call_expression;
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "field_expression" => {
                let field_expression = ast::handle_field_expression(&CTX, node, src);
                result += &field_expression;
            },
            "pointer_expression" => {
                let pointer_expression = ast::handle_pointer_expression(&CTX, node, src);
                result += &pointer_expression;
            },
            "subscript_expression" => {
                let subscript_expression = ast::handle_subscript_expression(&CTX, node, src);
                result += &subscript_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = ast::handle_parenthesized_expression(&CTX, node, src);
                result += &parenthesized_expression;
            },
            "cast_expression" => {
                let cast_expression = ast::handle_cast_expression(&CTX, node, src);
                result += &cast_expression;
            },
            "assignment_expression" => {
                let assignment_expression = ast::handle_assignment_expression(&CTX, node, src);
                result += &assignment_expression;
            },
            "conditional_expression" => {
                let conditional_expression = ast::handle_conditional_expression(&CTX, node, src);
                result += &conditional_expression;
            },
            "update_expression" => {
                let update_expression = ast::handle_update_expression(node, src);
                result += &update_expression;
            },
            "declaration" => {
                let declaration = ast::handle_declaration(&CTX, node, src);
                result += &declaration;
            },
            "init_declarator" => {
                let init_declarator = ast::handle_init_declarator(&CTX, node, src);
                result += &init_declarator;
            },
            "number_literal" => {
                let number_literal = ast::handle_number_literal(node, src);
                result += &number_literal;
            },
            "char_literal" => {
                let char_literal = ast::handle_char_literal(node, src);
                result += &char_literal;
            },
            "init_statement" => {
                let init_statement = handle_init_statement(node, src);
                result += &init_statement;
                if !result.ends_with(' ') {
                    result += " ";
                }
            },
            "sizeof_expression" => {
                let sizeof_expression = ast::handle_sizeof_expression(&CTX, node, src);
                result += &sizeof_expression;
            },
            "alignof_expression" => {
                result += &ast::handle_alignof_expression(&CTX, node, src);
            },
            "fold_expression" => {
                result += &handle_fold_expression(node, src);
            },
            "user_defined_literal" => {
                result += handle_user_defined_literal(node, src);
            },
            "requires_expression" => {
                result += &handle_requires_expression(node, src);
            },
            "string_literal" => {
                let string_literal = ast::handle_string_literal(&CTX, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = ast::handle_concatenated_string(&CTX, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = ast::handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "template_function" => {
                let template_function = handle_template_function(node, src);
                result += &template_function;
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                result += &error;
            },
            "(" => result += "(",
            ")" => result += ")",
            ";" => result += "; ",
            "true" => result += "true",
            "false" => result += "false",
            "null" => result += handle_null(node, src),
            "this" => result += "this",
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp condition_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_subscript_argument_list(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "number_literal" => {
                let number_literal = ast::handle_number_literal(node, src);
                result += &number_literal;
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "field_expression" => {
                let field_expression = ast::handle_field_expression(&CTX, node, src);
                result += &field_expression;
            },
            "update_expression" => {
                let update_expression = ast::handle_update_expression(node, src);
                result += &update_expression;
            },
            "cast_expression" => {
                let cast_expression = ast::handle_cast_expression(&CTX, node, src);
                result += &cast_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = ast::handle_parenthesized_expression(&CTX, node, src);
                result += &parenthesized_expression;
            },
            "pointer_expression" => {
                let pointer_expression = ast::handle_pointer_expression(&CTX, node, src);
                result += &pointer_expression;
            },
            "unary_expression" => {
                let unary_expression = ast::handle_unary_expression(&CTX, node, src);
                result += &unary_expression;
            },
            "conditional_expression" => {
                let conditional_expression = ast::handle_conditional_expression(&CTX, node, src);
                result += &conditional_expression;
            },
            "binary_expression" => {
                let binary_expression = ast::handle_binary_expression(&CTX, node, src);
                result += &binary_expression;
            },
            "string_literal" => {
                let string_literal = ast::handle_string_literal(&CTX, node, src);
                result += &string_literal;
            },
            "char_literal" => {
                let char_literal = ast::handle_char_literal(node, src);
                result += &char_literal;
            },
            "subscript_expression" => {
                let subscript_expression = ast::handle_subscript_expression(&CTX, node, src);
                result += &subscript_expression;
            },
            "call_expression" => {
                let call_expression = ast::handle_call_expression(&CTX, node, src);
                result += &call_expression;
            },
            "initializer_list" => {
                let initializer_list = ast::handle_initializer_list(&CTX, node, src);
                result += &initializer_list;
            },
            "template_method" => {
                result += &handle_template_method(node, src);
            },
            "..." => result += "...",
            "concatenated_string" => {
                let concatenated_string = ast::handle_concatenated_string(&CTX, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = ast::handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "sizeof_expression" => {
                let sizeof_expression = ast::handle_sizeof_expression(&CTX, node, src);
                result += &sizeof_expression;
            },
            "alignof_expression" => {
                result += &ast::handle_alignof_expression(&CTX, node, src);
            },
            "fold_expression" => {
                result += &handle_fold_expression(node, src);
            },
            "user_defined_literal" => {
                result += handle_user_defined_literal(node, src);
            },
            "requires_expression" => {
                result += &handle_requires_expression(node, src);
            },
            "assignment_expression" => {
                let assignment_expression = ast::handle_assignment_expression(&CTX, node, src);
                result += &assignment_expression;
            },
            "this" => result += "this",
            "true" => result += "true",
            "false" => result += "false",
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                result += &error;
            },
            "," => result += ", ",
            "[" => result += "[",
            "]" => result += "]",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp subscript_argument_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_field_initializer_list(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "field_initializer" => {
                let field_initializer = handle_field_initializer(node, src);
                result += &field_initializer;
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                let trimmed = error.trim();
                if trimmed.starts_with('#') {
                    while result.ends_with(' ') || result.ends_with('\t') {
                        result.pop();
                    }
                    if !result.ends_with('\n') {
                        result.push('\n');
                    }
                    result += trimmed;
                    if !trimmed.ends_with('(') {
                        result.push_str("\n\t");
                    }
                } else if trimmed == ")" && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    result.push_str(")\n\t");
                } else {
                    result += &error;
                }
            },
            "..." => result += "...",
            ":" => result += "\t: ",
            "," => result += ", ",
            _ => {
                eprintln!("You shouldn't be here (cpp field_initializer_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_field_initializer(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                result += &template_type;
            },
            "argument_list" => {
                let argument_list = ast::handle_argument_list(&CTX, node, src);
                result += &argument_list;
            },
            "initializer_list" => {
                let initializer_list = ast::handle_initializer_list(&CTX, node, src);
                result += &initializer_list;
            },
            "template_method" => {
                result += &handle_template_method(node, src);
            },
            "..." => result += "...",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                eprintln!("You shouldn't be here (cpp field_initializer): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_reference_declarator(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "function_declarator" => {
                let function_declarator = ast::handle_function_declarator(&CTX, node, src);
                result += &function_declarator;
            },
            "pointer_declarator" => {
                let pointer_declarator = ast::handle_pointer_declarator(&CTX, node, src);
                result += &pointer_declarator;
            },
            "array_declarator" => {
                let array_declarator = ast::handle_array_declarator(&CTX, node, src);
                result += &array_declarator;
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = ast::handle_parenthesized_declarator(&CTX, node, src);
                result += &parenthesized_declarator;
            },
            "variadic_declarator" => {
                let variadic_declarator = handle_variadic_declarator(node, src);
                if result.ends_with(' ') && variadic_declarator.starts_with("...") {
                    result.pop();
                }
                result += &variadic_declarator;
            },
            "structured_binding_declarator" => {
                let structured_binding_declarator = handle_structured_binding_declarator(node, src);
                result += &structured_binding_declarator;
            },
            "attributed_declarator" => {
                result += &ast::handle_attributed_declarator(&CTX, node, src);
            },
            "destructor_name" => {
                result += &handle_destructor_name(node, src);
            },
            "operator_name" => {
                result += &handle_operator_name(node, src);
            },
            "pointer_type_declarator" => {
                result += &handle_pointer_type_declarator(node, src);
            },
            "primitive_type" => {
                result += ast::handle_primitive_type(node, src);
            },
            "reference_declarator" => {
                result += &handle_reference_declarator(node, src);
            },
            "template_function" => {
                result += &handle_template_function(node, src);
            },
            "template_method" => {
                result += &handle_template_method(node, src);
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                result += &error;
            },
            "&" => result += "& ",
            "&&" => result += "&& ",
            _ => {
                eprintln!("You shouldn't be here (cpp reference_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_abstract_reference_declarator(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "&" => result += "&",
            "&&" => result += "&&",
            "abstract_reference_declarator" => result += &handle_abstract_reference_declarator(node, src),
            "abstract_pointer_declarator" => result += &ast::handle_abstract_pointer_declarator(&CTX, node, src),
            "abstract_function_declarator" => result += &ast::handle_abstract_function_declarator(&CTX, node, src),
            "abstract_array_declarator" => result += &ast::handle_abstract_array_declarator(&CTX, node, src),
            "abstract_parenthesized_declarator" => result += &ast::handle_abstract_parenthesized_declarator(&CTX, node, src),
            _ => {
                eprintln!("You shouldn't be here (cpp abstract_reference_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_class_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                let _ = write!(result, " {}", template_type);
            },
            "virtual_specifier" => {
                let virtual_specifier = handle_virtual_specifier(node, src);
                let _ = write!(result, " {}", virtual_specifier);
            },
            "base_class_clause" => {
                let base_class_clause = handle_base_class_clause(node, src);
                let _ = write!(result, " {}", base_class_clause);
            },
            "attribute_specifier" | "attribute_declaration" => {
                let attribute = ast::handle_attribute(node, src);
                let _ = write!(result, " {}", attribute);
            },
            "alignas_qualifier" | "alignas_specifier" => {
                let alignas = ast::handle_alignas_qualifier(&CTX, node, src);
                let _ = write!(result, " {}", alignas);
            },
            "ms_declspec_modifier" => {
                let _ = write!(result, " {}", ast::handle_ms_declspec_modifier(&CTX, node, src));
            },
            "ERROR" => {
                let err = ast::handle_error(&CTX, node, src);
                ast_utils::append_error_token(&mut result, &err, node.end_byte(), src);
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "field_declaration_list" => {
                let field_declaration_list = ast::handle_field_declaration_list(&CTX, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, "\n{}", field_declaration_list);
            },
            "class" => result += "class",
            _ => {
                eprintln!("You shouldn't be here (cpp class_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_template_declaration(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "template_parameter_list" => {
                let template_parameter_list = handle_template_parameter_list(node, src);
                let _ = write!(result, "{} ", template_parameter_list);
            },
            "function_definition" => {
                let function_definition = ast::handle_function_definition(&CTX, node, src);
                result += &function_definition;
            },
            "declaration" => {
                let declaration = ast::handle_declaration(&CTX, node, src);
                result += &declaration;
            },
            "field_declaration" => {
                let field_declaration = ast::handle_field_declaration(&CTX, node, src);
                result += &field_declaration;
            },
            "struct_specifier" => {
                let struct_specifier = ast::handle_struct_specifier(&CTX, node, src);
                let _ = write!(result, "{};", struct_specifier.trim_end());
            },
            "class_specifier" => {
                let class_specifier = handle_class_specifier(node, src);
                let _ = write!(result, "{};", class_specifier.trim_end());
            },
            "alias_declaration" => {
                let alias_declaration = handle_alias_declaration(node, src);
                result += &alias_declaration;
            },
            "type_definition" => {
                let type_definition = ast::handle_type_definition(&CTX, node, src);
                result += &type_definition;
            },
            "template_declaration" => {
                let template_declaration = handle_template_declaration(node, src);
                result += &template_declaration;
            },
            "friend_declaration" => {
                let friend_declaration = handle_friend_declaration(node, src);
                result += &friend_declaration;
            },
            "concept_definition" => {
                let concept_definition = handle_concept_definition(node, src);
                result += &concept_definition;
            },
            "requires_clause" => {
                let requires_clause = handle_requires_clause(node, src);
                let newline_after = node
                    .next_sibling()
                    .map(|n| n.start_position().row > node.end_position().row)
                    .unwrap_or(false);
                if newline_after {
                    let _ = write!(result, "{}\n", requires_clause);
                } else {
                    let _ = write!(result, "{} ", requires_clause);
                }
            },
            "union_specifier" => {
                let union_specifier = ast::handle_union_specifier(&CTX, node, src);
                let _ = write!(result, "{};", union_specifier.trim_end());
            },
            "enum_specifier" => {
                let enum_specifier = ast::handle_enum_specifier(&CTX, node, src);
                let _ = write!(result, "{};", enum_specifier.trim_end());
            },
            "decltype" => result += &handle_decltype(node, src),
            "dependent_type" => result += &handle_dependent_type(node, src),
            "identifier" => result += ast::handle_identifier(&CTX, node, src),
            "placeholder_type_specifier" => result += handle_placeholder_type_specifier(node, src).trim(),
            "primitive_type" => result += ast::handle_primitive_type(node, src),
            "qualified_identifier" => result += &handle_qualified_identifier(node, src),
            "sized_type_specifier" => result += &ast::handle_sized_type_specifier(&CTX, node, src),
            "template_type" => result += &handle_template_type(node, src),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_comment_to_result(&mut result, &comment, node.start_byte(), src, "", "\n", true);
            },
            "template" => result += "template ",
            ";" => (),
            _ => {
                eprintln!("You shouldn't be here (cpp template_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_template_parameter_list(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "type_parameter_declaration" => {
                let type_parameter_declaration = handle_type_parameter_declaration(node, src);
                result += &type_parameter_declaration;
            },
            "parameter_declaration" => {
                let parameter_declaration = ast::handle_parameter_declaration(&CTX, node, src);
                result += &parameter_declaration;
            },
            "variadic_parameter_declaration" => {
                let variadic_parameter_declaration = handle_variadic_parameter_declaration(node, src);
                result += &variadic_parameter_declaration;
            },
            "variadic_type_parameter_declaration" => {
                let variadic_type_parameter_declaration = handle_variadic_type_parameter_declaration(node, src);
                result += &variadic_type_parameter_declaration;
            },
            "optional_type_parameter_declaration" => {
                let optional_type_parameter_declaration = handle_optional_type_parameter_declaration(node, src);
                result += &optional_type_parameter_declaration;
            },
            "optional_parameter_declaration" => {
                let optional_parameter_declaration = handle_optional_parameter_declaration(node, src);
                result += &optional_parameter_declaration;
            },
            "template_template_parameter_declaration" => {
                let ttpd = handle_template_template_parameter_declaration(node, src);
                result += &ttpd;
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "<" => result += "<",
            ">" => result += ">",
            "," => result += ", ",
            _ => {
                eprintln!("You shouldn't be here (cpp template_parameter_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_type_parameter_declaration(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "typename" => result += "typename ",
            "class" => result += "class ",
            _ => {
                eprintln!("You shouldn't be here (type_parameter_declaration): {} : {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result.trim_end().to_string();
}

fn handle_access_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "public" => result += "public:",
            "private" => result += "private:",
            "protected" => result += "protected:",
            _ => {
                eprintln!("You shouldn't be here (cpp access_specifier): {} : {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_try_statement(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut has_init_list = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "try" => parts.push(Cow::Borrowed("try")),
            "field_initializer_list" => {
                has_init_list = true;
                let fil = handle_field_initializer_list(node, src);
                if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}\n{}\n", last, fil.trim_end()));
                } else {
                    parts.push(Cow::Owned(format!("{}\n", fil.trim_end())));
                }
            },
            "compound_statement" => {
                let compound_statement = ast::handle_compound_statement(&CTX, node, src);
                if has_init_list {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, compound_statement));
                    } else {
                        parts.push(Cow::from(compound_statement));
                    }
                    has_init_list = false;
                } else {
                    parts.push(Cow::from(compound_statement));
                }
            },
            "catch_clause" => {
                let catch_clause = handle_catch_clause(node, src);
                parts.push(Cow::from(catch_clause));
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                eprintln!("You shouldn't be here (cpp try_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let result = parts.join(" ");
    return result;
}

fn handle_catch_clause(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "catch" => parts.push(Cow::Borrowed("catch")),
            "parameter_list" => {
                let parameter_list = ast::handle_parameter_list(&CTX, node, src);
                parts.push(Cow::from(parameter_list));
            },
            "compound_statement" => {
                let compound_statement = ast::handle_compound_statement(&CTX, node, src);
                parts.push(Cow::from(compound_statement));
            },
            _ => {
                eprintln!("You shouldn't be here (cpp catch_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let result = parts.join(" ");
    return result;
}

fn handle_lambda_expression(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "lambda_capture_specifier" => {
                let lambda_capture_specifier = handle_lambda_capture_specifier(node, src);
                parts.push(Cow::from(lambda_capture_specifier));
            },
            "abstract_function_declarator" => {
                let abstract_function_declarator = ast::handle_abstract_function_declarator(&CTX, node, src);
                parts.push(Cow::from(abstract_function_declarator));
            },
            "compound_statement" => {
                let compound_statement = ast::handle_compound_statement(&CTX, node, src);
                parts.push(Cow::from(compound_statement));
            },
            "lambda_expression" => {
                let lambda_expression = handle_lambda_expression(node, src);
                parts.push(Cow::from(lambda_expression));
            },
            "template_parameter_list" => {
                let tpl = handle_template_parameter_list(node, src);
                parts.push(Cow::from(tpl));
            },
            "attribute_specifier" | "attribute_declaration" => {
                parts.push(Cow::Borrowed(ast::handle_attribute(node, src)));
            },
            "requires_clause" => {
                parts.push(Cow::Owned(handle_requires_clause(node, src)));
            },
            "throw_specifier" => {
                parts.push(Cow::Owned(handle_throw_specifier(node, src)));
            },
            "mutable" | "constexpr" | "consteval" | "static" => {
                parts.push(Cow::Borrowed(node.grammar_name()));
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                parts.push(Cow::from(error));
            },
            ";" => (), // handled in compound_statement
            _ => {
                eprintln!("You shouldn't be here (cpp lambda_expression): {} : {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let mut result = parts.join(" ");
    // This function happens to work here too
    result = spacing_utils::remove_object_constructor_space(&result);
    return result;
}

fn handle_lambda_capture_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                result += &handle_qualified_identifier(node, src);
            },
            "lambda_default_capture" => {
                result += handle_lambda_default_capture(node, src);
            },
            "..." => result += "...",
            "init_declarator" => {
                result += ast::handle_init_declarator(&CTX, node, src).as_str();
            },
            "assignment_expression" => {
                result += ast::handle_assignment_expression(&CTX, node, src).as_str();
            },
            "parameter_pack_expansion" => {
                result += handle_parameter_pack_expansion(node, src).as_str();
            },
            "lambda_capture_initializer" => {
                result += handle_lambda_capture_initializer(node, src).as_str();
            },
            "this" => result += "this",
            "&" => result += "&",
            "*" => result += "*",
            "=" => result += " = ",
            "," => result += ", ",
            "[" => result += "[",
            "]" => result += "]",
            _ => {
                eprintln!("You shouldn't be here (cpp lambda_capture_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_namespace_alias_definition(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "namespace" => parts.push(Cow::Borrowed("namespace")),
            "=" => parts.push(Cow::Borrowed("=")),
            ";" => parts.push(Cow::Borrowed(";")),
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                parts.push(Cow::from(identifier));
            },
            "nested_namespace_specifier" => {
                let nested_namespace_specifier = handle_nested_namespace_specifier(node, src);
                parts.push(Cow::from(nested_namespace_specifier));
            },
            _ => {
                eprintln!("You shouldn't be here (cpp namespace_alias_definition): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let mut result = parts.join(" ");
    result = spacing_utils::remove_unnecessary_spaces(&result);
    return result;
}

fn handle_nested_namespace_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "nested_namespace_specifier" => {
                let nested = handle_nested_namespace_specifier(node, src);
                result += &nested;
            },
            "inline" => result += "inline ",
            "::" => {
                if node.is_missing() {
                    if !result.is_empty() && !result.ends_with(' ') {
                        result += " ";
                    }
                } else {
                    result += "::";
                }
            },
            _ => {
                eprintln!("You shouldn't be here (cpp nested_namespace_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_alias_declaration(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "using" => parts.push(Cow::Borrowed("using")),
            ";" => parts.push(Cow::Borrowed(";")),
            "=" => parts.push(Cow::Borrowed("=")),
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                parts.push(Cow::from(identifier));
            },
            "type_descriptor" => {
                let type_descriptor = ast::handle_type_descriptor(&CTX, node, src);
                parts.push(Cow::from(type_descriptor));
            },
            "dependent_type" => {
                let dependent_type = handle_dependent_type(node, src);
                parts.push(Cow::from(dependent_type));
            },
            "attribute_specifier" | "attribute_declaration" => {
                parts.push(Cow::Borrowed(ast::handle_attribute(node, src)));
            },
            "requires_clause" => {
                parts.push(Cow::Owned(handle_requires_clause(node, src)));
            },
            "throw_specifier" => {
                parts.push(Cow::Owned(handle_throw_specifier(node, src)));
            },
            "mutable" | "constexpr" | "consteval" | "static" => {
                parts.push(Cow::Borrowed(node.grammar_name()));
            },
            _ => {
                eprintln!("You shouldn't be here (cpp alias_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let mut result = parts.join(" ");
    result = spacing_utils::remove_unnecessary_spaces(&result);
    return result;
}

fn handle_new_expression(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "::" => result += "::",
            "new" => result += "new ",
            "identifier" => {
                if result.ends_with(')') {
                    result.push(' ');
                }
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                if result.ends_with(')') {
                    result.push(' ');
                }
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "template_type" => {
                if result.ends_with(')') {
                    result.push(' ');
                }
                let template_type = handle_template_type(node, src);
                result += &template_type;
            },
            "primitive_type" => {
                if result.ends_with(')') {
                    result.push(' ');
                }
                let primitive_type = ast::handle_primitive_type(node, src);
                result += &primitive_type;
            },
            "placement_argument_list" => {
                let argument_list = ast::handle_argument_list(&CTX, node, src);
                let _ = write!(result, "{} ", argument_list);
            },
            "argument_list" => {
                let argument_list = ast::handle_argument_list(&CTX, node, src);
                result += &argument_list;
            },
            "new_declarator" => {
                result += &handle_new_declarator(node, src);
            },
            "class_specifier" => {
                if result.ends_with(')') { result.push(' '); }
                result += &handle_class_specifier(node, src);
            },
            "struct_specifier" => {
                if result.ends_with(')') { result.push(' '); }
                result += &ast::handle_struct_specifier(&CTX, node, src);
            },
            "union_specifier" => {
                if result.ends_with(')') { result.push(' '); }
                result += &ast::handle_union_specifier(&CTX, node, src);
            },
            "enum_specifier" => {
                if result.ends_with(')') { result.push(' '); }
                result += &ast::handle_enum_specifier(&CTX, node, src);
            },
            "sized_type_specifier" => {
                if result.ends_with(')') { result.push(' '); }
                result += &ast::handle_sized_type_specifier(&CTX, node, src);
            },
            "decltype" => {
                if result.ends_with(')') { result.push(' '); }
                result += &handle_decltype(node, src);
            },
            "dependent_type" => {
                if result.ends_with(')') { result.push(' '); }
                result += &handle_dependent_type(node, src);
            },
            "placeholder_type_specifier" => {
                if result.ends_with(')') { result.push(' '); }
                result += handle_placeholder_type_specifier(node, src).trim();
            },
            "initializer_list" => {
                let initializer_list = ast::handle_initializer_list(&CTX, node, src);
                result += &initializer_list;
            },
            "template_method" => {
                result += &handle_template_method(node, src);
            },
            "..." => result += "...",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                eprintln!("You shouldn't be here (cpp new_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_namespace_definition(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "inline" => temp += "inline ",
            "namespace" => temp += "namespace ",
            "attribute_declaration" | "attribute_specifier" => {
                let _ = write!(temp, "{} ", ast::handle_attribute(node, src));
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut temp, &comment, node.start_byte(), node.end_byte(), src);
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                temp += &identifier;
            },
            "nested_namespace_specifier" => {
                let nested = handle_nested_namespace_specifier(node, src);
                temp += &nested;
            },
            "::" => temp += "::",
            "declaration_list" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(temp.trim_end().to_string()));
                    temp = String::new();
                }
                let declaration_list = ast::handle_declaration_list(&CTX, node, src);
                parts.push(Cow::from(declaration_list));
            },
            _ => {
                eprintln!("You shouldn't be here (cpp namespace_definition): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let result = parts.join("\n");
    return result;
}

fn handle_structured_binding_declarator(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "[" => result += "[",
            "]" => result += "]",
            "," => result += ", ",
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            _ => {
                eprintln!("You shouldn't be here (cpp structured_binding_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_static_assert_declaration(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "static_assert" => result += "static_assert",
            "binary_expression" => {
                let binary_expression = ast::handle_binary_expression(&CTX, node, src);
                result += &binary_expression;
            },
            "unary_expression" => {
                let unary_expression = ast::handle_unary_expression(&CTX, node, src);
                result += &unary_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = ast::handle_parenthesized_expression(&CTX, node, src);
                result += &parenthesized_expression;
            },
            "call_expression" => {
                let call_expression = ast::handle_call_expression(&CTX, node, src);
                result += &call_expression;
            },
            "template_function" => {
                let template_function = handle_template_function(node, src);
                result += &template_function;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "string_literal" => {
                let string_literal = ast::handle_string_literal(&CTX, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = ast::handle_concatenated_string(&CTX, node, src);
                result += &concatenated_string;
            },
            "true" => result += "true",
            "false" => result += "false",
            "(" => result += "(",
            ")" => result += ")",
            "," => result += ", ",
            ";" => result += ";",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp static_assert_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_static_assert<'a>(_root: Node, _src: &'a str) -> &'a str {
    "static_assert"
}

fn handle_placeholder_type_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                let _ = write!(result, "{} ", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                let _ = write!(result, "{} ", qualified_identifier);
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                let _ = write!(result, "{} ", template_type);
            },
            "decltype" => {
                let decltype = handle_decltype(node, src);
                result += &decltype;
            },
            "class_specifier" => {
                let _ = write!(result, "{} ", handle_class_specifier(node, src));
            },
            "struct_specifier" => {
                let _ = write!(result, "{} ", ast::handle_struct_specifier(&CTX, node, src));
            },
            "union_specifier" => {
                let _ = write!(result, "{} ", ast::handle_union_specifier(&CTX, node, src));
            },
            "enum_specifier" => {
                let _ = write!(result, "{} ", ast::handle_enum_specifier(&CTX, node, src));
            },
            "dependent_type" => {
                let _ = write!(result, "{} ", handle_dependent_type(node, src));
            },
            "placeholder_type_specifier" => {
                let _ = write!(result, "{} ", handle_placeholder_type_specifier(node, src).trim());
            },
            "primitive_type" => {
                let _ = write!(result, "{} ", ast::handle_primitive_type(node, src));
            },
            "sized_type_specifier" => {
                let _ = write!(result, "{} ", ast::handle_sized_type_specifier(&CTX, node, src));
            },
            "auto" => result += "auto ",
            _ => {
                eprintln!("You shouldn't be here (cpp placeholder_type_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_variadic_parameter_declaration(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => parts.push(Cow::from(ast::handle_identifier(&CTX, node, src).to_string())),
            "qualified_identifier" => parts.push(Cow::from(handle_qualified_identifier(node, src))),
            "template_type" => parts.push(Cow::from(handle_template_type(node, src))),
            "type_qualifier" => parts.push(Cow::from(ast::handle_type_qualifier(&CTX, node, src).to_string())),
            "primitive_type" => parts.push(Cow::from(ast::handle_primitive_type(node, src).to_string())),
            "reference_declarator" => parts.push(Cow::from(handle_reference_declarator(node, src))),
            "pointer_declarator" => parts.push(Cow::from(ast::handle_pointer_declarator(&CTX, node, src))),
            "attribute_specifier" | "attribute_declaration" => parts.push(Cow::Borrowed(ast::handle_attribute(node, src))),
            "ms_declspec_modifier" => parts.push(Cow::from(ast::handle_ms_declspec_modifier(&CTX, node, src))),
            "class_specifier" => parts.push(Cow::from(handle_class_specifier(node, src))),
            "struct_specifier" => parts.push(Cow::from(ast::handle_struct_specifier(&CTX, node, src))),
            "union_specifier" => parts.push(Cow::from(ast::handle_union_specifier(&CTX, node, src))),
            "enum_specifier" => parts.push(Cow::from(ast::handle_enum_specifier(&CTX, node, src))),
            "sized_type_specifier" => parts.push(Cow::from(ast::handle_sized_type_specifier(&CTX, node, src))),
            "storage_class_specifier" => parts.push(Cow::from(ast::handle_storage_class_specifier(&CTX, node, src))),
            "decltype" => parts.push(Cow::from(handle_decltype(node, src))),
            "dependent_type" => parts.push(Cow::from(handle_dependent_type(node, src))),
            "placeholder_type_specifier" => parts.push(Cow::from(handle_placeholder_type_specifier(node, src).trim().to_string())),
            "virtual" => parts.push(Cow::Borrowed("virtual")),
            "variadic_declarator" => {
                let vd = handle_variadic_declarator(node, src);
                if vd.starts_with("...") && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, vd));
                    }
                } else {
                    parts.push(Cow::from(vd));
                }
            },
            _ => {
                eprintln!("You shouldn't be here: (cpp handle_variadic_parameter_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return spacing_utils::remove_reference_spaces(&parts.join(" "));
}

fn handle_variadic_type_parameter_declaration(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "reference_declarator" => {
                let reference_declarator = handle_reference_declarator(node, src);
                result += &reference_declarator;
            },
            "typename" => result += "typename",
            "class" => result += "class",
            "..." => result += "... ",
            _ => {
                eprintln!("You shouldn't be here: (cpp handle_variadic_type_parameter_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result.trim_end().to_string();
}

fn handle_variadic_declarator(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "..." => result += "... ",
            _ => {
                eprintln!("You shouldn't be here (cpp variadic_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result.trim_end().to_string();
}

fn handle_base_class_clause(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "access_specifier" => {
                parts.push(Cow::from(node.utf8_text(src.as_bytes()).unwrap_or("").trim().to_string()));
            },
            "public" | "private" | "protected" | "virtual" => {
                parts.push(Cow::from(node.grammar_name().to_string()));
            },
            "identifier" => {
                parts.push(Cow::from(ast::handle_identifier(&CTX, node, src).to_string()));
            },
            "template_type" => {
                parts.push(Cow::from(handle_template_type(node, src)));
            },
            "qualified_identifier" => {
                parts.push(Cow::from(handle_qualified_identifier(node, src)));
            },
            "decltype" => {
                parts.push(Cow::from(handle_decltype(node, src)));
            },
            "attribute_declaration" | "attribute_specifier" => {
                parts.push(Cow::Borrowed(ast::handle_attribute(node, src)));
            },
            "..." => parts.push(Cow::Borrowed("...")),
            ":" => parts.push(Cow::Borrowed(":")),
            "," => parts.push(Cow::Borrowed(",")),
            _ => {
                eprintln!("You shouldn't be here (cpp base_class_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let mut result = parts.join(" ");
    if result.contains(",") {
        result = spacing_utils::remove_whitespace_before_commas(&result);
    }
    return result;
}

fn handle_parameter_pack_expansion(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "type_descriptor" => {
                let type_descriptor = ast::handle_type_descriptor(&CTX, node, src);
                result += &type_descriptor;
            },
            "call_expression" => {
                let call_expression = ast::handle_call_expression(&CTX, node, src);
                result += &call_expression;
            },
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "binary_expression" => {
                let binary_expression = ast::handle_binary_expression(&CTX, node, src);
                result += &binary_expression;
            },
            "..." => result += "...",
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp parameter_pack_expansion): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_optional_type_parameter_declaration(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => parts.push(Cow::from(ast::handle_identifier(&CTX, node, src).to_string())),
            "qualified_identifier" => parts.push(Cow::from(handle_qualified_identifier(node, src))),
            "template_type" => parts.push(Cow::from(handle_template_type(node, src))),
            "type_descriptor" => parts.push(Cow::from(ast::handle_type_descriptor(&CTX, node, src))),
            "primitive_type" => parts.push(Cow::from(ast::handle_primitive_type(node, src).to_string())),
            "typename" => parts.push(Cow::Borrowed("typename")),
            "class" => parts.push(Cow::Borrowed("class")),
            "class_specifier" => parts.push(Cow::from(handle_class_specifier(node, src))),
            "struct_specifier" => parts.push(Cow::from(ast::handle_struct_specifier(&CTX, node, src))),
            "union_specifier" => parts.push(Cow::from(ast::handle_union_specifier(&CTX, node, src))),
            "enum_specifier" => parts.push(Cow::from(ast::handle_enum_specifier(&CTX, node, src))),
            "sized_type_specifier" => parts.push(Cow::from(ast::handle_sized_type_specifier(&CTX, node, src))),
            "decltype" => parts.push(Cow::from(handle_decltype(node, src))),
            "dependent_type" => parts.push(Cow::from(handle_dependent_type(node, src))),
            "placeholder_type_specifier" => parts.push(Cow::from(handle_placeholder_type_specifier(node, src).trim().to_string())),
            "=" => parts.push(Cow::Borrowed("=")),
            _ => {
                eprintln!("You shouldn't be here (cpp optional_type_parameter_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return parts.join(" ");
}

fn handle_decltype(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "sizeof_expression" => {
                let sizeof_expression = ast::handle_sizeof_expression(&CTX, node, src);
                result += &sizeof_expression;
            },
            "alignof_expression" => {
                result += &ast::handle_alignof_expression(&CTX, node, src);
            },
            "fold_expression" => {
                result += &handle_fold_expression(node, src);
            },
            "user_defined_literal" => {
                result += handle_user_defined_literal(node, src);
            },
            "requires_expression" => {
                result += &handle_requires_expression(node, src);
            },
            "identifier" => result += ast::handle_identifier(&CTX, node, src),
            "qualified_identifier" => result += &handle_qualified_identifier(node, src),
            "call_expression" => result += ast::handle_call_expression(&CTX, node, src).as_str(),
            "field_expression" => result += ast::handle_field_expression(&CTX, node, src).as_str(),
            "binary_expression" => result += ast::handle_binary_expression(&CTX, node, src).as_str(),
            "unary_expression" => result += ast::handle_unary_expression(&CTX, node, src).as_str(),
            "decltype" => {
                if node.child_count() == 0 {
                    result += "decltype";
                } else {
                    result += handle_decltype(node, src).as_str();
                }
            },
            "auto" => result += "auto",
            "(" => result += "(",
            ")" => result += ")",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp decltype): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_destructor_name(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                result += &template_type;
            },
            "destructor_name" => {
                let destructor_name = handle_destructor_name(node, src);
                result += &destructor_name;
            },
            "::" => {
                if node.is_missing() {
                    if !result.is_empty() && !result.ends_with(' ') {
                        result += " ";
                    }
                } else {
                    result += "::";
                }
            },
            "~" => result += "~",
            _ => {
                eprintln!("You shouldn't be here (cpp destructor_name): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_friend_declaration(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                result += &qualified_identifier;
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                result += &template_type;
            },
            "declaration" => {
                let declaration = ast::handle_declaration(&CTX, node, src);
                result += &declaration;
            },
            "function_definition" => {
                let function_definition = ast::handle_function_definition(&CTX, node, src);
                result += &function_definition;
            },
            "friend" => result += "friend ",
            "constexpr" => result += "constexpr ",
            "consteval" => result += "consteval ",
            "inline" => result += "inline ",
            "class" => result += "class ",
            "struct" => result += "struct ",
            "union" => result += "union ",
            "typename" => result += "typename ",
            ";" => result += ";",
            _ => {
                eprintln!("You shouldn't be here (cpp friend_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_pointer_type_declarator(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "pointer_type_declarator" => {
                let inner = handle_pointer_type_declarator(node, src);
                result += &inner;
            },
            "function_declarator" => {
                let function_declarator = ast::handle_function_declarator(&CTX, node, src);
                let _ = write!(result, " {}", function_declarator);
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = ast::handle_parenthesized_declarator(&CTX, node, src);
                let _ = write!(result, " {}", parenthesized_declarator);
            },
            "type_qualifier" => {
                let type_qualifier = ast::handle_type_qualifier(&CTX, node, src);
                let _ = write!(result, " {}", type_qualifier);
            },
            "ms_pointer_modifier" => {
                let modifier = ast::handle_ms_pointer_modifier(node, src);
                let _ = write!(result, " {}", modifier);
            },
            "ms_based_modifier" => {
                let modifier = ast::handle_ms_based_modifier(&CTX, node, src);
                let _ = write!(result, " {}", modifier);
            },
            "array_declarator" => {
                let ad = ast::handle_array_declarator(&CTX, node, src);
                let _ = write!(result, " {}", ad);
            },
            "attributed_declarator" => {
                let ad = ast::handle_attributed_declarator(&CTX, node, src);
                let _ = write!(result, " {}", ad);
            },
            "primitive_type" => {
                let pt = ast::handle_primitive_type(node, src);
                let _ = write!(result, " {}", pt);
            },
            "reference_declarator" => {
                let rd = handle_reference_declarator(node, src);
                let _ = write!(result, " {}", rd);
            },
            "ERROR" => {
                let error = ast::handle_error(&CTX, node, src);
                let _ = write!(result, " {}", error);
            },
            "*" => result += "*",
            _ => {
                eprintln!("You shouldn't be here (cpp pointer_type_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_optional_parameter_declaration(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => parts.push(Cow::Borrowed(ast::handle_identifier(&CTX, node, src))),
            "qualified_identifier" => parts.push(handle_qualified_identifier(node, src)),
            "primitive_type" => parts.push(Cow::Borrowed(ast::handle_primitive_type(node, src))),
            "sized_type_specifier" => parts.push(Cow::from(ast::handle_sized_type_specifier(&CTX, node, src))),
            "struct_specifier" => parts.push(Cow::from(ast::handle_struct_specifier(&CTX, node, src))),
            "enum_specifier" => parts.push(Cow::from(ast::handle_enum_specifier(&CTX, node, src))),
            "number_literal" => parts.push(Cow::Borrowed(ast::handle_number_literal(node, src))),
            "char_literal" => parts.push(Cow::Borrowed(ast::handle_char_literal(node, src))),
            "type_qualifier" => parts.push(Cow::Borrowed(ast::handle_type_qualifier(&CTX, node, src))),
            "template_type" => parts.push(Cow::from(handle_template_type(node, src))),
            "dependent_type" => parts.push(Cow::from(handle_dependent_type(node, src))),
            "reference_declarator" => parts.push(Cow::from(handle_reference_declarator(node, src))),
            "abstract_reference_declarator" => parts.push(Cow::from(handle_abstract_reference_declarator(node, src))),
            "abstract_pointer_declarator" => parts.push(Cow::from(ast::handle_abstract_pointer_declarator(&CTX, node, src))),
            "abstract_function_declarator" => parts.push(Cow::from(ast::handle_abstract_function_declarator(&CTX, node, src))),
            "abstract_parenthesized_declarator" => parts.push(Cow::from(ast::handle_abstract_parenthesized_declarator(&CTX, node, src))),
            "abstract_array_declarator" => parts.push(Cow::from(ast::handle_abstract_array_declarator(&CTX, node, src))),
            "function_declarator" => parts.push(Cow::from(ast::handle_function_declarator(&CTX, node, src))),
            "parenthesized_declarator" => parts.push(Cow::from(ast::handle_parenthesized_declarator(&CTX, node, src))),
            "array_declarator" => parts.push(Cow::from(ast::handle_array_declarator(&CTX, node, src))),
            "compound_literal_expression" => parts.push(Cow::from(ast::handle_compound_literal_expression(&CTX, node, src))),
            "initializer_list" => parts.push(Cow::from(ast::handle_initializer_list(&CTX, node, src))),
            "string_literal" => parts.push(Cow::from(ast::handle_string_literal(&CTX, node, src))),
            "concatenated_string" => parts.push(Cow::from(ast::handle_concatenated_string(&CTX, node, src))),
            "raw_string_literal" => parts.push(Cow::Borrowed(ast::handle_raw_string_literal(node, src))),
            "pointer_declarator" => parts.push(Cow::from(ast::handle_pointer_declarator(&CTX, node, src))),
            "call_expression" => parts.push(Cow::from(ast::handle_call_expression(&CTX, node, src))),
            "cast_expression" => parts.push(Cow::from(ast::handle_cast_expression(&CTX, node, src))),
            "binary_expression" => parts.push(Cow::from(ast::handle_binary_expression(&CTX, node, src))),
            "unary_expression" => parts.push(Cow::from(ast::handle_unary_expression(&CTX, node, src))),
            "field_expression" => parts.push(Cow::from(ast::handle_field_expression(&CTX, node, src))),
            "subscript_expression" => parts.push(Cow::from(ast::handle_subscript_expression(&CTX, node, src))),
            "sizeof_expression" => parts.push(Cow::from(ast::handle_sizeof_expression(&CTX, node, src))),
            "alignof_expression" => parts.push(Cow::from(ast::handle_alignof_expression(&CTX, node, src))),
            "fold_expression" => parts.push(Cow::from(handle_fold_expression(node, src))),
            "user_defined_literal" => parts.push(Cow::Borrowed(handle_user_defined_literal(node, src))),
            "requires_expression" => parts.push(Cow::from(handle_requires_expression(node, src))),
            "parenthesized_expression" => parts.push(Cow::from(ast::handle_parenthesized_expression(&CTX, node, src))),
            "attribute_specifier" | "attribute_declaration" => parts.push(Cow::Borrowed(ast::handle_attribute(node, src))),
            "attributed_declarator" => parts.push(Cow::from(ast::handle_attributed_declarator(&CTX, node, src))),
            "ms_declspec_modifier" => parts.push(Cow::from(ast::handle_ms_declspec_modifier(&CTX, node, src))),
            "class_specifier" => parts.push(Cow::from(handle_class_specifier(node, src))),
            "union_specifier" => parts.push(Cow::from(ast::handle_union_specifier(&CTX, node, src))),
            "storage_class_specifier" => parts.push(Cow::from(ast::handle_storage_class_specifier(&CTX, node, src))),
            "decltype" => parts.push(Cow::from(handle_decltype(node, src))),
            "placeholder_type_specifier" => parts.push(Cow::from(handle_placeholder_type_specifier(node, src).trim().to_string())),
            "destructor_name" => parts.push(Cow::from(handle_destructor_name(node, src))),
            "operator_name" => parts.push(Cow::from(handle_operator_name(node, src))),
            "structured_binding_declarator" => parts.push(Cow::from(handle_structured_binding_declarator(node, src))),
            "virtual" => parts.push(Cow::Borrowed("virtual")),
            "null" => parts.push(Cow::from(handle_null(node, src).to_string())),
            "this" => parts.push(Cow::Borrowed("this")),
            "ERROR" => parts.push(Cow::from(ast::handle_error(&CTX, node, src))),
            "=" => parts.push(Cow::Borrowed("=")),
            "true" => parts.push(Cow::Borrowed("true")),
            "false" => parts.push(Cow::Borrowed("false")),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    eprintln!("You shouldn't be here (cpp optional_parameter_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    let mut result = parts.join(" ");
    result = spacing_utils::remove_unnecessary_spaces_owned(result);
    result = spacing_utils::remove_reference_spaces_owned(result);
    return result;
}

fn handle_namespace<'a>(_root: Node, _src: &'a str) -> &'a str {
    "namespace"
}

fn handle_default_method_clause(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "=" => result += " = ",
            ";" => result += ";",
            "default" => result += "default",
            _ => {
                eprintln!("You shouldn't be here (cpp default_method_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_delete_method_clause(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "=" => result += " = ",
            ";" => result += ";",
            "delete" => result += "delete",
            _ => {
                eprintln!("You shouldn't be here (cpp delete_method_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_explicit_function_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "explicit" => result += "explicit",
            "(" => result += "(",
            ")" => result += ")",
            "binary_expression" => result += ast::handle_binary_expression(&CTX, node, src).as_str(),
            "identifier" => result += ast::handle_identifier(&CTX, node, src),
            "true" => result += "true",
            "false" => result += "false",
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!("You shouldn't be here (cpp explicit_function_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    if result.is_empty() {
        result = "explicit".to_string();
    }
    return result;
}

fn handle_virtual_specifier<'a>(root: Node, src: &'a str) -> &'a str {
    let mut result = "";
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "final" => result = "final",
            "override" => result = "override",
            _ => {
                eprintln!("You shouldn't be here (cpp virtual_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    if result.is_empty() {
        return root.utf8_text(src.as_bytes()).unwrap_or("");
    }
    result
}

fn handle_trailing_return_type(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "->" => result += "-> ",
            "type_descriptor" => result += ast::handle_type_descriptor(&CTX, node, src).as_str(),
            "decltype" => result += handle_decltype(node, src).as_str(),
            "placeholder_type_specifier" => result += handle_placeholder_type_specifier(node, src).trim(),
            _ => {
                eprintln!("You shouldn't be here (cpp trailing_return_type): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_operator_name(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "operator" => result += "operator",
            "new" => result += " new",
            "delete" => result += " delete",
            "co_await" => result += " co_await",
            _ => result += node.utf8_text(src.as_bytes()).unwrap_or(""),
        }
    }
    if result.is_empty() {
        result = root.utf8_text(src.as_bytes()).unwrap_or("").to_string();
    }
    return result;
}

fn handle_template_method(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "template" => result += "template ",
            "identifier" => result += ast::handle_identifier(&CTX, node, src),
            "operator_name" => result += handle_operator_name(node, src).as_str(),
            "template_argument_list" => result += handle_template_argument_list(node, src).as_str(),
            _ => {
                eprintln!("You shouldn't be here (cpp template_method): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_template_instantiation(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "extern" => parts.push(Cow::Borrowed("extern")),
            "template" => parts.push(Cow::Borrowed("template")),
            "class" => parts.push(Cow::Borrowed("class")),
            "struct" => parts.push(Cow::Borrowed("struct")),
            "class_specifier" => parts.push(Cow::from(handle_class_specifier(node, src))),
            "struct_specifier" => parts.push(Cow::from(ast::handle_struct_specifier(&CTX, node, src))),
            "declaration" => parts.push(Cow::from(ast::handle_declaration(&CTX, node, src))),
            "qualified_identifier" => parts.push(Cow::from(handle_qualified_identifier(node, src))),
            "template_type" => parts.push(Cow::from(handle_template_type(node, src))),
            "identifier" => parts.push(Cow::from(ast::handle_identifier(&CTX, node, src).to_string())),
            "type_qualifier" => parts.push(Cow::from(ast::handle_type_qualifier(&CTX, node, src).to_string())),
            "primitive_type" => parts.push(Cow::from(ast::handle_primitive_type(node, src).to_string())),
            "function_declarator" => parts.push(Cow::from(ast::handle_function_declarator(&CTX, node, src))),
            "pointer_declarator" => parts.push(Cow::from(ast::handle_pointer_declarator(&CTX, node, src))),
            "reference_declarator" => parts.push(Cow::from(handle_reference_declarator(node, src))),
            "array_declarator" => parts.push(Cow::from(ast::handle_array_declarator(&CTX, node, src))),
            "attributed_declarator" => parts.push(Cow::from(ast::handle_attributed_declarator(&CTX, node, src))),
            "parenthesized_declarator" => parts.push(Cow::from(ast::handle_parenthesized_declarator(&CTX, node, src))),
            "structured_binding_declarator" => parts.push(Cow::from(handle_structured_binding_declarator(node, src))),
            "attribute_declaration" | "attribute_specifier" => parts.push(Cow::Borrowed(ast::handle_attribute(node, src))),
            "ms_declspec_modifier" => parts.push(Cow::from(ast::handle_ms_declspec_modifier(&CTX, node, src))),
            "storage_class_specifier" => parts.push(Cow::from(ast::handle_storage_class_specifier(&CTX, node, src))),
            "sized_type_specifier" => parts.push(Cow::from(ast::handle_sized_type_specifier(&CTX, node, src))),
            "union_specifier" => parts.push(Cow::from(ast::handle_union_specifier(&CTX, node, src))),
            "enum_specifier" => parts.push(Cow::from(ast::handle_enum_specifier(&CTX, node, src))),
            "decltype" => parts.push(Cow::from(handle_decltype(node, src))),
            "dependent_type" => parts.push(Cow::from(handle_dependent_type(node, src))),
            "placeholder_type_specifier" => parts.push(Cow::from(handle_placeholder_type_specifier(node, src).trim().to_string())),
            "destructor_name" => parts.push(Cow::from(handle_destructor_name(node, src))),
            "operator_name" => parts.push(Cow::from(handle_operator_name(node, src))),
            "template_function" => parts.push(Cow::from(handle_template_function(node, src))),
            "virtual" => parts.push(Cow::Borrowed("virtual")),
            ";" => parts.push(Cow::Borrowed(";")),
            _ => {
                eprintln!("You shouldn't be here (cpp template_instantiation): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    let result = parts.join(" ");
    return spacing_utils::remove_unnecessary_spaces(&result);
}

fn handle_delete_expression(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "::" => result += "::",
            "delete" => result += "delete",
            "[" => result += "[",
            "]" => result += "]",
            "identifier" => { let _ = write!(result, " {}", ast::handle_identifier(&CTX, node, src)); },
            "qualified_identifier" => { let _ = write!(result, " {}", handle_qualified_identifier(node, src)); },
            "field_expression" => { let _ = write!(result, " {}", ast::handle_field_expression(&CTX, node, src)); },
            "subscript_expression" => { let _ = write!(result, " {}", ast::handle_subscript_expression(&CTX, node, src)); },
            "pointer_expression" => { let _ = write!(result, " {}", ast::handle_pointer_expression(&CTX, node, src)); },
            "call_expression" => { let _ = write!(result, " {}", ast::handle_call_expression(&CTX, node, src)); },
            "parenthesized_expression" => { let _ = write!(result, " {}", ast::handle_parenthesized_expression(&CTX, node, src)); },
            "this" => result += " this",
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    let _ = write!(result, " {}", expr);
                } else {
                    eprintln!("You shouldn't be here (cpp delete_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    return result;
}

fn handle_throw_statement(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "throw" => parts.push(Cow::Borrowed("throw")),
            "call_expression" => parts.push(Cow::from(ast::handle_call_expression(&CTX, node, src))),
            "identifier" => parts.push(Cow::from(ast::handle_identifier(&CTX, node, src).to_string())),
            "qualified_identifier" => parts.push(Cow::from(handle_qualified_identifier(node, src))),
            "string_literal" => parts.push(Cow::from(ast::handle_string_literal(&CTX, node, src))),
            "number_literal" => parts.push(Cow::from(ast::handle_number_literal(node, src).to_string())),
            "new_expression" => parts.push(Cow::from(handle_new_expression(node, src))),
            "binary_expression" => parts.push(Cow::from(ast::handle_binary_expression(&CTX, node, src))),
            ";" => parts.push(Cow::Borrowed(";")),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    eprintln!("You shouldn't be here (cpp throw_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                    std::process::exit(1);
                }
            },
        }
    }
    let result = parts.join(" ");
    return spacing_utils::remove_unnecessary_spaces(&result);
}

fn handle_operator_cast(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = ast::handle_identifier(&CTX, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = handle_qualified_identifier(node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "primitive_type" => {
                let primitive_type = ast::handle_primitive_type(node, src);
                let _ = write!(result, " {}", primitive_type);
            },
            "template_type" => {
                let template_type = handle_template_type(node, src);
                let _ = write!(result, " {}", template_type);
            },
            "type_qualifier" => {
                let type_qualifier = ast::handle_type_qualifier(&CTX, node, src);
                let _ = write!(result, " {}", type_qualifier);
            },
            "abstract_pointer_declarator" => {
                let abstract_pointer_declarator = ast::handle_abstract_pointer_declarator(&CTX, node, src);
                result += &abstract_pointer_declarator;
            },
            "abstract_reference_declarator" => {
                let abstract_reference_declarator = handle_abstract_reference_declarator(node, src);
                result += &abstract_reference_declarator;
            },
            "abstract_function_declarator" => {
                let abstract_function_declarator = ast::handle_abstract_function_declarator(&CTX, node, src);
                if abstract_function_declarator.starts_with('(') {
                    result += &abstract_function_declarator;
                } else {
                    let _ = write!(result, " {}", abstract_function_declarator);
                }
            },
            "operator" => result += "operator",
            "virtual" => result += "virtual ",
            "abstract_array_declarator" => result += &ast::handle_abstract_array_declarator(&CTX, node, src),
            "abstract_parenthesized_declarator" => result += &ast::handle_abstract_parenthesized_declarator(&CTX, node, src),
            "attribute_declaration" | "attribute_specifier" => {
                let _ = write!(result, " {}", ast::handle_attribute(node, src));
            },
            "ms_declspec_modifier" => {
                let _ = write!(result, " {}", ast::handle_ms_declspec_modifier(&CTX, node, src));
            },
            "ERROR" => {
                let err = ast::handle_error(&CTX, node, src);
                ast_utils::append_error_token(&mut result, &err, node.end_byte(), src);
            },
            "storage_class_specifier" => {
                let _ = write!(result, " {}", ast::handle_storage_class_specifier(&CTX, node, src));
            },
            "class_specifier" => {
                let _ = write!(result, " {}", handle_class_specifier(node, src));
            },
            "struct_specifier" => {
                let _ = write!(result, " {}", ast::handle_struct_specifier(&CTX, node, src));
            },
            "union_specifier" => {
                let _ = write!(result, " {}", ast::handle_union_specifier(&CTX, node, src));
            },
            "enum_specifier" => {
                let _ = write!(result, " {}", ast::handle_enum_specifier(&CTX, node, src));
            },
            "sized_type_specifier" => {
                let _ = write!(result, " {}", ast::handle_sized_type_specifier(&CTX, node, src));
            },
            "decltype" => {
                let _ = write!(result, " {}", handle_decltype(node, src));
            },
            "dependent_type" => {
                let _ = write!(result, " {}", handle_dependent_type(node, src));
            },
            "placeholder_type_specifier" => {
                let _ = write!(result, " {}", handle_placeholder_type_specifier(node, src).trim());
            },
            _ => {
                eprintln!("You shouldn't be here (cpp operator_cast): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_init_statement(root: Node, src: &str) -> String {
    for node in root.named_children(&mut root.walk()) {
        match node.grammar_name() {
            "declaration" => return ast::handle_declaration(&CTX, node, src),
            "expression_statement" => return ast::handle_expression_statement(&CTX, node, src),
            "alias_declaration" => return handle_alias_declaration(node, src),
            "assignment_expression"
            | "call_expression"
            | "update_expression"
            | "binary_expression"
            | "comma_expression"
            | "unary_expression"
            | "pointer_expression"
            | "field_expression"
            | "subscript_expression" => return ast::handle_expression_statement(&CTX, root, src),
            _ => break,
        }
    }
    ast::handle_declaration(&CTX, root, src)
}

fn handle_dependent_type(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "typename" => result += "typename ",
            "template" => result += "template ",
            "identifier" | "type_identifier" => result += ast::handle_identifier(&CTX, node, src),
            "qualified_identifier" => result += &handle_qualified_identifier(node, src),
            "template_type" => result += handle_template_type(node, src).as_str(),
            "dependent_type" => result += handle_dependent_type(node, src).as_str(),
            "class_specifier" => result += handle_class_specifier(node, src).as_str(),
            "struct_specifier" => result += ast::handle_struct_specifier(&CTX, node, src).as_str(),
            "union_specifier" => result += ast::handle_union_specifier(&CTX, node, src).as_str(),
            "enum_specifier" => result += ast::handle_enum_specifier(&CTX, node, src).as_str(),
            "sized_type_specifier" => result += ast::handle_sized_type_specifier(&CTX, node, src).as_str(),
            "primitive_type" => result += ast::handle_primitive_type(node, src),
            "decltype" => result += handle_decltype(node, src).as_str(),
            "placeholder_type_specifier" => result += handle_placeholder_type_specifier(node, src).trim(),
            _ => {
                eprintln!("You shouldn't be here (cpp dependent_type): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    return result;
}

fn handle_pure_virtual_clause(root: Node, src: &str) -> String {
    if root.utf8_text(src.as_bytes()).unwrap_or("").trim_end().ends_with(';') {
        " = 0;".to_string()
    } else {
        " = 0".to_string()
    }
}

fn handle_dependent_name(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "template" => result += "template ",
            "identifier" | "field_identifier" | "type_identifier" => {
                result += ast::handle_identifier(&CTX, node, src);
            },
            "template_function" => result += handle_template_function(node, src).as_str(),
            "template_method" => result += handle_template_method(node, src).as_str(),
            "template_type" => result += handle_template_type(node, src).as_str(),
            "operator_name" => result += handle_operator_name(node, src).as_str(),
            "template_argument_list" => result += handle_template_argument_list(node, src).as_str(),
            _ => {
                eprintln!("You shouldn't be here (cpp dependent_name): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                std::process::exit(1);
            },
        }
    }
    result
}

fn handle_user_defined_literal<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

fn handle_ref_qualifier<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("").trim()
}

fn handle_fold_expression(root: Node, src: &str) -> String {
    let mut inner = Vec::<String>::new();
    for node in root.children(&mut root.walk()) {
        let g = node.grammar_name();
        match g {
            "(" | ")" => {},
            "..." => inner.push("...".to_string()),
            "," => {
                if let Some(last) = inner.last_mut() {
                    last.push(',');
                } else {
                    inner.push(",".to_string());
                }
            },
            ".*" | "->*" => inner.push(g.to_string()),
            "+" | "-" | "*" | "/" | "%" | "^" | "&" | "|" | "=" | "<" | ">" | "<<" | ">>"
            | "+=" | "-=" | "*=" | "/=" | "%=" | "^=" | "&=" | "|=" | "<<=" | ">>="
            | "==" | "!=" | "<=" | ">=" | "&&" | "||"
            | "and" | "or" | "xor" | "bitand" | "bitor" | "not_eq" | "and_eq" | "or_eq" | "xor_eq" => {
                inner.push(g.to_string());
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                inner.push(comment);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    inner.push(expr.into_owned());
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp fold_expression): {}: {}\n",
                        g,
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    let mut joined = inner.join(" ");
    joined = joined.replace(" .* ", ".*").replace(" ->* ", "->*");
    format!("({})", joined)
}

fn handle_concept_definition(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "concept" => parts.push(Cow::Borrowed("concept")),
            "identifier" => parts.push(Cow::Borrowed(ast::handle_identifier(&CTX, node, src))),
            "=" => parts.push(Cow::Borrowed("=")),
            ";" => {},
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    parts.push(Cow::Borrowed(node.utf8_text(src.as_bytes()).unwrap_or("").trim()));
                }
            },
        }
    }
    format!("{};", parts.join(" "))
}

fn handle_requires_clause(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "requires" => parts.push(Cow::Borrowed("requires")),
            "constraint_conjunction" => parts.push(Cow::Owned(handle_constraint_conjunction(node, src))),
            "constraint_disjunction" => parts.push(Cow::Owned(handle_constraint_disjunction(node, src))),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    parts.push(Cow::Borrowed(node.utf8_text(src.as_bytes()).unwrap_or("").trim()));
                }
            },
        }
    }
    comment_utils::join_expr_parts(&parts)
}

fn handle_requires_expression(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "requires" => result += "requires",
            "parameter_list" => {
                let pl = ast::handle_parameter_list(&CTX, node, src);
                if pl != "()" {
                    result += " ";
                    result += &pl;
                } else {
                    result += "()";
                }
            },
            "requirement_seq" => {
                let seq = handle_requirement_seq(node, src);
                result += " ";
                result += &seq;
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                result += " ";
                result += node.utf8_text(src.as_bytes()).unwrap_or("").trim();
            },
        }
    }
    result
}

fn handle_lambda_capture_initializer(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "&" => result += "&",
            "..." => result += "...",
            "identifier" => result += ast::handle_identifier(&CTX, node, src),
            "=" => result += " = ",
            "initializer_list" => {
                result += ast::handle_initializer_list(&CTX, node, src).as_str();
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp lambda_capture_initializer): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    result
}

fn handle_co_await_expression(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "co_await" => parts.push(Cow::Borrowed("co_await")),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp co_await_expression): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    comment_utils::join_expr_parts(&parts)
}

fn handle_co_return_statement(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "co_return" => parts.push(Cow::Borrowed("co_return")),
            ";" => parts.push(Cow::Borrowed(";")),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp co_return_statement): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    let result = comment_utils::join_expr_parts(&parts);
    spacing_utils::remove_unnecessary_spaces(&result)
}

fn handle_co_yield_statement(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "co_yield" => parts.push(Cow::Borrowed("co_yield")),
            ";" => parts.push(Cow::Borrowed(";")),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    parts.push(expr);
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp co_yield_statement): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    let result = comment_utils::join_expr_parts(&parts);
    spacing_utils::remove_unnecessary_spaces(&result)
}

fn handle_constraint_conjunction(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    let mut in_parens = false;
    let mut paren_buf = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "&&" | "and" => parts.push(Cow::Borrowed(node.grammar_name())),
            "(" => {
                in_parens = true;
                paren_buf.push('(');
            },
            ")" => {
                paren_buf.push(')');
                in_parens = false;
                parts.push(Cow::Owned(std::mem::take(&mut paren_buf)));
            },
            "constraint_conjunction" => {
                let s = handle_constraint_conjunction(node, src);
                if in_parens { paren_buf += &s; } else { parts.push(Cow::Owned(s)); }
            },
            "constraint_disjunction" => {
                let s = handle_constraint_disjunction(node, src);
                if in_parens { paren_buf += &s; } else { parts.push(Cow::Owned(s)); }
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    if in_parens {
                        paren_buf += &expr;
                    } else {
                        parts.push(expr);
                    }
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp constraint_conjunction): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    comment_utils::join_expr_parts(&parts)
}

fn handle_constraint_disjunction(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    let mut in_parens = false;
    let mut paren_buf = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "||" | "or" => parts.push(Cow::Borrowed(node.grammar_name())),
            "(" => {
                in_parens = true;
                paren_buf.push('(');
            },
            ")" => {
                paren_buf.push(')');
                in_parens = false;
                parts.push(Cow::Owned(std::mem::take(&mut paren_buf)));
            },
            "constraint_conjunction" => {
                let s = handle_constraint_conjunction(node, src);
                if in_parens { paren_buf += &s; } else { parts.push(Cow::Owned(s)); }
            },
            "constraint_disjunction" => {
                let s = handle_constraint_disjunction(node, src);
                if in_parens { paren_buf += &s; } else { parts.push(Cow::Owned(s)); }
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    if in_parens {
                        paren_buf += &expr;
                    } else {
                        parts.push(expr);
                    }
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp constraint_disjunction): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    comment_utils::join_expr_parts(&parts)
}

fn handle_simple_requirement(root: Node, src: &str) -> String {
    ast::handle_expression_statement(&CTX, root, src)
}

fn handle_type_requirement(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "typename" => result += "typename ",
            "identifier" | "type_identifier" => result += ast::handle_identifier(&CTX, node, src),
            "qualified_identifier" => result += &handle_qualified_identifier(node, src),
            "template_type" => result += &handle_template_type(node, src),
            ";" => result += ";",
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                eprintln!(
                    "You shouldn't be here (cpp type_requirement): {}: {}\n",
                    node.grammar_name(),
                    node.utf8_text(src.as_bytes()).unwrap_or("")
                );
                std::process::exit(1);
            },
        }
    }
    result
}

fn handle_compound_requirement(root: Node, src: &str) -> String {
    let mut expr_part = String::new();
    let mut has_noexcept = false;
    let mut trailing = String::new();
    let mut has_semi = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "{" | "}" => {},
            "noexcept" => has_noexcept = true,
            "trailing_return_type" => trailing = handle_trailing_return_type(node, src),
            ";" => has_semi = true,
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut expr_part, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    expr_part += &expr;
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp compound_requirement): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    let mut out = if expr_part.is_empty() {
        "{}".to_string()
    } else {
        format!("{{ {} }}", expr_part)
    };
    if has_noexcept {
        out += " noexcept";
    }
    if !trailing.is_empty() {
        let _ = write!(out, " {}", trailing);
    }
    if has_semi {
        out.push(';');
    }
    out
}

fn handle_requirement_seq(root: Node, src: &str) -> String {
    let single_line = root.start_position().row == root.end_position().row;
    let mut items = Vec::<String>::new();
    let mut pending_type_req = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "{" | "}" => {},
            "type_requirement" => {
                let tr = handle_type_requirement(node, src);
                pending_type_req = !tr.ends_with(';');
                items.push(tr);
            },
            "compound_requirement" => {
                pending_type_req = false;
                items.push(handle_compound_requirement(node, src));
            },
            "expression_statement" | "simple_requirement" => {
                let sr = handle_simple_requirement(node, src);
                if pending_type_req && sr.trim() == ";" {
                    if let Some(last) = items.last_mut() {
                        last.push(';');
                    }
                    pending_type_req = false;
                } else {
                    pending_type_req = false;
                    items.push(sr);
                }
            },
            ";" => {
                if pending_type_req {
                    if let Some(last) = items.last_mut() {
                        last.push(';');
                    }
                    pending_type_req = false;
                }
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                items.push(comment);
            },
            "ERROR" => {
                pending_type_req = false;
                items.push(ast::handle_error(&CTX, node, src));
            },
            _ => {
                eprintln!(
                    "You shouldn't be here (cpp requirement_seq): {}: {}\n",
                    node.grammar_name(),
                    node.utf8_text(src.as_bytes()).unwrap_or("")
                );
                std::process::exit(1);
            },
        }
    }
    if items.is_empty() {
        return "{}".to_string();
    }
    let has_line_comment_or_nl = items.iter().any(|it| it.contains('\n') || it.contains("//"));
    if single_line && !has_line_comment_or_nl {
        format!("{{ {} }}", items.join(" "))
    } else {
        let mut out = String::from("{\n");
        for it in &items {
            let indented = spacing_utils::add_all_leading_tabs(it);
            let _ = write!(out, "{}\n", indented);
        }
        out.push('}');
        out
    }
}

fn handle_template_template_parameter_declaration(root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "template" => parts.push(Cow::Borrowed("template")),
            "template_parameter_list" => {
                parts.push(Cow::Owned(handle_template_parameter_list(node, src)));
            },
            "type_parameter_declaration" => {
                parts.push(Cow::Owned(handle_type_parameter_declaration(node, src)));
            },
            "variadic_type_parameter_declaration" => {
                parts.push(Cow::Owned(handle_variadic_type_parameter_declaration(node, src)));
            },
            "optional_type_parameter_declaration" => {
                parts.push(Cow::Owned(handle_optional_type_parameter_declaration(node, src)));
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                eprintln!(
                    "You shouldn't be here (cpp template_template_parameter_declaration): {}: {}\n",
                    node.grammar_name(),
                    node.utf8_text(src.as_bytes()).unwrap_or("")
                );
                std::process::exit(1);
            },
        }
    }
    comment_utils::join_expr_parts(&parts)
}

fn handle_throw_specifier(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "throw" => result += "throw",
            "(" => result += "(",
            ")" => result += ")",
            "," => result += ", ",
            "..." => result += "...",
            "type_descriptor" => {
                result += &ast::handle_type_descriptor(&CTX, node, src);
            },
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                eprintln!(
                    "You shouldn't be here (cpp throw_specifier): {}: {}\n",
                    node.grammar_name(),
                    node.utf8_text(src.as_bytes()).unwrap_or("")
                );
                std::process::exit(1);
            },
        }
    }
    result
}

fn handle_new_declarator(root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "[" => result += "[",
            "]" => result += "]",
            "new_declarator" => result += &handle_new_declarator(node, src),
            "comment" => {
                let comment = ast::handle_comment(&CTX, node, src);
                comment_utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = ast::try_handle_common_expr(&CTX, node, src) {
                    result += &expr;
                } else {
                    eprintln!(
                        "You shouldn't be here (cpp new_declarator): {}: {}\n",
                        node.grammar_name(),
                        node.utf8_text(src.as_bytes()).unwrap_or("")
                    );
                    std::process::exit(1);
                }
            },
        }
    }
    result
}

fn handle_lambda_default_capture<'a>(root: Node, src: &'a str) -> &'a str {
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "=" => return "=",
            "&" => return "&",
            _ => {},
        }
    }
    root.utf8_text(src.as_bytes()).unwrap_or("=")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_typename_space_in_dependent_constructor_call() {
        let src = "class C {\n  template <typename ELFT> typename ELFT::ShdrRange getELFShdrs() const {\n    return typename ELFT::ShdrRange(reinterpret_cast<const typename ELFT::Shdr *>(elfShdrs), numELFShdrs);\n  }\n};\n";
        let tree = cpp_format::parse_existing_cpp_file(src);
        let formatted = traverse_cpp_ast(&tree, src, utils::Style::Stroustrup);
        assert!(
            formatted.contains("return typename ELFT::ShdrRange("),
            "formatted:\n{}",
            formatted
        );
    }

    #[test]
    fn preserves_cpp_templates_lambdas_and_bitwise_and() {
        let src = "template <class ELFT> void f(Ctx &ctx, Obj *osec) {\n  bool bit = val & 1;\n  rs.handleTlsIe<false>(a, b);\n  osec->template writeHeaderTo<ELFT>(++sHdrs);\n  auto fn = [&](const auto &x) { return !(x && (x->v & 1)); };\n}\n";
        let tree = cpp_format::parse_existing_cpp_file(src);
        let formatted = traverse_cpp_ast(&tree, src, utils::Style::Stroustrup);
        assert!(formatted.contains("bool bit = val & 1;"), "formatted:\n{}", formatted);
        assert!(formatted.contains("rs.handleTlsIe<false>(a, b);"), "formatted:\n{}", formatted);
        assert!(formatted.contains("osec->template writeHeaderTo<ELFT>(++sHdrs);"), "formatted:\n{}", formatted);
        assert!(formatted.contains("auto fn = [&](const auto& x)"), "formatted:\n{}", formatted);
        assert!(formatted.contains("!(x && (x->v & 1))"), "formatted:\n{}", formatted);
    }
}
