use std::borrow::Cow;
use std::fmt::Write;
use tree_sitter::{Node, Tree};
use crate::utils;

pub trait AstLang {
    const IS_CPP: bool;
    const LANG: &'static str;

    fn parse_wrapped_block(&self, wrapped: &str) -> Tree;
    fn handle_null<'a>(&self, node: Node, src: &'a str) -> &'a str;
    fn dispatch_node<'a>(&self, node: Node, src: &'a str) -> Option<Cow<'a, str>>;
    fn handle_function_declarator_subnode(
        &self,
        _subnode: Node,
        _src: &str,
        _temp: &mut String,
    ) -> bool {
        false
    }
}

#[inline]
fn lang_node<'a, L: AstLang>(ctx: &L, node: Node, src: &'a str) -> Cow<'a, str> {
    match ctx.dispatch_node(node, src) {
        Some(res) => res,
        None => {
            println!(
                "You shouldn't be here ({} lang_node): {}: {}\n",
                L::LANG,
                node.grammar_name(),
                node.utf8_text(src.as_bytes()).unwrap_or("")
            );
            Cow::Borrowed(node.utf8_text(src.as_bytes()).unwrap_or(""))
        },
    }
}

pub fn node_has_missing_semicolon(root: Node) -> bool {
    for child in root.children(&mut root.walk()) {
        if child.grammar_name() == ";" && child.is_missing() {
            return true;
        }
    }
    false
}

pub fn is_comment_container(grammar_name: &str) -> bool {
    matches!(
        grammar_name,
        "translation_unit"
            | "compound_statement"
            | "field_declaration_list"
            | "enumerator_list"
            | "initializer_list"
            | "declaration_list"
            | "case_statement"
            | "preproc_ifdef"
            | "preproc_if"
            | "preproc_elif"
            | "preproc_else"
    )
}

pub fn extract_comment<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_attribute<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_char_literal<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_number_literal<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_primitive_type<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_raw_string_literal<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_type_identifier<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_field_identifier<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_gnu_asm_expression<'a>(root: Node, src: &'a str) -> &'a str {
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_update_expression<'a>(root: Node, src: &'a str) -> Cow<'a, str> {
    let raw = root.utf8_text(src.as_bytes()).unwrap_or("");
    if !raw.contains(' ') {
        Cow::Borrowed(raw)
    } else {
        Cow::Owned(utils::remove_all_spaces(raw))
    }
}

pub fn handle_preproc_include(root: Node, src: &str) -> String {
    let mut vec: Vec<&str> = Vec::new();
    for node in root.children(&mut root.walk()) {
        vec.push(node.utf8_text(src.as_bytes()).unwrap_or(""));
    }
    vec.join(" ")
}

pub fn handle_preproc_def(root: Node, src: &str) -> String {
    utils::consume_define_node(root, src).0
}

pub fn handle_preproc_function_def(root: Node, src: &str) -> String {
    utils::consume_define_node(root, src).0
}

pub fn is_valid_ref_sibling<L: AstLang>(_ctx: &L, node: Node, src: &str) -> bool {
    let g = node.grammar_name();
    if matches!(
        g,
        "comment"
            | "{"
            | "}"
            | ";"
            | ","
            | "("
            | ")"
            | "["
            | "]"
            | ":"
            | "else"
            | "case"
            | "default"
            | "case_statement"
            | "labeled_statement"
    ) || (L::IS_CPP && g == "access_specifier")
        || g.starts_with("preproc_")
        || g.starts_with('#')
    {
        return false;
    }
    utils::trailing_comment_gap(node.start_byte(), src).is_none()
}

pub fn find_comment_ref_byte<L: AstLang>(ctx: &L, root: Node, src: &str) -> (Option<usize>, bool) {
    let Some(direct_parent) = root.parent() else {
        return (None, true);
    };
    if direct_parent.grammar_name() == "translation_unit" {
        return (None, true);
    }

    if !is_comment_container(direct_parent.grammar_name()) {
        let mut cur = direct_parent;
        while let Some(p) = cur.parent() {
            if is_comment_container(p.grammar_name()) {
                if p.grammar_name() == "translation_unit" {
                    return (Some(cur.start_byte()), false);
                }
                if is_valid_ref_sibling(ctx, cur, src) {
                    return (Some(cur.start_byte()), false);
                }
                break;
            }
            cur = p;
        }
        return (None, false);
    }

    let mut sib_opt = root.next_sibling();
    while let Some(sib) = sib_opt {
        if is_valid_ref_sibling(ctx, sib, src) {
            return (Some(sib.start_byte()), false);
        }
        sib_opt = sib.next_sibling();
    }
    sib_opt = root.prev_sibling();
    while let Some(sib) = sib_opt {
        if is_valid_ref_sibling(ctx, sib, src) {
            return (Some(sib.start_byte()), false);
        }
        sib_opt = sib.prev_sibling();
    }
    (None, false)
}

pub fn try_recover_preproc_interrupted_init_decl<L: AstLang>(
    ctx: &L,
    root: Node,
    children: &[Node],
    idx: usize,
    src: &str,
) -> Option<(String, usize)> {
    let node = children[idx];
    if node.grammar_name() != "ERROR" {
        return None;
    }
    let err_raw = &src[node.start_byte()..node.end_byte()];
    let trimmed_err = err_raw.trim_end();
    if !trimmed_err.ends_with('{') {
        return None;
    }
    let open_brace_b = node.start_byte() + trimmed_err.len() - 1;
    let before_brace = trimmed_err[..trimmed_err.len() - 1].trim_end();
    if !before_brace.ends_with('=')
        || before_brace.ends_with("==")
        || before_brace.ends_with("!=")
        || before_brace.ends_with("<=")
        || before_brace.ends_with(">=")
    {
        return None;
    }

    let (close_brace_b, semi_b) = utils::find_matching_brace_and_semi(src, open_brace_b, root.end_byte())?;
    let init_raw = &src[open_brace_b..=close_brace_b];
    if !utils::has_embedded_preproc_directive(init_raw) {
        return None;
    }

    let head_trimmed = before_brace.trim();
    let head_formatted = {
        let wrapped_decl = format!("{{\n{} 0;\n}}", head_trimmed);
        let decl_tree = ctx.parse_wrapped_block(&wrapped_decl);
        let decl_root = decl_tree.root_node();
        let mut parsed_head = None;
        for ch in decl_root.children(&mut decl_root.walk()) {
            if ch.grammar_name() == "compound_statement" {
                for inner in ch.named_children(&mut ch.walk()) {
                    if inner.grammar_name() == "declaration" {
                        let fmt_decl = handle_declaration(ctx, inner, &wrapped_decl);
                        if let Some(stripped) = fmt_decl.strip_suffix(" 0;") {
                            parsed_head = Some(stripped.to_string());
                        }
                        break;
                    }
                }
                break;
            }
        }
        parsed_head.unwrap_or_else(|| utils::normalize_inline_error_chunk(head_trimmed))
    };

    let init_formatted = utils::format_preproc_initializer_list(init_raw);
    let mut full_decl = utils::add_all_leading_tabs(&format!("{} {};", head_formatted, init_formatted));

    let mut end_idx = idx;
    while end_idx + 1 < children.len() && children[end_idx + 1].start_byte() <= semi_b {
        end_idx += 1;
    }

    let last_child = children[end_idx];
    if last_child.end_byte() <= semi_b + 1 {
        return Some((format!("{}\n", full_decl), end_idx));
    }

    let mut tail_start_b = semi_b + 1;
    let rest_in_child = &src[tail_start_b..last_child.end_byte()];
    if let Some(nl_rel) = rest_in_child.find('\n') {
        let same_line = &rest_in_child[..nl_rel];
        let trimmed_same = same_line.trim();
        if trimmed_same.is_empty() {
            tail_start_b += nl_rel + 1;
        } else if trimmed_same.starts_with("//")
            || (trimmed_same.starts_with("/*") && trimmed_same.ends_with("*/") && !trimmed_same[2..trimmed_same.len() - 2].contains("*/"))
        {
            full_decl.push(' ');
            full_decl.push_str(trimmed_same);
            tail_start_b += nl_rel + 1;
        }
    }

    let mut tail_slice = &src[tail_start_b..last_child.end_byte()];
    let root_has_missing_close = children[end_idx + 1..]
        .iter()
        .any(|c| c.grammar_name() == "}" && c.is_missing());
    if root_has_missing_close && tail_slice.trim_end().ends_with('}') {
        let t = tail_slice.trim_end();
        tail_slice = &t[..t.len() - 1];
    }

    if tail_slice.trim().is_empty() {
        return Some((format!("{}\n", full_decl), end_idx));
    }

    let wrapped = format!("{{\n{}\n}}", tail_slice);
    let tree = ctx.parse_wrapped_block(&wrapped);
    let t_root = tree.root_node();
    let mut compound_opt = None;
    for ch in t_root.children(&mut t_root.walk()) {
        if ch.grammar_name() == "compound_statement" {
            compound_opt = Some(ch);
            break;
        }
    }
    let compound = compound_opt?;
    let formatted_compound = handle_compound_statement(ctx, compound, &wrapped);
    let inner = formatted_compound
        .strip_prefix("{\n")
        .unwrap_or(&formatted_compound)
        .strip_suffix('}')
        .unwrap_or(&formatted_compound);
    Some((format!("{}\n{}", full_decl, inner), end_idx))
}

pub fn try_split_leading_statement_macro<L: AstLang>(ctx: &L, children: &[Node], idx: usize, src: &str) -> Option<(String, usize)> {
    let node = children[idx];
    if node.start_position().row >= node.end_position().row {
        return None;
    }
    if utils::trailing_comment_gap(node.start_byte(), src).is_some() {
        return None;
    }
    let span = &src[node.start_byte()..node.end_byte()];
    let rel_nl = span.find('\n')?;
    let first_line = &span[..rel_nl];
    let macro_tok = utils::strip_trailing_comment(first_line).trim();
    if !utils::is_standalone_statement_macro_token(macro_tok) {
        return None;
    }
    let rem_start_byte = node.start_byte() + rel_nl + 1;

    // If Tree-sitter stopped `node` at `if (cond)` / `for (...)` / `while (...)` before its `{ ... }` body
    // (or before a trailing `else`), absorb those continuation siblings into the re-parsed slice.
    let mut end_idx = idx;
    loop {
        let cur_end_byte = children[end_idx].end_byte();
        let cur_slice = &src[rem_start_byte..cur_end_byte].trim_end();
        let ends_complete = cur_slice.ends_with(';') || cur_slice.ends_with('}');
        if !ends_complete && end_idx + 1 < children.len() {
            let nxt = children[end_idx + 1];
            if nxt.grammar_name() != "}" && nxt.grammar_name() != "comment" {
                end_idx += 1;
                continue;
            }
        }
        if ends_complete && end_idx + 1 < children.len() {
            let nxt = children[end_idx + 1];
            let nxt_txt = nxt.utf8_text(src.as_bytes()).unwrap_or("").trim_start();
            if nxt_txt == "else" || nxt_txt.starts_with("else ") || nxt_txt.starts_with("else\t") || nxt_txt.starts_with("else{") {
                end_idx += 1;
                continue;
            }
        }
        break;
    }

    let rem_slice = &src[rem_start_byte..children[end_idx].end_byte()];
    if rem_slice.trim().is_empty() {
        return None;
    }

    let wrapped = format!("{{\n{}\n}}", rem_slice);
    let tree = ctx.parse_wrapped_block(&wrapped);
    let root = tree.root_node();
    let mut compound_opt = None;
    for child in root.children(&mut root.walk()) {
        if child.grammar_name() == "compound_statement" {
            compound_opt = Some(child);
            break;
        }
    }
    let compound = compound_opt?;

    if end_idx == idx && !node.has_error() && node.grammar_name() == "declaration" {
        // Distinguish `MACRO_GUARD\nType var = ...;` or `MACRO_GUARD\nCALL(...);` from `MY_TYPE\nvar = 0;`
        let mut first_stmt = None;
        for c in compound.named_children(&mut compound.walk()) {
            if c.grammar_name() != "comment" {
                first_stmt = Some(c);
                break;
            }
        }
        let Some(stmt) = first_stmt else {
            return None;
        };
        let is_macro_prefix = match stmt.grammar_name() {
            "declaration" => true,
            "expression_statement" => stmt
                .named_child(0)
                .map(|e| e.grammar_name() == "call_expression")
                .unwrap_or(false),
            _ => true,
        };
        if !is_macro_prefix {
            return None;
        }
    }

    let formatted_compound = handle_compound_statement(ctx, compound, &wrapped);
    let inner = formatted_compound
        .strip_prefix("{\n")
        .unwrap_or(&formatted_compound)
        .strip_suffix('}')
        .unwrap_or(&formatted_compound);
    let first_formatted = first_line.trim();
    Some((format!("\t{}\n{}", first_formatted, inner), end_idx))
}

fn try_consume_error_else_macro_loop<L: AstLang>(
    ctx: &L,
    error_txt: &str,
    children: &[Node],
    idx: usize,
    src: &str,
) -> Option<(String, usize)> {
    let trimmed = error_txt.trim();
    if let Some(after_else) = trimmed.strip_prefix("else") {
        if after_else.starts_with(char::is_whitespace) && idx < children.len() && children[idx].grammar_name() == "compound_statement" {
            let macro_hdr = utils::normalize_inline_error_chunk(after_else.trim());
            if macro_hdr.ends_with(')') {
                let body_str = handle_inner_compound_statement(ctx, children[idx], src);
                let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &body_str, false, src);
                let else_block = format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
                return Some((utils::add_all_leading_tabs(&else_block), idx + 1));
            }
        }
    }
    if trimmed == "else" && idx < children.len() && children[idx].grammar_name() == "function_definition" {
        let inner_loop = handle_block_function_definition(ctx, children[idx], src);
        if inner_loop.contains('{') {
            let else_block = format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
            return Some((utils::add_all_leading_tabs(&else_block), idx + 1));
        }
    }
    if trimmed != "else" || idx + 1 >= children.len() || children[idx + 1].grammar_name() != "compound_statement" {
        return None;
    }
    let hdr_node = children[idx];
    let macro_hdr = match hdr_node.grammar_name() {
        "declaration" if node_has_missing_semicolon(hdr_node) => handle_declaration(ctx, hdr_node, src),
        "expression_statement" if node_has_missing_semicolon(hdr_node) => handle_expression_statement(ctx, hdr_node, src),
        "macro_type_specifier" if !L::IS_CPP => lang_node(ctx, hdr_node, src).into_owned(),
        _ => return None,
    };
    if !macro_hdr.trim_end().ends_with(')') {
        return None;
    }
    let body_str = handle_inner_compound_statement(ctx, children[idx + 1], src);
    let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &body_str, false, src);
    let else_block = format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
    Some((utils::add_all_leading_tabs(&else_block), idx + 2))
}

fn try_attach_trailing_macro_loop_to_else<L: AstLang>(
    ctx: &L,
    else_node: Node,
    body_node: Node,
    src: &str,
) -> Option<String> {
    let mut inner_macro = None;
    let mut nested_if = None;
    for ch in else_node.children(&mut else_node.walk()) {
        match ch.grammar_name() {
            "if_statement" => nested_if = Some(ch),
            "expression_statement" if node_has_missing_semicolon(ch) => {
                inner_macro = Some(handle_expression_statement(ctx, ch, src));
            },
            "declaration" if node_has_missing_semicolon(ch) => {
                inner_macro = Some(handle_declaration(ctx, ch, src));
            },
            _ => {},
        }
    }
    if let Some(if_ch) = nested_if {
        let fmt_if = handle_if_statement(ctx, if_ch, src);
        let attached = try_attach_trailing_macro_loop_body(ctx, if_ch, &fmt_if, body_node, src)?;
        return Some(format!("else {}", attached));
    }
    let macro_hdr = inner_macro?;
    if !macro_hdr.trim_end().ends_with(')') {
        return None;
    }
    let inner_body = handle_inner_compound_statement(ctx, body_node, src);
    let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &inner_body, false, src);
    Some(format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src))
}

fn try_attach_trailing_macro_loop_body<L: AstLang>(
    ctx: &L,
    ctrl_node: Node,
    formatted_ctrl: &str,
    body_node: Node,
    src: &str,
) -> Option<String> {
    let trimmed = formatted_ctrl.trim_end();
    if trimmed.ends_with(';') || trimmed.ends_with('}') || !trimmed.ends_with(')') {
        return None;
    }
    let mut header_parts = Vec::<Cow<'_, str>>::new();
    let mut seen_cond = false;
    let mut inner_macro = None;
    let mut else_node_opt = None;
    for ch in ctrl_node.children(&mut ctrl_node.walk()) {
        match ch.grammar_name() {
            "if" => header_parts.push(Cow::Borrowed("if")),
            "while" => header_parts.push(Cow::Borrowed("while")),
            "constexpr" => header_parts.push(Cow::Borrowed("constexpr")),
            "parenthesized_expression" if !seen_cond => {
                seen_cond = true;
                header_parts.push(Cow::Owned(handle_parenthesized_expression(ctx, ch, src)));
            },
            "condition_clause" if !seen_cond => {
                seen_cond = true;
                header_parts.push(lang_node(ctx, ch, src));
            },
            "else_clause" => {
                else_node_opt = Some(ch);
            },
            "expression_statement" if seen_cond && node_has_missing_semicolon(ch) => {
                inner_macro = Some(handle_expression_statement(ctx, ch, src));
            },
            "declaration" if seen_cond && node_has_missing_semicolon(ch) => {
                inner_macro = Some(handle_declaration(ctx, ch, src));
            },
            _ => {},
        }
    }
    if let Some(else_node) = else_node_opt {
        let attached_else = try_attach_trailing_macro_loop_to_else(ctx, else_node, body_node, src)?;
        let raw_else = handle_else_clause(ctx, else_node, src);
        let prefix = formatted_ctrl.strip_suffix(&raw_else)?.trim_end();
        return Some(format!("{}\n{}", prefix, attached_else));
    }
    let macro_hdr = inner_macro?;
    if !macro_hdr.trim_end().ends_with(')') {
        return None;
    }
    let outer_hdr = header_parts.join(" ");
    let inner_body = handle_inner_compound_statement(ctx, body_node, src);
    let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &inner_body, false, src);
    Some(format_control_flow_body(&outer_hdr, &[], "for_statement", &inner_loop, false, src))
}

pub fn handle_compound_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let span_len = root.end_byte().saturating_sub(root.start_byte());
    let mut result = String::with_capacity(span_len + 16);
    let mut children = Vec::with_capacity(root.child_count());
    children.extend(root.children(&mut root.walk()));
    let mut idx = 0usize;
    while idx < children.len() {
        let node = children[idx];
        if node.grammar_name() == "ERROR" {
            if let Some((recovered_out, new_end_idx)) = try_recover_preproc_interrupted_init_decl(ctx, root, &children, idx, src) {
                result += &recovered_out;
                idx = new_end_idx + 1;
                continue;
            }
        }
        if matches!(
            node.grammar_name(),
            "function_definition" | "declaration" | "expression_statement" | "ERROR"
        ) {
            if let Some((split_out, new_end_idx)) = try_split_leading_statement_macro(ctx, &children, idx, src) {
                result += &split_out;
                idx = new_end_idx + 1;
                continue;
            }
        }
        idx += 1;
        match node.grammar_name() {
            "preproc_include" => {
                let preproc_include = handle_preproc_include(node, src);
                let _ = write!(result, "\t{}\n", preproc_include);
            },
            "declaration" => {
                let mut declaration = handle_declaration(ctx, node, src);
                if node_has_missing_semicolon(node)
                    && declaration.trim_end().ends_with(')')
                    && idx < children.len()
                    && children[idx].grammar_name() == "compound_statement"
                {
                    let body_node = children[idx];
                    idx += 1;
                    let body_str = handle_inner_compound_statement(ctx, body_node, src);
                    let merged = format_control_flow_body(&declaration, &[], "compound_statement", &body_str, false, src);
                    declaration = utils::add_all_leading_tabs(&merged);
                } else {
                    declaration = utils::add_all_leading_tabs(&declaration);
                }
                let _ = write!(result, "{}\n", declaration);
            },
            "function_definition" => {
                let mut function_definition = handle_block_function_definition(ctx, node, src);
                function_definition = utils::add_all_leading_tabs(&function_definition);
                let _ = write!(result, "{}\n", function_definition);
            },
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                if node_has_missing_semicolon(node)
                    && expression_statement.trim_end().ends_with(')')
                    && idx < children.len()
                    && children[idx].grammar_name() == "compound_statement"
                {
                    let body_node = children[idx];
                    idx += 1;
                    let body_str = handle_inner_compound_statement(ctx, body_node, src);
                    let merged = format_control_flow_body(&expression_statement, &[], "compound_statement", &body_str, false, src);
                    let indented = utils::add_all_leading_tabs(&merged);
                    let _ = write!(result, "{}\n", indented);
                } else if !L::IS_CPP
                    && node_has_missing_semicolon(node)
                    && expression_statement.trim_end().ends_with(')')
                    && node.named_child(0).map(|c| c.grammar_name() == "call_expression").unwrap_or(false)
                    && idx < children.len()
                    && children[idx].grammar_name() == "expression_statement"
                {
                    let stmt_node = children[idx];
                    idx += 1;
                    let stmt_str = handle_expression_statement(ctx, stmt_node, src);
                    let kind = if expression_statement.len() + 1 + stmt_str.len() > 88 {
                        "for_statement"
                    } else {
                        "expression_statement"
                    };
                    let merged = format_control_flow_body(&expression_statement, &[], kind, &stmt_str, false, src);
                    let indented = utils::add_all_leading_tabs(&merged);
                    let _ = write!(result, "{}\n", indented);
                } else {
                    let _ = write!(result, "\t{}\n", expression_statement);
                }
            },
            "compound_statement" => {
                let compound_statement = handle_inner_compound_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", compound_statement);
            },
            "if_statement" => {
                let mut if_statement = handle_if_statement(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == "compound_statement" {
                    if let Some(attached) = try_attach_trailing_macro_loop_body(ctx, node, &if_statement, children[idx], src) {
                        idx += 1;
                        if_statement = attached;
                    }
                }
                if_statement = utils::add_all_leading_tabs(&if_statement);
                let _ = write!(result, "{}\n", if_statement);
            },
            "switch_statement" => {
                let mut switch_statement = handle_switch_statement(ctx, node, src);
                switch_statement = utils::remove_blank_lines(switch_statement.split("\n").collect::<Vec<&str>>());
                switch_statement = utils::add_all_leading_tabs(&switch_statement);
                let _ = write!(result, "{}\n", switch_statement);
            },
            "case_statement" => {
                let case_statement = handle_case_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", case_statement);
            },
            "break_statement" => {
                let break_statement = "break;\n".to_string();
                let _ = write!(result, "\t{}\n", break_statement);
            },
            "continue_statement" => {
                let continue_statement = "continue;\n".to_string();
                let _ = write!(result, "\t{}\n", continue_statement);
            },
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", goto_statement);
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                let _ = write!(result, "\t{}\n", primitive_type);
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                let _ = write!(result, "\t{}\n", parenthesized_expression);
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, "\t{}\n", identifier);
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", return_statement);
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_comment_to_result(&mut result, &comment, node.start_byte(), src, "\t", "\n", true);
            },
            "labeled_statement" => {
                let labeled_statement = handle_labeled_statement(ctx, node, src);
                if labeled_statement_has_case(node) {
                    let _ = write!(result, "{}\n", labeled_statement);
                } else {
                    let _ = write!(result, "\t{}\n", labeled_statement);
                }
            },
            "while_statement" => {
                let mut while_statement = handle_while_statement(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == "compound_statement" {
                    if let Some(attached) = try_attach_trailing_macro_loop_body(ctx, node, &while_statement, children[idx], src) {
                        idx += 1;
                        while_statement = attached;
                    }
                }
                while_statement = utils::add_all_leading_tabs(&while_statement);
                let _ = write!(result, "{}\n", while_statement);
            },
            "for_statement" => {
                let mut for_statement = handle_for_statement(ctx, node, src);
                for_statement = utils::add_all_leading_tabs(&for_statement);
                let _ = write!(result, "{}\n", for_statement);
            },
            "for_range_loop" => {
                let for_range_loop = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                let _ = write!(result, "{}\n", for_range_loop);
            },
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                while idx < children.len() && children[idx].start_byte() < end_b {
                    idx += 1;
                }
                let _ = write!(result, "{}\n", preproc_def);
            },
            "type_definition" => {
                let type_definition = handle_type_definition(ctx, node, src);
                let _ = write!(result, "\t{}\n", type_definition);
            },
            "struct_specifier" => {
                let mut struct_specifier = handle_struct_specifier(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    struct_specifier.push(';');
                }
                struct_specifier = utils::add_all_leading_tabs(&struct_specifier);
                let _ = write!(result, "{}\n", struct_specifier);
            },
            "init_declarator" => {
                let init_declarator = handle_init_declarator(ctx, node, src);
                let _ = write!(result, "\t{}\n", init_declarator);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                if let Some((else_out, new_idx)) = try_consume_error_else_macro_loop(ctx, &error, &children, idx, src) {
                    idx = new_idx;
                    let _ = write!(result, "{}\n", else_out);
                } else {
                    let _ = write!(result, "\t{}\n", error);
                }
            },
            "parameter_list" => {
                let parameter_list = handle_parameter_list(ctx, node, src);
                let _ = write!(result, "\t{}\n", parameter_list);
            },
            "preproc_ifdef" => {
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                let _ = write!(result, "\t{}\n", preproc_ifdef);
            },
            "preproc_if" => {
                let mut preproc_if = handle_preproc_if(ctx, node, src);
                preproc_if = utils::add_all_leading_tabs(&preproc_if);
                let _ = write!(result, "{}\n", preproc_if);
            },
            "preproc_function_def" => {
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                while idx < children.len() && children[idx].start_byte() < end_b {
                    idx += 1;
                }
                let _ = write!(result, "{}\n", preproc_function_def);
            },
            "preproc_call" => {
                let preproc_call = handle_preproc_call(ctx, node, src);
                let _ = write!(result, "\t{}\n", preproc_call);
            },
            "do_statement" => {
                let mut do_statement = handle_do_statement(ctx, node, src);
                do_statement = utils::add_all_leading_tabs(&do_statement);
                let _ = write!(result, "{}\n", do_statement);
            },
            "try_statement" => {
                let try_statement = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                let _ = write!(result, "{}\n", try_statement);
            },
            "alias_declaration" => {
                let alias_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                let _ = write!(result, "{}\n", alias_declaration);
            },
            "using_declaration" => {
                let using_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                let _ = write!(result, "{}\n", using_declaration);
            },
            "static_assert_declaration" => {
                let static_assert_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                let _ = write!(result, "{}\n", static_assert_declaration);
            },
            "union_specifier" => {
                let mut union_specifier = handle_union_specifier(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    union_specifier.push(';');
                }
                union_specifier = utils::add_all_leading_tabs(&union_specifier);
                let _ = write!(result, "{}\n", union_specifier);
            },
            "enum_specifier" => {
                let mut enum_specifier = handle_enum_specifier(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    enum_specifier.push(';');
                }
                enum_specifier = utils::add_all_leading_tabs(&enum_specifier);
                let _ = write!(result, "{}\n", enum_specifier);
            },
            "class_specifier" => {
                let mut class_specifier = lang_node(ctx, node, src).into_owned();
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    class_specifier.push(';');
                }
                class_specifier = utils::add_all_leading_tabs(&class_specifier);
                let _ = write!(result, "{}\n", class_specifier);
            },
            "throw_statement" => {
                let throw_statement = lang_node(ctx, node, src);
                let _ = write!(result, "\t{}\n", throw_statement);
            },
            "attributed_statement" => {
                let mut attributed_statement = handle_attributed_statement(ctx, node, src);
                attributed_statement = utils::add_all_leading_tabs(&attributed_statement);
                let _ = write!(result, "{}\n", attributed_statement);
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    let _ = write!(result, "\t{};\n", macro_type_specifier);
                } else if idx < children.len() && children[idx].grammar_name() == "compound_statement" {
                    let body_node = children[idx];
                    idx += 1;
                    let body_str = handle_inner_compound_statement(ctx, body_node, src);
                    let merged = format_control_flow_body(&macro_type_specifier, &[], "compound_statement", &body_str, false, src);
                    let indented = utils::add_all_leading_tabs(&merged);
                    let _ = write!(result, "{}\n", indented);
                } else {
                    let _ = write!(result, "\t{}\n", macro_type_specifier);
                }
            },
            "return" => {
                dbg!(node.utf8_text(src.as_bytes()).unwrap());
            },
            "true" => {
                dbg!(node.utf8_text(src.as_bytes()).unwrap());
            },
            "false" => {
                dbg!(node.utf8_text(src.as_bytes()).unwrap());
            },
            ";" => {
                if !node.is_missing() {
                    result += "\t;\n";
                }
            },
            "{" => result += "{\n",
            "}" => result += "}",
            _ => println!("Unknown grammar name 2: {}\n", node.grammar_name()),
        }
    }
    return result;
}

pub fn handle_declaration<'a, L: AstLang>(ctx: &L, root: Node, src: &'a str) -> String {
    let mut result: String;
    let mut parts = Vec::<Cow<'a, str>>::with_capacity(root.child_count());
    let in_for_loop = root.parent().map(|p| p.grammar_name() == "for_statement" || (L::IS_CPP && p.grammar_name() == "for_range_loop")).unwrap_or(false);
    let mut has_comma = false;
    for node in root.children(&mut root.walk()) {
        if node.grammar_name() == "," {
            has_comma = true;
            break;
        }
    }
    let track_multi = has_comma && !in_for_loop;
    let mut specifiers = Vec::<Cow<'a, str>>::new();
    let mut declarators = Vec::<Cow<'a, str>>::new();
    let mut current_decl = Vec::<Cow<'a, str>>::new();
    let mut seen_declarator = false;

    for node in root.children(&mut root.walk()) {
        let is_specifier = if L::IS_CPP {
            !(matches!(
                node.grammar_name(),
                "init_declarator"
                    | "pointer_declarator"
                    | "reference_declarator"
                    | "array_declarator"
                    | "function_declarator"
                    | "parenthesized_declarator"
                    | "structured_binding_declarator"
                    | "operator_cast"
            ) || node.kind() == "identifier")
        } else {
            matches!(
                node.grammar_name(),
                "primitive_type"
                    | "type_qualifier"
                    | "storage_class_specifier"
                    | "struct_specifier"
                    | "union_specifier"
                    | "enum_specifier"
                    | "sized_type_specifier"
                    | "macro_type_specifier"
                    | "alignas_qualifier"
                    | "alignas_specifier"
            ) || node.kind() == "type_identifier"
        };

        let piece = match node.grammar_name() {
            "compound_statement" => Some(Cow::from(handle_compound_statement(ctx, node, src))),
            "init_declarator" => {
                let id = handle_init_declarator(ctx, node, src);
                let is_typeof = parts
                    .last()
                    .map(|s| matches!(s.as_ref(), "typeof" | "__typeof__" | "__typeof" | "typeof_unqual"))
                    .unwrap_or(false);
                if is_typeof && id.starts_with('(') {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, id));
                    }
                    if seen_declarator {
                        if let Some(last) = current_decl.last_mut() {
                            *last = Cow::Owned(format!("{}{}", last, id));
                        }
                    } else if let Some(last) = specifiers.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, id));
                    }
                    None
                } else {
                    Some(Cow::from(id))
                }
            },
            "primitive_type" => Some(Cow::Borrowed(handle_primitive_type(node, src))),
            "identifier" => Some(Cow::Borrowed(handle_identifier(ctx, node, src))),
            "function_declarator" => Some(Cow::from(handle_function_declarator(ctx, node, src))),
            "parenthesized_declarator" => {
                let pd = handle_parenthesized_declarator(ctx, node, src);
                let is_typeof = parts
                    .last()
                    .map(|s| matches!(s.as_ref(), "typeof" | "__typeof__" | "__typeof" | "typeof_unqual"))
                    .unwrap_or(false);
                let glued_macro = (is_typeof
                    || (!pd.starts_with("(*") && !pd.starts_with("(&") && !pd.starts_with("(^")))
                    && node
                        .prev_sibling()
                        .map(|prev| prev.end_byte() == node.start_byte())
                        .unwrap_or(false);
                if glued_macro && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, pd));
                    }
                    if seen_declarator {
                        if let Some(last) = current_decl.last_mut() {
                            *last = Cow::Owned(format!("{}{}", last, pd));
                        }
                    } else if let Some(last) = specifiers.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, pd));
                    }
                    None
                } else {
                    Some(Cow::from(pd))
                }
            },
            "reference_declarator" => Some(Cow::from(lang_node(ctx, node, src))),
            "structured_binding_declarator" => Some(Cow::from(lang_node(ctx, node, src))),
            "type_qualifier" => Some(Cow::Borrowed(handle_type_qualifier(ctx, node, src))),
            "ERROR" => {
                let err = handle_error(ctx, node, src);
                let is_typeof = parts
                    .last()
                    .map(|s| matches!(s.as_ref(), "typeof" | "__typeof__" | "__typeof" | "typeof_unqual"))
                    .unwrap_or(false);
                let glued_macro = err.starts_with('(')
                    && (is_typeof || (!err.starts_with("(*") && !err.starts_with("(&")))
                    && node
                        .prev_sibling()
                        .map(|prev| prev.end_byte() == node.start_byte())
                        .unwrap_or(false);
                if glued_macro && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, err));
                    }
                    if seen_declarator {
                        if let Some(last) = current_decl.last_mut() {
                            *last = Cow::Owned(format!("{}{}", last, err));
                        }
                    } else if let Some(last) = specifiers.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, err));
                    }
                    None
                } else {
                    Some(Cow::from(err))
                }
            },
            "pointer_declarator" => Some(Cow::from(handle_pointer_declarator(ctx, node, src))),
            "array_declarator" => Some(Cow::from(handle_array_declarator(ctx, node, src))),
            "storage_class_specifier" => Some(Cow::from(handle_storage_class_specifier(ctx, node, src))),
            "explicit_function_specifier" => Some(Cow::from(lang_node(ctx, node, src))),
            "struct_specifier" => Some(Cow::from(handle_struct_specifier(ctx, node, src))),
            "union_specifier" => Some(Cow::from(handle_union_specifier(ctx, node, src))),
            "enum_specifier" => Some(Cow::from(handle_enum_specifier(ctx, node, src))),
            "class_specifier" => Some(Cow::from(lang_node(ctx, node, src))),
            "sized_type_specifier" => Some(Cow::from(handle_sized_type_specifier(ctx, node, src))),
            "macro_type_specifier" if !L::IS_CPP => Some(Cow::from(lang_node(ctx, node, src))),
            "template_type" => Some(Cow::from(lang_node(ctx, node, src))),
            "qualified_identifier" => Some(Cow::from(lang_node(ctx, node, src))),
            "operator_cast" => Some(Cow::from(lang_node(ctx, node, src))),
            "dependent_type" => Some(Cow::from(lang_node(ctx, node, src))),
            "placeholder_type_specifier" => Some(Cow::from(lang_node(ctx, node, src).trim().to_string())),
            "decltype" => Some(Cow::from(lang_node(ctx, node, src))),
            "default_method_clause" => Some(Cow::from(lang_node(ctx, node, src))),
            "delete_method_clause" => Some(Cow::from(lang_node(ctx, node, src))),
            "pure_virtual_clause" => Some(Cow::from(lang_node(ctx, node, src))),
            "attribute_specifier" | "attribute_declaration" => Some(Cow::Borrowed(handle_attribute(node, src))),
            "alignas_qualifier" | "alignas_specifier" => Some(Cow::from(handle_alignas_qualifier(ctx, node, src))),
            "requires_clause" if L::IS_CPP => Some(Cow::from(lang_node(ctx, node, src))),
            "call_expression" => Some(Cow::from(handle_call_expression(ctx, node, src))),
            "binary_expression" => Some(Cow::from(handle_binary_expression(ctx, node, src))),
            "unary_expression" => Some(Cow::from(handle_unary_expression(ctx, node, src))),
            "cast_expression" => Some(Cow::from(handle_cast_expression(ctx, node, src))),
            "field_expression" => Some(Cow::from(handle_field_expression(ctx, node, src))),
            "subscript_expression" => Some(Cow::from(handle_subscript_expression(ctx, node, src))),
            "pointer_expression" => Some(Cow::from(handle_pointer_expression(ctx, node, src))),
            "parenthesized_expression" => {
                let pe = handle_parenthesized_expression(ctx, node, src);
                let is_typeof = parts
                    .last()
                    .map(|s| matches!(s.as_ref(), "typeof" | "__typeof__" | "__typeof" | "typeof_unqual"))
                    .unwrap_or(false);
                if is_typeof {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, pe));
                    }
                    if seen_declarator {
                        if let Some(last) = current_decl.last_mut() {
                            *last = Cow::Owned(format!("{}{}", last, pe));
                        }
                    } else if let Some(last) = specifiers.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, pe));
                    }
                    None
                } else {
                    Some(Cow::from(pe))
                }
            },
            "conditional_expression" => Some(Cow::from(handle_conditional_expression(ctx, node, src))),
            "assignment_expression" => Some(Cow::from(handle_assignment_expression(ctx, node, src))),
            "update_expression" => Some(Cow::from(handle_update_expression(node, src))),
            "new_expression" => Some(Cow::from(lang_node(ctx, node, src))),
            "sizeof_expression" => Some(Cow::from(handle_sizeof_expression(ctx, node, src))),
            "offsetof_expression" => Some(Cow::from(handle_offsetof_expression(ctx, node, src))),
            "alignof_expression" => Some(Cow::from(handle_alignof_expression(ctx, node, src))),
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                Some(Cow::from(lang_node(ctx, node, src)))
            },
            "initializer_list" => Some(Cow::from(handle_initializer_list(ctx, node, src))),
            "compound_literal_expression" => Some(Cow::from(handle_compound_literal_expression(ctx, node, src))),
            "lambda_expression" => Some(Cow::from(lang_node(ctx, node, src))),
            "template_function" => Some(Cow::from(lang_node(ctx, node, src))),
            "number_literal" => Some(Cow::Borrowed(handle_number_literal(node, src))),
            "char_literal" => Some(Cow::Borrowed(handle_char_literal(node, src))),
            "string_literal" => Some(Cow::from(handle_string_literal(ctx, node, src))),
            "concatenated_string" => Some(Cow::from(handle_concatenated_string(ctx, node, src))),
            "raw_string_literal" => Some(Cow::Borrowed(handle_raw_string_literal(node, src))),
            "null" => Some(Cow::Borrowed(ctx.handle_null(node, src))),
            "true" => Some(Cow::Borrowed("true")),
            "false" => Some(Cow::Borrowed("false")),
            "this" => Some(Cow::Borrowed("this")),
            "=" => Some(Cow::Borrowed("=")),
            "virtual" => Some(Cow::Borrowed("virtual")),
            "inline" => Some(Cow::Borrowed("inline")),
            "constexpr" => Some(Cow::Borrowed("constexpr")),
            "consteval" => Some(Cow::Borrowed("consteval")),
            "constinit" => Some(Cow::Borrowed("constinit")),
            "friend" => Some(Cow::Borrowed("friend")),
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
                if track_multi && seen_declarator {
                    utils::push_expr_comment(&mut current_decl, &comment, node.start_byte(), node.end_byte(), src);
                }
                None
            },
            ";" => {
                if track_multi && !current_decl.is_empty() {
                    declarators.push(Cow::from(current_decl.join(" ")));
                    current_decl.clear();
                }
                if !node.is_missing() {
                    parts.push(Cow::Borrowed(";"));
                }
                None
            },
            "," => {
                if track_multi && !current_decl.is_empty() {
                    declarators.push(Cow::from(current_decl.join(" ")));
                    current_decl.clear();
                }
                parts.push(Cow::Borrowed(","));
                None
            },
            _ => {
                println!("You shouldn't be here (cpp declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                None
            },
        };

        if let Some(p) = piece {
            if track_multi {
                if !seen_declarator && is_specifier {
                    specifiers.push(p.clone());
                } else {
                    seen_declarator = true;
                    current_decl.push(p.clone());
                }
            }
            parts.push(p);
        }
    }

    if track_multi && declarators.len() > 1 {
        let spec_str = specifiers.join(" ");
        let all_decls_balanced = !spec_str.is_empty()
            && !spec_str.contains('{')
            && declarators.iter().all(|d| {
                let mut p = 0i32;
                let mut b = 0i32;
                let mut c = 0i32;
                for ch in d.chars() {
                    match ch {
                        '(' => p += 1,
                        ')' => p -= 1,
                        '[' => b += 1,
                        ']' => b -= 1,
                        '{' => c += 1,
                        '}' => c -= 1,
                        _ => {}
                    }
                    if p < 0 || b < 0 || c < 0 {
                        return false;
                    }
                }
                p == 0 && b == 0 && c == 0
            });
        if all_decls_balanced {
            let mut lines = Vec::<String>::with_capacity(declarators.len());
            for decl in declarators {
                let mut line = format!("{} {};", spec_str, decl);
                line = utils::remove_unnecessary_spaces_owned(line);
                if line.contains(" *") {
                    line = utils::remove_pointer_spaces_owned(line);
                }
                if L::IS_CPP && line.contains(" &") {
                    line = utils::remove_reference_spaces_owned(line);
                }
                lines.push(line);
            }
            return lines.join("\n");
        }
    }

    result = parts.join(" ");
    if result.contains(" ,") { result = utils::remove_whitespace_before_commas(&result); }
    result = utils::remove_unnecessary_spaces_owned(result);
    if L::IS_CPP && result.contains("= \t[") {
        let idx = result.find("= \t[").unwrap();
        result.remove(idx + 2);
    }
    if result.contains(" *") { result = utils::remove_pointer_spaces_owned(result); }
    if L::IS_CPP {
        if result.contains(" &") { result = utils::remove_reference_spaces_owned(result); }
        if result.contains("::") && !result.contains("operator") {
            result = utils::remove_object_constructor_space(&result);
        }
    }
    return result;
}

pub fn handle_function_definition<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "compound_statement" => {
                let compound_statement = handle_compound_statement(ctx, node, src);
                result.truncate(result.trim_end().len());
                if L::IS_CPP {
                    result = utils::remove_reference_spaces(&result);
                }
                let _ = write!(result, "\n{}\n", compound_statement);
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                let _ = write!(result, "{} ", primitive_type);
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                let _ = write!(result, "{} ", type_qualifier);
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, "{} ", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", qualified_identifier);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let _ = write!(result, "{} ", error);
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                let _ = write!(result, "{}\n", function_declarator);
            },
            "default_method_clause" => {
                let default_method_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, "{}\n", default_method_clause);
            },
            "delete_method_clause" => {
                let delete_method_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, "{}\n", delete_method_clause);
            },
            "pure_virtual_clause" => {
                let pure_virtual_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, "{}\n", pure_virtual_clause);
            },
            "explicit_function_specifier" => {
                let explicit_function_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", explicit_function_specifier);
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, "{}\n", pointer_declarator);
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                let _ = write!(result, "{}\n", parenthesized_declarator);
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                let _ = write!(result, "{} ", struct_specifier.trim_end());
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                let _ = write!(result, "{} ", union_specifier.trim_end());
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                let _ = write!(result, "{} ", enum_specifier.trim_end());
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", class_specifier.trim_end());
            },
            "storage_class_specifier" => {
                let storage_class_specifier = handle_storage_class_specifier(ctx, node, src);
                let _ = write!(result, "{} ", storage_class_specifier);
            },
            "sized_type_specifier" => {
                let sized_type_specifier = handle_sized_type_specifier(ctx, node, src);
                let _ = write!(result, "{} ", sized_type_specifier);
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", template_type);
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, "{}\n", reference_declarator);
            },
            "optional_parameter_declaration" => {
                let optional_parameter_declaration = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", optional_parameter_declaration);
            },
            "operator_cast" => {
                let operator_cast = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", operator_cast);
            },
            "placeholder_type_specifier" => {
                let placeholder_type_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", placeholder_type_specifier.trim());
            },
            "field_initializer_list" => {
                let field_initializer_list = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", field_initializer_list);
                result.truncate(result.trim_end().len());
                result += "\n";
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_comment_to_result(&mut result, &comment, node.start_byte(), src, "", "\n", true);
            },
            "attribute_specifier" | "attribute_declaration" => {
                let attribute = handle_attribute(node, src);
                let _ = write!(result, "{} ", attribute);
            },
            "alignas_qualifier" | "alignas_specifier" => {
                let alignas = handle_alignas_qualifier(ctx, node, src);
                let _ = write!(result, "{} ", alignas);
            },
            "requires_clause" if L::IS_CPP => {
                let requires_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, " {}\n", requires_clause);
            },
            "dependent_type" => {
                let dependent_type = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", dependent_type);
            },
            "declaration" if !L::IS_CPP => {
                let declaration = handle_declaration(ctx, node, src);
                let _ = write!(result, "{}\n", declaration);
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", macro_type_specifier);
            },
            "virtual" => result += "virtual ",
            "inline" => result += "inline ",
            "constexpr" => result += "constexpr ",
            "consteval" => result += "consteval ",
            "constinit" => result += "constinit ",
            "friend" => result += "friend ",
            ";" => {
                result.truncate(result.trim_end().len());
                result += ";\n";
            },
            _ => println!("You shouldn't be here (cpp function_definition): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if L::IS_CPP {
        if let Some(brace_idx) = result.find("\n{") {
            if result[..brace_idx].contains(" &") {
                let sig = utils::remove_reference_spaces(&result[..brace_idx]);
                result = format!("{}{}", sig, &result[brace_idx..]);
            }
        } else {
            result = utils::remove_reference_spaces_owned(result);
        }
    }
    result = utils::ensure_space_after_char_owned(result, '=');
    result.truncate(result.trim_end().len());
    return result;
}

pub fn labeled_statement_has_case(root: Node) -> bool {
    for child in root.children(&mut root.walk()) {
        match child.grammar_name() {
            "case_statement" => return true,
            "labeled_statement" if labeled_statement_has_case(child) => return true,
            _ => {},
        }
    }
    false
}

pub fn handle_block_function_definition<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut first_non_comment: Option<Node> = None;
    let mut second_non_comment: Option<Node> = None;
    let mut has_compound = false;
    for child in root.children(&mut root.walk()) {
        let g = child.grammar_name();
        if g == "comment" {
            continue;
        }
        if first_non_comment.is_none() {
            first_non_comment = Some(child);
        } else if second_non_comment.is_none() {
            second_non_comment = Some(child);
        }
        if g == "compound_statement" {
            has_compound = true;
        }
    }
    if has_compound {
        if let (Some(f), Some(s)) = (first_non_comment, second_non_comment) {
            if f.grammar_name() == "identifier"
                && f.utf8_text(src.as_bytes()).unwrap_or("").trim() == "else"
                && matches!(s.grammar_name(), "function_declarator" | "macro_type_specifier")
            {
                let mut header = String::new();
                let mut body_str = String::new();
                for node in root.children(&mut root.walk()) {
                    match node.grammar_name() {
                        "function_declarator" => header += &handle_function_declarator(ctx, node, src),
                        "macro_type_specifier" => header += &lang_node(ctx, node, src),
                        "compound_statement" => body_str = handle_inner_compound_statement(ctx, node, src),
                        _ => {},
                    }
                }
                let inner_loop = format_control_flow_body(&header, &[], "compound_statement", &body_str, false, src);
                return format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
            }
        }
    }
    let is_macro_loop = has_compound && match (first_non_comment, second_non_comment) {
        (Some(f), _) if f.grammar_name() == "function_declarator" || f.grammar_name() == "macro_type_specifier" => true,
        (Some(f), Some(s))
            if f.grammar_name() == "identifier"
                && (s.grammar_name() == "parenthesized_declarator" || s.grammar_name() == "function_declarator")
                && f.end_byte() == s.start_byte() =>
        {
            true
        },
        _ => false,
    };
    if is_macro_loop {
        let mut header = String::new();
        let mut mid_comments = Vec::<(String, usize, usize)>::new();
        let mut body_str = String::new();
        let mut seen_decl = false;
        let mut seen_body = false;
        for node in root.children(&mut root.walk()) {
            match node.grammar_name() {
                "function_declarator" => {
                    header += &handle_function_declarator(ctx, node, src);
                    seen_decl = true;
                },
                "macro_type_specifier" => {
                    header += &lang_node(ctx, node, src);
                    seen_decl = true;
                },
                "identifier" => {
                    header += handle_identifier(ctx, node, src);
                },
                "parenthesized_declarator" => {
                    header += &handle_parenthesized_declarator(ctx, node, src);
                    seen_decl = true;
                },
                "compound_statement" => {
                    body_str = handle_inner_compound_statement(ctx, node, src);
                    seen_body = true;
                },
                "comment" => {
                    let comment = handle_comment(ctx, node, src);
                    if seen_decl && !seen_body {
                        mid_comments.push((comment, node.start_byte(), node.end_byte()));
                    } else {
                        utils::append_expr_comment(&mut header, &comment, node.start_byte(), node.end_byte(), src);
                    }
                },
                _ => {},
            }
        }
        return format_control_flow_body(&header, &mid_comments, "compound_statement", &body_str, false, src);
    }
    handle_function_definition(ctx, root, src)
}

pub fn handle_expression_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "assignment_expression" => {
                result = handle_assignment_expression(ctx, node, src);
            },
            "update_expression" => {
                result = handle_update_expression(node, src).into_owned();
            },
            "call_expression" => {
                result = handle_call_expression(ctx, node, src);
            },
            "identifier" => {
                result = handle_identifier(ctx, node, src).to_string();
            },
            "qualified_identifier" => {
                result = lang_node(ctx, node, src).into_owned();
            },
            "binary_expression" => {
                result = handle_binary_expression(ctx, node, src);
            },
            "unary_expression" => {
                result = handle_unary_expression(ctx, node, src);
            },
            "pointer_expression" => {
                result = handle_pointer_expression(ctx, node, src);
            },
            "cast_expression" => {
                result = handle_cast_expression(ctx, node, src);
            },
            "conditional_expression" => {
                result = handle_conditional_expression(ctx, node, src);
            },
            "parenthesized_expression" => {
                result = handle_parenthesized_expression(ctx, node, src);
            },
            "field_expression" => {
                result = handle_field_expression(ctx, node, src);
            },
            "subscript_expression" => {
                result = handle_subscript_expression(ctx, node, src);
            },
            "compound_literal_expression" => {
                result = handle_compound_literal_expression(ctx, node, src);
            },
            "new_expression" => {
                result = lang_node(ctx, node, src).into_owned();
            },
            "delete_expression" => {
                result = lang_node(ctx, node, src).into_owned();
            },
            "throw_statement" => {
                result = lang_node(ctx, node, src).into_owned();
            },
            "comma_expression" => {
                result = handle_comma_expression(ctx, node, src);
            },
            "sizeof_expression" => {
                result = handle_sizeof_expression(ctx, node, src);
            },
            "offsetof_expression" => {
                result = handle_offsetof_expression(ctx, node, src);
            },
            "alignof_expression" => {
                result = handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result = lang_node(ctx, node, src).into_owned();
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                if result.is_empty() {
                    result = error;
                } else {
                    utils::append_error_token(&mut result, &error, node.end_byte(), src);
                }
            },
            "gnu_asm_expression" => {
                result = handle_gnu_asm_expression(node, src).to_string();
            },
            "lambda_expression" => {
                result = lang_node(ctx, node, src).into_owned();
                let head = result.split("\n").next().unwrap_or("").to_string();
                let mut temp = result.split("\n").skip(1).collect::<Vec<&str>>().join("\n");
                temp = utils::add_all_leading_tabs(&temp);
                result = format!("{}\n{}", head, temp);
            },
            "number_literal" => {
                if L::IS_CPP { result += handle_number_literal(node, src); }
                else { result = handle_number_literal(node, src).to_string(); }
            },
            "string_literal" => {
                if L::IS_CPP { result += &handle_string_literal(ctx, node, src); }
                else { result = handle_string_literal(ctx, node, src).into_owned(); }
            },
            "concatenated_string" => result += handle_concatenated_string(ctx, node, src).as_str(),
            "raw_string_literal" => result += handle_raw_string_literal(node, src),
            "char_literal" => {
                if L::IS_CPP { result += handle_char_literal(node, src); }
                else { result = handle_char_literal(node, src).to_string(); }
            },
            "true" => result += "true",
            "false" => result += "false",
            "null" => result += ctx.handle_null(node, src),
            "this" => result += "this",
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            ";" => {
                if !node.is_missing() {
                    result.truncate(result.trim_end().len());
                    result.push(';');
                }
            },
            _ => println!("You shouldn't be here (cpp expression_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if result.ends_with("\n\t") {
        result.truncate(result.len() - 2);
    }
    result = utils::remove_unnecessary_spaces_owned(result);
    return result;
}

pub fn handle_assignment_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            ";" => parts.push(Cow::Borrowed(";")),
            "=" => parts.push(Cow::Borrowed("=")),
            "+=" => parts.push(Cow::Borrowed("+=")),
            "-=" => parts.push(Cow::Borrowed("-=")),
            "*=" => parts.push(Cow::Borrowed("*=")),
            "/=" => parts.push(Cow::Borrowed("/=")),
            "%=" => parts.push(Cow::Borrowed("%=")),
            "<<=" => parts.push(Cow::Borrowed("<<=")),
            ">>=" => parts.push(Cow::Borrowed(">>=")),
            "&=" => parts.push(Cow::Borrowed("&=")),
            "|=" => parts.push(Cow::Borrowed("|=")),
            "^=" => parts.push(Cow::Borrowed("^=")),
            "this" => parts.push(Cow::Borrowed("this")),
            "true" => parts.push(Cow::Borrowed("true")),
            "false" => parts.push(Cow::Borrowed("false")),
            "null" => parts.push(Cow::from(ctx.handle_null(node, src).to_string())),
            "assignment_expression" => {
                let assignment_expression = handle_inner_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                parts.push(Cow::from(pointer_expression));
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::from(raw_string_literal));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "lambda_expression" => {
                let lambda_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(lambda_expression));
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(initializer_list));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, initializer_list));
                }
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                parts.push(Cow::from(template_function));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let trimmed_err = error.trim();
                if (trimmed_err.starts_with(')') || trimmed_err.starts_with(']')) && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, trimmed_err));
                    }
                } else {
                    parts.push(Cow::from(error));
                }
            },
            _ => println!("You shouldn't be here (cpp assignment_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join(" ");
    return result;
}

pub fn handle_inner_assignment_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                parts.push(Cow::from(pointer_expression));
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "lambda_expression" => {
                let lambda_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(lambda_expression));
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(initializer_list));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, initializer_list));
                }
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::from(raw_string_literal));
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let trimmed_err = error.trim();
                if (trimmed_err.starts_with(')') || trimmed_err.starts_with(']')) && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, trimmed_err));
                    }
                } else {
                    parts.push(Cow::from(error));
                }
            },
            "this" => parts.push(Cow::Borrowed("this")),
            "true" => parts.push(Cow::Borrowed("true")),
            "false" => parts.push(Cow::Borrowed("false")),
            "null" => parts.push(Cow::from(ctx.handle_null(node, src).to_string())),
            "=" => parts.push(Cow::Borrowed("=")),
            "+=" => parts.push(Cow::Borrowed("+=")),
            "-=" => parts.push(Cow::Borrowed("-=")),
            "*=" => parts.push(Cow::Borrowed("*=")),
            "/=" => parts.push(Cow::Borrowed("/=")),
            "%=" => parts.push(Cow::Borrowed("%=")),
            "|=" => parts.push(Cow::Borrowed("|=")),
            "&=" => parts.push(Cow::Borrowed("&=")),
            "^=" => parts.push(Cow::Borrowed("^=")),
            ">>=" => parts.push(Cow::Borrowed(">>=")),
            "<<=" => parts.push(Cow::Borrowed("<<=")),
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                parts.push(Cow::from(template_function));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp inner_assignment_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join(" ").to_string();
    return result;
}

pub fn handle_inner_compound_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let child_cnt = root.child_count();
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(child_cnt);
    let mut children = Vec::with_capacity(child_cnt);
    children.extend(root.children(&mut root.walk()));
    let mut idx = 0usize;
    while idx < children.len() {
        let node = children[idx];
        if node.grammar_name() == "ERROR" {
            if let Some((recovered_out, new_end_idx)) = try_recover_preproc_interrupted_init_decl(ctx, root, &children, idx, src) {
                parts.push(Cow::from(recovered_out.trim_end_matches('\n').to_string()));
                idx = new_end_idx + 1;
                continue;
            }
        }
        if matches!(
            node.grammar_name(),
            "function_definition" | "declaration" | "expression_statement" | "ERROR"
        ) {
            if let Some((split_out, new_end_idx)) = try_split_leading_statement_macro(ctx, &children, idx, src) {
                parts.push(Cow::from(split_out.trim_end_matches('\n').to_string()));
                idx = new_end_idx + 1;
                continue;
            }
        }
        idx += 1;
        match node.grammar_name() {
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                if node_has_missing_semicolon(node)
                    && expression_statement.trim_end().ends_with(')')
                    && idx < children.len()
                    && children[idx].grammar_name() == "compound_statement"
                {
                    let body_node = children[idx];
                    idx += 1;
                    let body_str = handle_inner_compound_statement(ctx, body_node, src);
                    let merged = format_control_flow_body(&expression_statement, &[], "compound_statement", &body_str, false, src);
                    parts.push(Cow::from(utils::add_all_leading_tabs(&merged)));
                } else if !L::IS_CPP
                    && node_has_missing_semicolon(node)
                    && expression_statement.trim_end().ends_with(')')
                    && node.named_child(0).map(|c| c.grammar_name() == "call_expression").unwrap_or(false)
                    && idx < children.len()
                    && children[idx].grammar_name() == "expression_statement"
                {
                    let stmt_node = children[idx];
                    idx += 1;
                    let stmt_str = handle_expression_statement(ctx, stmt_node, src);
                    let kind = if expression_statement.len() + 1 + stmt_str.len() > 88 {
                        "for_statement"
                    } else {
                        "expression_statement"
                    };
                    let merged = format_control_flow_body(&expression_statement, &[], kind, &stmt_str, false, src);
                    parts.push(Cow::from(utils::add_all_leading_tabs(&merged)));
                } else {
                    parts.push(Cow::from(format!("\t{}", expression_statement)));
                }
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", return_statement)));
            },
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", goto_statement)));
            },
            "throw_statement" => {
                let throw_statement = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", throw_statement)));
            },
            "if_statement" => {
                let mut if_statement = handle_if_statement(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == "compound_statement" {
                    if let Some(attached) = try_attach_trailing_macro_loop_body(ctx, node, &if_statement, children[idx], src) {
                        idx += 1;
                        if_statement = attached;
                    }
                }
                if_statement = utils::add_all_leading_tabs(&if_statement);
                parts.push(Cow::from(if_statement));
            },
            "switch_statement" => {
                let mut switch_statement = handle_switch_statement(ctx, node, src);
                switch_statement = utils::add_all_leading_tabs(&switch_statement);
                parts.push(Cow::from(switch_statement));
            },
            "break_statement" => {
                parts.push(Cow::Borrowed("\tbreak;"));
            },
            "continue_statement" => {
                parts.push(Cow::Borrowed("\tcontinue;"));
            },
            "case_statement" => {
                let mut case_statement = handle_case_statement(ctx, node, src);
                case_statement = utils::remove_blank_lines(case_statement.split("\n").collect::<Vec<&str>>());
                parts.push(Cow::from(case_statement));
            },
            "declaration" => {
                let mut declaration = handle_declaration(ctx, node, src);
                if node_has_missing_semicolon(node)
                    && declaration.trim_end().ends_with(')')
                    && idx < children.len()
                    && children[idx].grammar_name() == "compound_statement"
                {
                    let body_node = children[idx];
                    idx += 1;
                    let body_str = handle_inner_compound_statement(ctx, body_node, src);
                    let merged = format_control_flow_body(&declaration, &[], "compound_statement", &body_str, false, src);
                    declaration = utils::add_all_leading_tabs(&merged);
                } else {
                    declaration = utils::add_all_leading_tabs(&declaration);
                }
                parts.push(Cow::from(declaration));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, true);
            },
            "compound_statement" => {
                let compound_statement = handle_nested_inner_compound_statement(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", compound_statement)));
            },
            "while_statement" => {
                let mut while_statement = handle_while_statement(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == "compound_statement" {
                    if let Some(attached) = try_attach_trailing_macro_loop_body(ctx, node, &while_statement, children[idx], src) {
                        idx += 1;
                        while_statement = attached;
                    }
                }
                while_statement = utils::add_all_leading_tabs(&while_statement);
                parts.push(Cow::from(while_statement));
            },
            "preproc_call" => {
                let preproc_call = handle_preproc_call(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", preproc_call)));
            },
            "preproc_ifdef" => {
                let mut preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                let has_case = node.children(&mut node.walk()).any(|c| c.grammar_name() == "case_statement");
                if !has_case {
                    preproc_ifdef = utils::add_all_leading_tabs(&preproc_ifdef);
                }
                parts.push(Cow::from(preproc_ifdef));
            },
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                while idx < children.len() && children[idx].start_byte() < end_b {
                    idx += 1;
                }
                parts.push(Cow::from(preproc_def));
            },
            "preproc_function_def" => {
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                while idx < children.len() && children[idx].start_byte() < end_b {
                    idx += 1;
                }
                parts.push(Cow::from(preproc_function_def));
            },
            "preproc_include" => {
                let preproc_include = handle_preproc_include(node, src);
                parts.push(Cow::from(format!("\t{}", preproc_include)));
            },
            "try_statement" => {
                let try_statement = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(try_statement));
            },
            "alias_declaration" => {
                let alias_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(alias_declaration));
            },
            "using_declaration" => {
                let using_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(using_declaration));
            },
            "static_assert_declaration" => {
                let static_assert_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(static_assert_declaration));
            },
            "type_definition" => {
                let type_definition = handle_type_definition(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", type_definition)));
            },
            "struct_specifier" => {
                let mut struct_specifier = handle_struct_specifier(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    struct_specifier.push(';');
                }
                struct_specifier = utils::add_all_leading_tabs(&struct_specifier);
                parts.push(Cow::from(struct_specifier));
            },
            "union_specifier" => {
                let mut union_specifier = handle_union_specifier(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    union_specifier.push(';');
                }
                union_specifier = utils::add_all_leading_tabs(&union_specifier);
                parts.push(Cow::from(union_specifier));
            },
            "enum_specifier" => {
                let mut enum_specifier = handle_enum_specifier(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    enum_specifier.push(';');
                }
                enum_specifier = utils::add_all_leading_tabs(&enum_specifier);
                parts.push(Cow::from(enum_specifier));
            },
            "class_specifier" => {
                let mut class_specifier = lang_node(ctx, node, src).into_owned();
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    class_specifier.push(';');
                }
                class_specifier = utils::add_all_leading_tabs(&class_specifier);
                parts.push(Cow::from(class_specifier));
            },
            "do_statement" => {
                let mut do_statement = handle_do_statement(ctx, node, src);
                do_statement = utils::add_all_leading_tabs(&do_statement);
                parts.push(Cow::from(do_statement));
            },
            "for_statement" => {
                let mut for_statement = handle_for_statement(ctx, node, src);
                for_statement = utils::add_all_leading_tabs(&for_statement);
                parts.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(for_range_loop));
            },
            "function_definition" => {
                let mut function_definition = handle_block_function_definition(ctx, node, src);
                function_definition = utils::add_all_leading_tabs(&function_definition);
                parts.push(Cow::from(function_definition));
            },
            "labeled_statement" => {
                let mut labeled_statement = handle_labeled_statement(ctx, node, src);
                if !L::IS_CPP && !labeled_statement_has_case(node) {
                    labeled_statement = utils::add_all_leading_tabs(&labeled_statement);
                }
                parts.push(Cow::from(labeled_statement));
            },
            "preproc_if" => {
                let mut preproc_if = handle_preproc_if(ctx, node, src);
                let has_case = node.children(&mut node.walk()).any(|c| c.grammar_name() == "case_statement");
                if !has_case {
                    preproc_if = utils::add_all_leading_tabs(&preproc_if);
                }
                parts.push(Cow::from(preproc_if));
            },
            "attributed_statement" => {
                let mut attributed_statement = handle_attributed_statement(ctx, node, src);
                attributed_statement = utils::add_all_leading_tabs(&attributed_statement);
                parts.push(Cow::from(attributed_statement));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                if idx < children.len() && children[idx].grammar_name() == ";" && !children[idx].is_missing() {
                    idx += 1;
                    parts.push(Cow::from(format!("\t{};", macro_type_specifier)));
                } else if idx < children.len() && children[idx].grammar_name() == "compound_statement" {
                    let body_node = children[idx];
                    idx += 1;
                    let body_str = handle_inner_compound_statement(ctx, body_node, src);
                    let merged = format_control_flow_body(&macro_type_specifier, &[], "compound_statement", &body_str, false, src);
                    parts.push(Cow::from(utils::add_all_leading_tabs(&merged)));
                } else {
                    parts.push(Cow::from(format!("\t{}", macro_type_specifier)));
                }
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", identifier)));
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                if let Some((else_out, new_idx)) = try_consume_error_else_macro_loop(ctx, &error, &children, idx, src) {
                    idx = new_idx;
                    parts.push(Cow::from(else_out));
                } else {
                    let indented = utils::add_all_leading_tabs(&error);
                    parts.push(Cow::from(indented));
                }
            },
            ";" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("\t;"));
                }
            },
            "{" => parts.push(Cow::Borrowed("{")),
            "}" => parts.push(Cow::Borrowed("}")),
            _ => println!("You shouldn't be here (inner_compound_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if root.start_position().row == root.end_position().row && root.named_child_count() == 1 {
        if parts.len() == 3 {
            let inner = parts[1].trim();
            if !inner.contains('\n') && !inner.contains("//") && inner.len() < 60 {
                return format!("{{ {} }}", inner);
            }
        } else if parts.len() == 2 && parts[0].starts_with('{') && parts[1] == "}" && !parts[0].contains('\n') && !parts[0].contains("//") {
            return format!("{} }}", parts[0]);
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_call_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()));
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                if result.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false) {
                    result.push(' ');
                }
                result += &identifier;
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                if result.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false) {
                    result.push(' ');
                }
                result += &primitive_type;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                if result.chars().last().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false) {
                    result.push(' ');
                }
                result += &qualified_identifier;
            },
            "argument_list" => {
                let argument_list = handle_argument_list(ctx, node, src);
                result += &argument_list;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                result += &template_function;
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                result += &template_type;
            },
            "lambda_expression" => {
                let lambda_expression = lang_node(ctx, node, src);
                result += &lambda_expression;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "dependent_type" if L::IS_CPP => {
                let dependent_type = lang_node(ctx, node, src);
                result += &dependent_type;
            },
            "new_expression" if L::IS_CPP => {
                let expr = lang_node(ctx, node, src);
                result += &expr;
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                result += &compound_literal_expression;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            ";" => result += ";",
            _ => println!("You shouldn't be here (cpp call_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

enum ControlTailItem {
    Comment(String, usize, usize),
    Clause(String),
}

pub fn format_control_flow_body(
    header: &str,
    mid_comments: &[(String, usize, usize)],
    body_kind: &str,
    body_str: &str,
    allow_else_if: bool,
    src: &str,
) -> String {
    let is_empty_semi = body_kind == ";" || (body_kind == "expression_statement" && body_str.trim() == ";");
    let needs_braces = body_kind != "compound_statement"
        && !is_empty_semi
        && !body_kind.is_empty()
        && !(allow_else_if && body_kind == "if_statement")
        && (!mid_comments.is_empty()
            || header.contains('\n')
            || body_str.contains('\n')
            || matches!(
                body_kind,
                "if_statement"
                    | "for_statement"
                    | "for_range_loop"
                    | "while_statement"
                    | "do_statement"
                    | "switch_statement"
            ));

    if !needs_braces {
        if is_empty_semi && mid_comments.is_empty() {
            return format!("{};", header);
        }
        let mut parts = Vec::<Cow<'_, str>>::new();
        parts.push(Cow::Borrowed(header));
        for (comment, start_b, end_b) in mid_comments {
            utils::push_expr_comment(&mut parts, comment, *start_b, *end_b, src);
        }
        if !body_str.is_empty() {
            parts.push(Cow::Borrowed(body_str));
        }
        return utils::join_expr_parts(&parts);
    }

    let mut out = format!("{} {{", header);
    for (comment, start_b, _end_b) in mid_comments {
        if !out.contains('\n') {
            if let Some(gap) = utils::trailing_comment_gap(*start_b, src) {
                let clean = comment
                    .trim_start_matches(utils::COMMENT_OFFSET_SENTINEL)
                    .trim_start_matches(utils::COMMENT_COL0_SENTINEL);
                out.push_str(gap);
                out.push_str(clean);
                continue;
            }
        }
        let clean_lines: String = comment
            .split('\n')
            .enumerate()
            .map(|(i, l)| {
                let s = l
                    .trim_start_matches(utils::COMMENT_OFFSET_SENTINEL)
                    .trim_start_matches(utils::COMMENT_COL0_SENTINEL);
                let trimmed_l = s.trim_start();
                if i > 0 && trimmed_l.starts_with('*') {
                    format!(" {}", trimmed_l)
                } else {
                    trimmed_l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        out.push('\n');
        out.push_str(&utils::add_all_leading_tabs(&clean_lines));
    }
    out.push('\n');
    out.push_str(&utils::add_all_leading_tabs(body_str));
    out.push_str("\n}");
    out
}

pub fn handle_if_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut header_parts = Vec::<Cow<'_, str>>::new();
    let mut mid_comments = Vec::<(String, usize, usize)>::new();
    let mut body_kind = "";
    let mut body_str = String::new();
    let mut seen_cond = false;
    let mut seen_body = false;
    let mut tail_items = Vec::<ControlTailItem>::new();

    for node in root.children(&mut root.walk()) {
        let kind = node.grammar_name();
        match kind {
            "if" => header_parts.push(Cow::Borrowed("if")),
            "constexpr" => header_parts.push(Cow::Borrowed("constexpr")),
            "consteval" => {
                seen_cond = true;
                header_parts.push(Cow::Borrowed("consteval"));
            },
            "!" if !seen_cond => header_parts.push(Cow::Borrowed("!")),
            "parenthesized_expression" if !seen_cond => {
                seen_cond = true;
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                header_parts.push(Cow::Owned(parenthesized_expression));
            },
            "condition_clause" if !seen_cond => {
                seen_cond = true;
                let condition_clause = lang_node(ctx, node, src);
                header_parts.push(Cow::from(condition_clause));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !seen_cond {
                    utils::push_expr_comment(&mut header_parts, &comment, node.start_byte(), node.end_byte(), src);
                } else if !seen_body {
                    mid_comments.push((comment, node.start_byte(), node.end_byte()));
                } else {
                    tail_items.push(ControlTailItem::Comment(comment, node.start_byte(), node.end_byte()));
                }
            },
            "else_clause" => {
                let else_clause = handle_else_clause(ctx, node, src);
                tail_items.push(ControlTailItem::Clause(else_clause));
            },
            "compound_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_inner_compound_statement(ctx, node, src);
            },
            "return_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_return_statement(ctx, node, src);
            },
            "expression_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_expression_statement(ctx, node, src);
            },
            "if_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_if_statement(ctx, node, src);
            },
            "for_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_for_statement(ctx, node, src);
            },
            "for_range_loop" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "while_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_while_statement(ctx, node, src);
            },
            "do_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_do_statement(ctx, node, src);
            },
            "continue_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "continue;".to_string();
            },
            "goto_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_goto_statement(ctx, node, src);
            },
            "throw_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "switch_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_switch_statement(ctx, node, src);
            },
            "break_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "break;".to_string();
            },
            "attributed_statement" => {
                seen_body = true;
                let has_compound = node.children(&mut node.walk()).any(|c| c.grammar_name() == "compound_statement");
                body_kind = if has_compound { "compound_statement" } else { kind };
                body_str = handle_attributed_statement(ctx, node, src);
            },
            "ERROR" => {
                let err = handle_error(ctx, node, src);
                if !seen_cond {
                    header_parts.push(Cow::Owned(err));
                } else if !seen_body {
                    seen_body = true;
                    body_kind = kind;
                    body_str = err;
                } else {
                    tail_items.push(ControlTailItem::Clause(err));
                }
            },
            ";" => {
                seen_body = true;
                body_kind = kind;
                body_str = ";".to_string();
            },
            _ => println!("You shouldn't be here (cpp if_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }

    let header = utils::join_expr_parts(&header_parts);
    let first = format_control_flow_body(&header, &mid_comments, body_kind, &body_str, false, src);
    if tail_items.is_empty() {
        return first;
    }
    let mut all = Vec::<Cow<'_, str>>::with_capacity(1 + tail_items.len());
    all.push(Cow::Owned(first));
    let mut force_newline_next = false;
    for item in tail_items {
        match item {
            ControlTailItem::Comment(comment, start_b, end_b) => {
                utils::push_tail_comment(&mut all, &mut force_newline_next, &comment, start_b, end_b, src);
            },
            ControlTailItem::Clause(clause) => {
                utils::push_tail_clause(&mut all, &mut force_newline_next, clause);
            },
        }
    }
    utils::join_expr_parts(&all)
}

pub fn handle_else_clause<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut mid_comments = Vec::<(String, usize, usize)>::new();
    let mut body_kind = "";
    let mut body_str = String::new();
    let mut seen_body = false;
    let mut tail_items = Vec::<ControlTailItem>::new();

    for node in root.children(&mut root.walk()) {
        let kind = node.grammar_name();
        match kind {
            "else" => {},
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !seen_body {
                    mid_comments.push((comment, node.start_byte(), node.end_byte()));
                } else {
                    tail_items.push(ControlTailItem::Comment(comment, node.start_byte(), node.end_byte()));
                }
            },
            "compound_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_inner_compound_statement(ctx, node, src);
            },
            "switch_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_switch_statement(ctx, node, src);
            },
            "if_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_if_statement(ctx, node, src);
            },
            "return_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_return_statement(ctx, node, src);
            },
            "expression_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_expression_statement(ctx, node, src);
            },
            "for_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_for_statement(ctx, node, src);
            },
            "for_range_loop" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "while_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_while_statement(ctx, node, src);
            },
            "do_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_do_statement(ctx, node, src);
            },
            "continue_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "continue;".to_string();
            },
            "break_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "break;".to_string();
            },
            "goto_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_goto_statement(ctx, node, src);
            },
            "throw_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "attributed_statement" => {
                seen_body = true;
                let has_compound = node.children(&mut node.walk()).any(|c| c.grammar_name() == "compound_statement");
                body_kind = if has_compound { "compound_statement" } else { kind };
                body_str = handle_attributed_statement(ctx, node, src);
            },
            "ERROR" => {
                let err = handle_error(ctx, node, src);
                if !seen_body {
                    seen_body = true;
                    body_kind = kind;
                    body_str = err;
                } else {
                    tail_items.push(ControlTailItem::Clause(err));
                }
            },
            ";" => {
                seen_body = true;
                body_kind = kind;
                body_str = ";".to_string();
            },
            _ => println!("You shouldn't be here (cpp else_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }

    let first = format_control_flow_body("else", &mid_comments, body_kind, &body_str, true, src);
    if tail_items.is_empty() {
        return first;
    }
    let mut all = Vec::<Cow<'_, str>>::with_capacity(1 + tail_items.len());
    all.push(Cow::Owned(first));
    let mut force_newline_next = false;
    for item in tail_items {
        match item {
            ControlTailItem::Comment(comment, start_b, end_b) => {
                utils::push_tail_comment(&mut all, &mut force_newline_next, &comment, start_b, end_b, src);
            },
            ControlTailItem::Clause(clause) => {
                utils::push_tail_clause(&mut all, &mut force_newline_next, clause);
            },
        }
    }
    utils::join_expr_parts(&all)
}

pub fn handle_switch_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "switch" => result += "switch ",
            "compound_statement" => {
                let compound_statement = handle_inner_compound_statement(ctx, node, src);
                result += &compound_statement;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                let _ = write!(result, "{} ", parenthesized_expression);
            },
            "condition_clause" => {
                let condition_clause = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", condition_clause);
            },
            _ => println!("You shouldn't be here (cpp switch_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_case_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    let mut opened_inline_brace = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", expression_statement);
            },
            "compound_statement" => {
                let compound_statement = handle_inner_compound_statement(ctx, node, src);
                if result.ends_with(":\n") {
                    result.pop();
                    let _ = write!(result, " {}\n", compound_statement);
                    opened_inline_brace = true;
                } else {
                    let _ = write!(result, "{}\n", compound_statement);
                }
            },
            "case" => {
                result += "case ";
            },
            "break_statement" => {
                if opened_inline_brace && result.ends_with("}\n") {
                    result.pop();
                    result += " break;";
                    opened_inline_brace = false;
                } else {
                    result += "\tbreak;";
                }
            },
            "declaration" => {
                let mut declaration = handle_declaration(ctx, node, src);
                declaration = utils::add_all_leading_tabs(&declaration);
                let _ = write!(result, "{}\n", declaration);
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", return_statement);
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", if_statement);
            },
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", goto_statement);
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                let _ = write!(result, "{}\n", switch_statement);
            },
            "default" => {
                result += "default"
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_comment_to_result(&mut result, &comment, node.start_byte(), src, "\t", "\n", true);
            },
            "continue_statement" => {
                if opened_inline_brace && result.ends_with("}\n") {
                    result.pop();
                    result += " continue;";
                    opened_inline_brace = false;
                } else {
                    result += "\tcontinue;";
                }
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", while_statement);
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", for_statement);
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                let _ = write!(result, "\t{}\n", for_range_loop);
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                let _ = write!(result, "\t{}\n", do_statement);
            },
            "labeled_statement" => {
                let labeled_statement = handle_labeled_statement(ctx, node, src);
                if labeled_statement_has_case(node) {
                    let _ = write!(result, "{}\n", labeled_statement);
                } else {
                    let _ = write!(result, "\t{}\n", labeled_statement);
                }
            },
            "function_definition" => {
                let mut function_definition = handle_block_function_definition(ctx, node, src);
                function_definition = utils::add_all_leading_tabs(&function_definition);
                let _ = write!(result, "{}\n", function_definition);
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "attributed_statement" => {
                let mut attributed_statement = handle_attributed_statement(ctx, node, src);
                attributed_statement = utils::add_all_leading_tabs(&attributed_statement);
                let _ = write!(result, "{}\n", attributed_statement);
            },
            ":" => {
                result.truncate(result.trim_end().len());
                result += ":\n"
            },
            ";" => {
                if !node.is_missing() {
                    result += "\t;\n";
                }
            },
            _ => println!("You shouldn't be here (cpp case_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_goto_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "goto" => {
                result += "goto ";
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            ";" => {
                result.truncate(result.trim_end().len());
                result += ";";
            },
            _ => println!("You shouldn't be here (cpp goto_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_while_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut header_parts = Vec::<Cow<'_, str>>::new();
    let mut mid_comments = Vec::<(String, usize, usize)>::new();
    let mut body_kind = "";
    let mut body_str = String::new();
    let mut seen_cond = false;
    let mut seen_body = false;

    for node in root.children(&mut root.walk()) {
        let kind = node.grammar_name();
        match kind {
            "while" => header_parts.push(Cow::Borrowed("while")),
            "parenthesized_expression" if !seen_cond => {
                seen_cond = true;
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                header_parts.push(Cow::Owned(parenthesized_expression));
            },
            "condition_clause" if !seen_cond => {
                seen_cond = true;
                let condition_clause = lang_node(ctx, node, src);
                header_parts.push(Cow::from(condition_clause));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !seen_cond {
                    utils::push_expr_comment(&mut header_parts, &comment, node.start_byte(), node.end_byte(), src);
                } else if !seen_body {
                    mid_comments.push((comment, node.start_byte(), node.end_byte()));
                }
            },
            "compound_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_compound_statement(ctx, node, src);
            },
            "expression_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_expression_statement(ctx, node, src);
            },
            "switch_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_switch_statement(ctx, node, src);
            },
            "if_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_if_statement(ctx, node, src);
            },
            "for_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_for_statement(ctx, node, src);
            },
            "for_range_loop" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "while_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_while_statement(ctx, node, src);
            },
            "do_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_do_statement(ctx, node, src);
            },
            "return_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_return_statement(ctx, node, src);
            },
            "break_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "break;".to_string();
            },
            "continue_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "continue;".to_string();
            },
            "goto_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_goto_statement(ctx, node, src);
            },
            "throw_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "attributed_statement" => {
                seen_body = true;
                let has_compound = node.children(&mut node.walk()).any(|c| c.grammar_name() == "compound_statement");
                body_kind = if has_compound { "compound_statement" } else { kind };
                body_str = handle_attributed_statement(ctx, node, src);
            },
            "ERROR" => {
                let err = handle_error(ctx, node, src);
                if !seen_cond {
                    header_parts.push(Cow::Owned(err));
                } else if !seen_body {
                    seen_body = true;
                    body_kind = kind;
                    body_str = err;
                }
            },
            ";" => {
                seen_body = true;
                body_kind = kind;
                body_str = ";".to_string();
            },
            _ => println!("You shouldn't be here (cpp while_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let header = utils::join_expr_parts(&header_parts);
    format_control_flow_body(&header, &mid_comments, body_kind, &body_str, false, src)
}

pub fn handle_argument_list<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()) + 4);
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "," => result += ", ",
            "(" => result += "(",
            ")" => result += ")",
            "null" => result += ctx.handle_null(node, src),
            "true" => result += "true",
            "false" => result += "false",
            "this" => result += "this",
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                result += &conditional_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                result += &assignment_expression;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += &raw_string_literal;
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                result += &initializer_list;
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                result += &new_expression;
            },
            "parameter_pack_expansion" => {
                let parameter_pack_expansion = lang_node(ctx, node, src);
                result += &parameter_pack_expansion;
            },
            "lambda_expression" => {
                let lambda_expression = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                result += lambda_expression.trim_start();
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                if L::IS_CPP && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    if let Some((head, tail)) = compound_literal_expression.split_once("){") {
                        result += head;
                        result += ")\n\t{";
                        result += tail;
                    } else {
                        result += &compound_literal_expression;
                    }
                } else {
                    result += &compound_literal_expression;
                }
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                result += &template_function;
            },
            "type_descriptor" => {
                let type_descriptor = handle_type_descriptor(ctx, node, src);
                result += &type_descriptor;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "dependent_type" if L::IS_CPP => {
                let dependent_type = lang_node(ctx, node, src);
                result += &dependent_type;
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp argument_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_return_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result: String;
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "compound_statement" => {
                let compound_statement = handle_compound_statement(ctx, node, src);
                parts.push(Cow::from(compound_statement));
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                parts.push(Cow::from(pointer_expression));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(initializer_list));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, initializer_list));
                }
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "lambda_expression" => {
                let lambda_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(lambda_expression));
            },
            "comma_expression" => {
                let comma_expression = handle_comma_expression(ctx, node, src);
                parts.push(Cow::from(comma_expression));
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::from(raw_string_literal));
            },
            "return" => {
                parts.push(Cow::Borrowed("return"));
            },
            "null" => {
                parts.push(Cow::from(ctx.handle_null(node, src).to_string()));
            },
            "this" => {
                parts.push(Cow::Borrowed("this"));
            },
            "false" => {
                parts.push(Cow::Borrowed("false"));
            },
            "true" => {
                parts.push(Cow::Borrowed("true"));
            },
            ";" => {
                parts.push(Cow::Borrowed(";"));
            },
            _ => {
                let label = if L::IS_CPP { "cpp return_statement" } else { "c return statement" };
                println!("You shouldn't be here ({}): {}: {}\n", label, node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
            },
        }
    }
    result = parts.join(" ");
    result = utils::remove_unnecessary_spaces(&result);
    return result;
}

pub fn handle_comment<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "(" => (),
            ")" => (),
            "," => (),
            "parameter_declaration" => (),
            "comment" => {
                let comment = extract_comment(node, src);
                parts.push(Cow::from(comment));
            },
            _ => println!("You shouldn't be here (cpp comment): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap()),
        }
    }
    let result: String;
    if parts.len() == 0 {
        result = root.utf8_text(src.as_bytes()).unwrap().to_string();
    }
    else {
        result = parts.join(" ");
    }
    let (ref_byte, is_top_level) = find_comment_ref_byte(ctx, root, src);
    return utils::format_standalone_comment_indent(&result, root.start_byte(), ref_byte, src, is_top_level);
}

pub fn handle_function_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        if L::IS_CPP && node.grammar_name() == "operator_name" {
            result += &lang_node(ctx, node, src);
        } else if L::IS_CPP && node.grammar_name() == "trailing_return_type" {
            if !result.is_empty() && !result.ends_with(' ') {
                result += " ";
            }
            result += &lang_node(ctx, node, src);
        } else if L::IS_CPP && node.grammar_name() == "noexcept" {
            if !result.is_empty() && !result.ends_with(' ') {
                result += " ";
            }
            result += &handle_noexcept(ctx, node, src);
        } else if L::IS_CPP && (node.grammar_name() == "ref_qualifier" || node.grammar_name() == "requires_clause") {
            if !result.is_empty() && !result.ends_with(' ') {
                result += " ";
            }
            result += &lang_node(ctx, node, src);
        } else if node.child_count() == 0 {
            if !result.is_empty() && !result.ends_with(' ') && node.grammar_name() == "identifier" {
                result += " ";
            }
            result += node.utf8_text(src.as_bytes()).unwrap();
        } else {
            if node.grammar_name() == "ERROR" && result.ends_with(')') {
                result += " ";
            }
            let mut temp = String::new();
            for subnode in node.children(&mut node.walk()) {
                match subnode.grammar_name() {
                    "," => temp += ", ",
                    "(" => temp += "(",
                    ")" => temp += ")",
                    "pointer_declarator" => {
                        let pointer_declarator = handle_pointer_declarator(ctx, subnode, src);
                        temp += &pointer_declarator;
                    },
                    "parenthesized_declarator" => {
                        let parenthesized_declarator = handle_parenthesized_declarator(ctx, subnode, src);
                        temp += &parenthesized_declarator;
                    },
                    "parameter_declaration" => {
                        let mut parameter_declaration = handle_parameter_declaration(ctx, subnode, src);
                        parameter_declaration = utils::remove_pointer_spaces(&parameter_declaration);
                        temp += &parameter_declaration;
                    },
                    "identifier" => {
                        let identifier = handle_identifier(ctx, subnode, src);
                        temp += &identifier;
                    },
                    "variadic_parameter" => {
                        let variadic_parameter = handle_variadic_parameter(ctx, subnode, src);
                        temp += &variadic_parameter;
                    },
                    "comment" => {
                        let comment = handle_comment(ctx, subnode, src);
                        utils::append_param_comment(&mut temp, &comment, subnode.start_byte(), subnode.end_byte(), src);
                    },
                    "ERROR" => {
                        let error = handle_error(ctx, subnode, src);
                        temp += &error;
                    },
                    _ => {
                        if !ctx.handle_function_declarator_subnode(subnode, src, &mut temp) {
                            println!(
                                "You shouldn't be here ({} function_declarator): {}: {}\n",
                                L::LANG,
                                subnode.grammar_name(),
                                subnode.utf8_text(src.as_bytes()).unwrap_or("")
                            );
                        }
                    },
                }
            }
            result += &temp;
        }
    }
    if L::IS_CPP {
        result = utils::remove_reference_spaces(&result);
    }
    result
}

pub fn handle_pointer_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.kind() {
            "*" => {
                result += "*";
                let child_result = handle_pointer_declarator(ctx, node.named_child(0).unwrap_or(node), src);
                result += &child_result;
            },
            "pointer_declarator" => {
                let child_result = handle_pointer_declarator(ctx, node, src);
                result += &child_result;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                let _ = write!(result, " {}", function_declarator);
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                let _ = write!(result, " {}", parenthesized_declarator);
            },
            "type_identifier" => {
                let type_identifier = handle_type_identifier(node, src);
                let _ = write!(result, " {}", type_identifier);
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                let _ = write!(result, " {}", type_qualifier);
            },
            "field_identifier" => {
                let field_identifier = handle_field_identifier(node, src);
                let _ = write!(result, " {}", field_identifier);
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                let _ = write!(result, " {}", array_declarator);
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                result += &reference_declarator;
            },
            "ms_pointer_modifier" => {
                let modifier = node.utf8_text(src.as_bytes()).unwrap_or("").trim();
                let _ = write!(result, " {}", modifier);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let _ = write!(result, " {}", error);
            },
            _ => println!("You shouldn't be here (cpp pointer_declarator): {}: {}\n", node.kind(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_identifier<'a, L: AstLang>(ctx: &L, root: Node, src: &'a str) -> &'a str {
    if root.child_count() == 0 {
        return root.utf8_text(src.as_bytes()).unwrap_or("");
    }
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => return handle_identifier(ctx, node, src),
            ";" => return ";",
            _ => println!("You shouldn't be here (cpp identifier): {}: {}\n", root.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    root.utf8_text(src.as_bytes()).unwrap_or("")
}

pub fn handle_nested_inner_compound_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    return handle_inner_compound_statement(ctx, root, src);
}

fn try_format_cpp_bool_template_call<L: AstLang>(ctx: &L, root: Node, src: &str) -> Option<String> {
    if !L::IS_CPP || root.child_count() != 3 {
        return None;
    }
    let lhs = root.child(0)?;
    let gt_op = root.child(1)?;
    let rhs = root.child(2)?;
    if gt_op.grammar_name() != ">"
        || rhs.grammar_name() != "parenthesized_expression"
        || gt_op.end_byte() != rhs.start_byte()
        || lhs.grammar_name() != "binary_expression"
        || lhs.child_count() != 3
    {
        return None;
    }
    let callee = lhs.child(0)?;
    let lt_op = lhs.child(1)?;
    let targ = lhs.child(2)?;
    if lt_op.grammar_name() != "<"
        || callee.end_byte() != lt_op.start_byte()
        || lt_op.end_byte() != targ.start_byte()
        || targ.end_byte() != gt_op.start_byte()
    {
        return None;
    }
    let callee_str: Cow<'_, str> = match callee.grammar_name() {
        "identifier" => Cow::Borrowed(handle_identifier(ctx, callee, src)),
        "qualified_identifier" => lang_node(ctx, callee, src),
        "field_expression" => Cow::Owned(handle_field_expression(ctx, callee, src)),
        _ => return None,
    };
    let targ_str: Cow<'_, str> = match targ.grammar_name() {
        "true" => Cow::Borrowed("true"),
        "false" => Cow::Borrowed("false"),
        "number_literal" => Cow::Borrowed(handle_number_literal(targ, src)),
        "identifier" => Cow::Borrowed(handle_identifier(ctx, targ, src)),
        "qualified_identifier" => lang_node(ctx, targ, src),
        _ => return None,
    };
    let args_str = handle_parenthesized_expression(ctx, rhs, src);
    Some(format!("{}<{}>{}", callee_str, targ_str, args_str))
}

pub fn handle_binary_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    if let Some(tmpl_call) = try_format_cpp_bool_template_call(ctx, root, src) {
        return tmpl_call;
    }
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "binary_expression" => {
                let binary_expression = handle_inner_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "pointer_expression" => {
                let mut pointer_expression = handle_pointer_expression(ctx, node, src);
                if !L::IS_CPP {
                    pointer_expression = utils::remove_dereference_spaces(&pointer_expression);
                }
                parts.push(Cow::from(pointer_expression));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "preproc_defined" => {
                let preproc_defined = handle_preproc_defined(ctx, node, src);
                parts.push(Cow::from(preproc_defined));
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::Borrowed(raw_string_literal));
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                parts.push(Cow::from(template_function));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "null" => parts.push(Cow::from(ctx.handle_null(node, src).to_string())),
            "true" => parts.push(Cow::Borrowed("true")),
            "false" => parts.push(Cow::Borrowed("false")),
            "this" => parts.push(Cow::Borrowed("this")),
            "+" => parts.push(Cow::Borrowed("+")),
            "-" => parts.push(Cow::Borrowed("-")),
            "*" => parts.push(Cow::Borrowed("*")),
            "/" => parts.push(Cow::Borrowed("/")),
            "%" => parts.push(Cow::Borrowed("%")),
            ">" => parts.push(Cow::Borrowed(">")),
            "<" => parts.push(Cow::Borrowed("<")),
            ">=" => parts.push(Cow::Borrowed(">=")),
            "<=" => parts.push(Cow::Borrowed("<=")),
            "<=>" => parts.push(Cow::Borrowed("<=>")),
            "!=" => parts.push(Cow::Borrowed("!=")),
            "==" => parts.push(Cow::Borrowed("==")),
            ">>" => parts.push(Cow::Borrowed(">>")),
            "<<" => parts.push(Cow::Borrowed("<<")),
            "|" => parts.push(Cow::Borrowed("|")),
            "||" => parts.push(Cow::Borrowed("||")),
            "&" => parts.push(Cow::Borrowed("&")),
            "&&" => parts.push(Cow::Borrowed("&&")),
            "^" => parts.push(Cow::Borrowed("^")),
            ";" => parts.push(Cow::Borrowed(";")),
            _ => println!("You shouldn't be here (cpp binary_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let mut result = utils::join_expr_parts(&parts);
    if !L::IS_CPP {
        result = utils::remove_unnecessary_spaces_owned(result);
    }
    return result;
}

pub fn handle_inner_binary_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    if let Some(tmpl_call) = try_format_cpp_bool_template_call(ctx, root, src) {
        return tmpl_call;
    }
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                parts.push(Cow::from(pointer_expression));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "preproc_defined" => {
                let preproc_defined = handle_preproc_defined(ctx, node, src);
                parts.push(Cow::from(preproc_defined));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::Borrowed(raw_string_literal));
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                parts.push(Cow::from(template_function));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "null" => parts.push(Cow::from(ctx.handle_null(node, src).to_string())),
            "this" => parts.push(Cow::Borrowed("this")),
            "true" => parts.push(Cow::Borrowed("true")),
            "false" => parts.push(Cow::Borrowed("false")),
            "+" => parts.push(Cow::Borrowed("+")),
            "-" => parts.push(Cow::Borrowed("-")),
            "*" => parts.push(Cow::Borrowed("*")),
            "/" => parts.push(Cow::Borrowed("/")),
            "%" => parts.push(Cow::Borrowed("%")),
            ">" => parts.push(Cow::Borrowed(">")),
            "<" => parts.push(Cow::Borrowed("<")),
            ">=" => parts.push(Cow::Borrowed(">=")),
            "<=" => parts.push(Cow::Borrowed("<=")),
            "<=>" => parts.push(Cow::Borrowed("<=>")),
            "!=" => parts.push(Cow::Borrowed("!=")),
            "==" => parts.push(Cow::Borrowed("==")),
            ">>" => parts.push(Cow::Borrowed(">>")),
            "<<" => parts.push(Cow::Borrowed("<<")),
            "|" => parts.push(Cow::Borrowed("|")),
            "||" => parts.push(Cow::Borrowed("||")),
            "&" => parts.push(Cow::Borrowed("&")),
            "&&" => parts.push(Cow::Borrowed("&&")),
            "^" => parts.push(Cow::Borrowed("^")),
            ";" => parts.push(Cow::Borrowed(";")),
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            _ => println!("You shouldn't be here (cpp inner_binary_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = utils::join_expr_parts(&parts);
    return result;
}

pub fn handle_parenthesized_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                result += &pointer_declarator;
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                result += &reference_declarator;
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                result += &function_declarator;
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                result += &array_declarator;
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                result += &parenthesized_declarator;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "pointer_type_declarator" if L::IS_CPP => {
                let ptd = lang_node(ctx, node, src);
                result += ptd.replacen("* ", "*", 1).as_str();
            },
            "(" => result += "(",
            ")" => result += ")",
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let raw_err = handle_error(ctx, node, src);
                let spaced = utils::normalize_inline_error_chunk(&raw_err);
                utils::append_error_token(&mut result, &spaced, node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp parenthesized_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_parenthesized_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()));
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += &raw_string_literal;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "compound_statement" => {
                let compound_statement = handle_inner_compound_statement(ctx, node, src);
                result += &compound_statement;
            },
            "comma_expression" => {
                let comma_expression = handle_comma_expression(ctx, node, src);
                result += &comma_expression;
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                if L::IS_CPP && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    if let Some((head, tail)) = compound_literal_expression.split_once("){") {
                        result += head;
                        result += ")\n\t{";
                        result += tail;
                    } else {
                        result += &compound_literal_expression;
                    }
                } else {
                    result += &compound_literal_expression;
                }
            },
            "lambda_expression" => {
                let lambda_expression = lang_node(ctx, node, src);
                result += &lambda_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                result += &assignment_expression;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                result += &conditional_expression;
            },
            "this" => result += "this",
            "true" => result += "true",
            "false" => result += "false",
            "null" => result += ctx.handle_null(node, src),
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                result += &template_function;
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                result += &template_type;
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                result += &new_expression;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                result += &error;
                if error.trim() == "typename"
                    || error.ends_with("typename")
                    || matches!(src.as_bytes().get(node.end_byte()), Some(b' ' | b'\t'))
                {
                    result += " ";
                }
            },
            "(" => result += "(",
            ")" => result += ")",
            _ => println!("You shouldn't be here (cpp parenthesized_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_pointer_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "pointer_expression" => {
                let pointer_expression = handle_inner_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "*" => result += "*",
            "this" => result += "this",
            "&" => result += "&",
            ";" => result += ";",
            "dependent_type" if L::IS_CPP => {
                let dependent_type = lang_node(ctx, node, src);
                result += &dependent_type;
            },
            "new_expression" | "template_function" if L::IS_CPP => {
                let expr = lang_node(ctx, node, src);
                result += &expr;
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                result += &compound_literal_expression;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp pointer_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_inner_pointer_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    return handle_pointer_expression(ctx, root, src);
}

pub fn handle_parameter_declaration<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                parts.push(Cow::from(pointer_declarator));
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                parts.push(Cow::from(function_declarator));
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                parts.push(Cow::from(parenthesized_declarator));
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                parts.push(Cow::from(array_declarator));
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                parts.push(Cow::from(primitive_type));
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                parts.push(Cow::from(type_qualifier));
            },
            "storage_class_specifier" => {
                let storage_class_specifier = handle_storage_class_specifier(ctx, node, src);
                parts.push(Cow::from(storage_class_specifier));
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                parts.push(Cow::from(template_type));
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                parts.push(Cow::from(struct_specifier));
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                parts.push(Cow::from(union_specifier));
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                parts.push(Cow::from(enum_specifier));
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(class_specifier));
            },
            "placeholder_type_specifier" => {
                let placeholder_type_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(placeholder_type_specifier.trim().to_string()));
            },
            "abstract_array_declarator" => {
                let abstract_array_declarator = handle_abstract_array_declarator(ctx, node, src);
                if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, abstract_array_declarator));
                } else {
                    parts.push(Cow::from(abstract_array_declarator));
                }
            },
            "abstract_pointer_declarator" => {
                let abstract_pointer_declarator = handle_abstract_pointer_declarator(ctx, node, src);
                parts.push(Cow::from(abstract_pointer_declarator));
            },
            "abstract_function_declarator" => {
                let abstract_function_declarator = handle_abstract_function_declarator(ctx, node, src);
                let attach_direct = abstract_function_declarator.starts_with('(')
                    && !abstract_function_declarator.starts_with("(*")
                    && !abstract_function_declarator.starts_with("(&")
                    && !abstract_function_declarator.starts_with("(^");
                if attach_direct && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, abstract_function_declarator));
                    }
                } else {
                    parts.push(Cow::from(abstract_function_declarator));
                }
            },
            "sized_type_specifier" => {
                let sized_type_specifier = handle_sized_type_specifier(ctx, node, src);
                parts.push(Cow::from(sized_type_specifier));
            },
            "abstract_reference_declarator" => {
                let abstract_reference_declarator = lang_node(ctx, node, src);
                parts.push(Cow::from(abstract_reference_declarator));
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                parts.push(Cow::from(reference_declarator));
            },
            "dependent_type" => {
                let dependent_type = lang_node(ctx, node, src);
                parts.push(Cow::from(dependent_type));
            },
            "alignas_qualifier" | "alignas_specifier" => {
                parts.push(Cow::from(handle_alignas_qualifier(ctx, node, src)));
            },
            "attribute_specifier" | "attribute_declaration" => {
                parts.push(Cow::Borrowed(handle_attribute(node, src)));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                parts.push(lang_node(ctx, node, src));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            _ => println!("You shouldn't be here (cpp parameter_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let mut result = parts.join(" ");
    result = utils::remove_unnecessary_spaces_owned(result);
    if root.has_error() {
        result = utils::tighten_error_member_access(result);
    }
    if L::IS_CPP {
        result = utils::remove_reference_spaces_owned(result);
    }
    return result;
}

pub fn handle_subscript_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "[" => result += "[",
            "]" => result += "]",
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "subscript_argument_list" => {
                let subscript_argument_list = lang_node(ctx, node, src);
                result += &subscript_argument_list;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                result += &conditional_expression;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" if L::IS_CPP => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "this" if L::IS_CPP => result += "this",
            _ => println!("You shouldn't be here (cpp subscript_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_field_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()));
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "template_method" => {
                let template_method = lang_node(ctx, node, src);
                result += &template_method;
            },
            "dependent_name" if L::IS_CPP => {
                let dependent_name = lang_node(ctx, node, src);
                result += &dependent_name;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "field_expression" => {
                let field_expression = handle_inner_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "destructor_name" => {
                let destructor_name = lang_node(ctx, node, src);
                result += &destructor_name;
            },
            "dependent_type" if L::IS_CPP => {
                let dependent_type = lang_node(ctx, node, src);
                result += &dependent_type;
            },
            "new_expression" | "template_function" if L::IS_CPP => {
                let expr = lang_node(ctx, node, src);
                result += &expr;
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                result += &compound_literal_expression;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            "this" => result += "this",
            "->" => result += "->",
            "." => result += ".",
            ".*" => result += ".*",
            "->*" => result += "->*",
            _ => println!("You shouldn't be here (cpp field_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_error<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let raw = root.utf8_text(src.as_bytes()).unwrap_or("");
    if root.child_count() == 0 || (!raw.contains("#if") && !raw.contains("#endif")) {
        return raw.to_string();
    }
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                parts.push(Cow::from(handle_identifier(ctx, node, src).to_string()));
            },
            "binary_expression" => {
                parts.push(Cow::from(handle_binary_expression(ctx, node, src)));
            },
            "compound_statement" => {
                parts.push(Cow::from(handle_compound_statement(ctx, node, src)));
            },
            "bitfield_clause" => {
                parts.push(Cow::from(handle_bitfield_clause(ctx, node, src)));
            },
            "parenthesized_expression" => {
                parts.push(Cow::from(handle_parenthesized_expression(ctx, node, src)));
            },
            "primitive_type" => {
                parts.push(Cow::from(handle_primitive_type(node, src).to_string()));
            },
            "#ifdef" => {
                parts.push(Cow::Borrowed("#ifdef"));
            },
            "#endif" => {
                parts.push(Cow::Borrowed("#endif"));
            },
            "type_qualifier" if !L::IS_CPP => {
                parts.push(Cow::from(handle_type_qualifier(ctx, node, src).to_string()));
            },
            "ERROR" => {
                parts.push(Cow::from(node.utf8_text(src.as_bytes()).unwrap_or("").to_string()));
            },
            "operator" => {
                parts.push(Cow::Borrowed("operator"));
            },
            "switch" => {
                parts.push(Cow::Borrowed("switch"));
            },
            "{" => parts.push(Cow::Borrowed("{")),
            "}" => parts.push(Cow::Borrowed("}")),
            ";" => parts.push(Cow::Borrowed(";")),
            "::" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("::"));
                }
            },
            ":" => parts.push(Cow::Borrowed(":")),
            "=" => parts.push(Cow::Borrowed("=")),
            "(" => parts.push(Cow::Borrowed("(")),
            ")" => parts.push(Cow::Borrowed(")")),
            "-" => parts.push(Cow::Borrowed("-")),
            ">" => parts.push(Cow::Borrowed(">")),
            "->" => parts.push(Cow::Borrowed("->")),
            "." => parts.push(Cow::Borrowed(".")),
            "?" => parts.push(Cow::Borrowed("?")),
            "," => parts.push(Cow::Borrowed(",")),
            "false" => parts.push(Cow::Borrowed("false")),
            "true" => parts.push(Cow::Borrowed("true")),
            _ => parts.push(Cow::from(node.utf8_text(src.as_bytes()).unwrap_or("").to_string())),
        }
    }
    return parts.join(" ");
}

pub fn handle_cast_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "(" => result += "(",
            ")" => result += ")",
            "null" => result += ctx.handle_null(node, src),
            "this" => result += "this",
            "true" => result += "true",
            "false" => result += "false",
            "type_descriptor" => {
                let type_descriptor = handle_type_descriptor(ctx, node, src);
                result += &type_descriptor;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                result += &conditional_expression;
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp cast_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_init_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                parts.push(Cow::from(pointer_declarator));
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                parts.push(Cow::from(function_declarator));
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                parts.push(Cow::from(parenthesized_declarator));
            },
            "structured_binding_declarator" => {
                let structured_binding_declarator = lang_node(ctx, node, src);
                parts.push(Cow::from(structured_binding_declarator));
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                parts.push(Cow::from(pointer_expression));
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                parts.push(Cow::from(reference_declarator));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(initializer_list));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, initializer_list));
                }
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(parenthesized_expression));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, parenthesized_expression));
                }
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                parts.push(Cow::from(array_declarator));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::from(raw_string_literal));
            },
            "argument_list" => {
                let argument_list = handle_argument_list(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(argument_list));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, argument_list));
                }
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "lambda_expression" => {
                let lambda_expression = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(lambda_expression));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "comma_expression" => {
                let comma_expression = handle_comma_expression(ctx, node, src);
                parts.push(Cow::from(comma_expression));
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                parts.push(Cow::from(template_function));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            "=" => parts.push(Cow::Borrowed("=")),
            "this" => parts.push(Cow::Borrowed("this")),
            "false" => parts.push(Cow::Borrowed("false")),
            "true" => parts.push(Cow::Borrowed("true")),
            "null" => parts.push(Cow::from(ctx.handle_null(node, src).to_string())),
            _ => println!("You shouldn't be here (cpp init_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join(" ");
    return result;
}

pub fn handle_type_descriptor<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                parts.push(Cow::from(primitive_type));
            },
            "abstract_pointer_declarator" => {
                let abstract_pointer_declaration = handle_abstract_pointer_declarator(ctx, node, src);
                parts.push(Cow::from(abstract_pointer_declaration));
            },
            "abstract_array_declarator" => {
                let abstract_array_declarator = handle_abstract_array_declarator(ctx, node, src);
                if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, abstract_array_declarator));
                } else {
                    parts.push(Cow::from(abstract_array_declarator));
                }
            },
            "abstract_function_declarator" => {
                let abstract_function_declarator = handle_abstract_function_declarator(ctx, node, src);
                let attach_direct = abstract_function_declarator.starts_with('(')
                    && !abstract_function_declarator.starts_with("(*")
                    && !abstract_function_declarator.starts_with("(&")
                    && !abstract_function_declarator.starts_with("(^");
                if attach_direct && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, abstract_function_declarator));
                    }
                } else {
                    parts.push(Cow::from(abstract_function_declarator));
                }
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                parts.push(Cow::from(struct_specifier.trim_end().to_string()));
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                parts.push(Cow::from(union_specifier.trim_end().to_string()));
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                parts.push(Cow::from(enum_specifier.trim_end().to_string()));
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(class_specifier.trim_end().to_string()));
            },
            "sized_type_specifier" => {
                let sized_type_specifier = handle_sized_type_specifier(ctx, node, src);
                parts.push(Cow::from(sized_type_specifier));
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                parts.push(Cow::from(template_type));
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                parts.push(Cow::from(type_qualifier));
            },
            "abstract_reference_declarator" => {
                let abstract_reference_declarator = lang_node(ctx, node, src);
                parts.push(Cow::from(abstract_reference_declarator));
            },
            "decltype" => {
                let decltype = lang_node(ctx, node, src);
                parts.push(Cow::from(decltype));
            },
            "dependent_type" => {
                let dependent_type = lang_node(ctx, node, src);
                parts.push(Cow::from(dependent_type));
            },
            "placeholder_type_specifier" => {
                let placeholder_type_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(placeholder_type_specifier.trim().to_string()));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                parts.push(lang_node(ctx, node, src));
            },
            "ERROR" if !L::IS_CPP => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            _ => println!("You shouldn't be here (cpp type_descriptor): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let mut result = parts.join(" ");
    result = utils::remove_pointer_spaces_owned(result);
    if L::IS_CPP {
        result = utils::remove_reference_spaces_owned(result);
    }
    return result;
}

fn is_collection_template_name(raw_name: &str) -> bool {
    let before_angle = raw_name.split('<').next().unwrap_or(raw_name).trim();
    let base = before_angle.rsplit("::").next().unwrap_or(before_angle).trim();
    matches!(
        base,
        "vector"
            | "array"
            | "list"
            | "forward_list"
            | "deque"
            | "set"
            | "multiset"
            | "unordered_set"
            | "unordered_multiset"
            | "map"
            | "multimap"
            | "unordered_map"
            | "unordered_multimap"
            | "initializer_list"
            | "span"
            | "valarray"
            | "flat_set"
            | "flat_multiset"
            | "flat_map"
            | "flat_multimap"
            | "small_vector"
            | "SmallVector"
            | "QVector"
            | "QList"
            | "QSet"
            | "QMap"
            | "QHash"
    )
}

fn is_known_scalar_typedef(raw_name: &str) -> bool {
    let base = raw_name.rsplit("::").next().unwrap_or(raw_name).trim();
    matches!(
        base,
        "bool"
            | "byte"
            | "size_t"
            | "ssize_t"
            | "ptrdiff_t"
            | "intptr_t"
            | "uintptr_t"
            | "intmax_t"
            | "uintmax_t"
            | "int8_t"
            | "uint8_t"
            | "int16_t"
            | "uint16_t"
            | "int32_t"
            | "uint32_t"
            | "int64_t"
            | "uint64_t"
            | "int_least8_t"
            | "uint_least8_t"
            | "int_least16_t"
            | "uint_least16_t"
            | "int_least32_t"
            | "uint_least32_t"
            | "int_least64_t"
            | "uint_least64_t"
            | "int_fast8_t"
            | "uint_fast8_t"
            | "int_fast16_t"
            | "uint_fast16_t"
            | "int_fast32_t"
            | "uint_fast32_t"
            | "int_fast64_t"
            | "uint_fast64_t"
            | "wchar_t"
            | "wint_t"
            | "char8_t"
            | "char16_t"
            | "char32_t"
            | "float_t"
            | "double_t"
            | "time_t"
            | "off_t"
            | "pid_t"
            | "uid_t"
            | "gid_t"
            | "mode_t"
    )
}

fn declarator_is_array_or_pointer_or_fn(node: Node) -> bool {
    match node.kind() {
        "array_declarator"
        | "pointer_declarator"
        | "function_declarator"
        | "abstract_array_declarator"
        | "abstract_pointer_declarator"
        | "abstract_function_declarator" => true,
        "parenthesized_declarator" | "reference_declarator" | "attributed_declarator" | "init_declarator" => {
            for ch in node.children(&mut node.walk()) {
                if matches!(ch.kind(), "=" | "initializer_list" | "argument_list") {
                    break;
                }
                if declarator_is_array_or_pointer_or_fn(ch) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn declarator_extract_ident<'a>(node: Node<'a>, src: &'a str) -> Option<&'a str> {
    match node.kind() {
        "identifier" | "field_identifier" | "type_identifier" => {
            node.utf8_text(src.as_bytes()).ok().map(str::trim)
        }
        "qualified_identifier" => node
            .utf8_text(src.as_bytes())
            .ok()
            .map(|s| s.rsplit("::").next().unwrap_or(s).trim()),
        "array_declarator"
        | "pointer_declarator"
        | "reference_declarator"
        | "parenthesized_declarator"
        | "attributed_declarator"
        | "init_declarator"
        | "function_declarator" => {
            for ch in node.children(&mut node.walk()) {
                if matches!(ch.kind(), "=" | "[" | "initializer_list" | "parameter_list" | "argument_list") {
                    break;
                }
                if let Some(id) = declarator_extract_ident(ch, src) {
                    return Some(id);
                }
            }
            None
        }
        _ => None,
    }
}

fn is_declarator_like_kind(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "field_identifier"
            | "type_identifier"
            | "array_declarator"
            | "pointer_declarator"
            | "reference_declarator"
            | "parenthesized_declarator"
            | "attributed_declarator"
            | "init_declarator"
            | "function_declarator"
    )
}

fn node_defines_collection_or_array_alias(ch: Node, target: &str, src: &str) -> bool {
    match ch.kind() {
        "type_definition" => {
            let mut has_collection_tmpl = false;
            let mut matched_target = false;
            let mut target_is_arr_or_ptr = false;
            let mut seen_type_spec = false;
            for sub in ch.children(&mut ch.walk()) {
                let g = sub.kind();
                if g == "template_type" {
                    let raw = sub.utf8_text(src.as_bytes()).unwrap_or("");
                    if is_collection_template_name(raw) {
                        has_collection_tmpl = true;
                    }
                    seen_type_spec = true;
                } else if matches!(
                    g,
                    "primitive_type"
                        | "sized_type_specifier"
                        | "struct_specifier"
                        | "union_specifier"
                        | "class_specifier"
                        | "enum_specifier"
                ) {
                    seen_type_spec = true;
                } else if g == "type_identifier" && !seen_type_spec {
                    let raw = sub.utf8_text(src.as_bytes()).unwrap_or("");
                    if is_collection_template_name(raw) || is_known_scalar_typedef(raw) {
                        has_collection_tmpl = true;
                    }
                    seen_type_spec = true;
                } else if is_declarator_like_kind(g) {
                    if declarator_extract_ident(sub, src) == Some(target) {
                        matched_target = true;
                        if declarator_is_array_or_pointer_or_fn(sub) {
                            target_is_arr_or_ptr = true;
                        }
                    }
                }
            }
            matched_target && (target_is_arr_or_ptr || has_collection_tmpl)
        }
        "alias_declaration" => {
            let mut name_matches = false;
            for sub in ch.children(&mut ch.walk()) {
                if sub.kind() == "type_identifier" {
                    if sub.utf8_text(src.as_bytes()).unwrap_or("").trim() == target {
                        name_matches = true;
                    }
                } else if name_matches && sub.kind() == "type_descriptor" {
                    let (is_custom, _) = extract_type_info_from_decl_or_literal(sub, src);
                    return !is_custom;
                }
            }
            false
        }
        _ => false,
    }
}

fn is_same_file_collection_or_array_alias(anchor: Node, alias_name: &str, src: &str) -> bool {
    let target = alias_name.rsplit("::").next().unwrap_or(alias_name).trim();
    if target.is_empty() {
        return false;
    }
    let mut cur = anchor.parent();
    while let Some(sc) = cur {
        if matches!(
            sc.kind(),
            "compound_statement" | "declaration_list" | "field_declaration_list" | "translation_unit"
        ) {
            for ch in sc.children(&mut sc.walk()) {
                if node_defines_collection_or_array_alias(ch, target, src) {
                    return true;
                }
            }
        }
        cur = sc.parent();
    }
    false
}

fn extract_type_info_from_decl_or_literal<'a>(node: Node<'a>, src: &'a str) -> (bool, Option<&'a str>) {
    let ng = node.kind();
    if ng == "type_descriptor" {
        for ch in node.children(&mut node.walk()) {
            if declarator_is_array_or_pointer_or_fn(ch) {
                return (false, None);
            }
        }
    }
    let is_compound_lit = ng == "compound_literal_expression";
    for ch in node.children(&mut node.walk()) {
        let g = ch.kind();
        if matches!(g, "init_declarator" | "=" | "initializer_list")
            || (!is_compound_lit && g == "(")
        {
            break;
        }
        match g {
            "type_descriptor" => return extract_type_info_from_decl_or_literal(ch, src),
            "template_type" => {
                let raw = ch.utf8_text(src.as_bytes()).unwrap_or("");
                let before_angle = raw.split('<').next().unwrap_or(raw).trim();
                if is_collection_template_name(before_angle) {
                    return (false, None);
                }
                let base = before_angle.rsplit("::").next().unwrap_or(before_angle).trim();
                return (true, if base.is_empty() { None } else { Some(base) });
            }
            "struct_specifier" | "union_specifier" | "class_specifier" => {
                let mut t_name = None;
                for sub in ch.children(&mut ch.walk()) {
                    if sub.kind() == "type_identifier" {
                        t_name = sub.utf8_text(src.as_bytes()).ok().map(str::trim);
                        break;
                    }
                }
                return (true, t_name);
            }
            "type_identifier" => {
                let t_name = ch.utf8_text(src.as_bytes()).unwrap_or("").trim();
                if t_name.is_empty()
                    || is_collection_template_name(t_name)
                    || is_known_scalar_typedef(t_name)
                    || is_same_file_collection_or_array_alias(node, t_name, src)
                {
                    return (false, None);
                }
                return (true, Some(t_name));
            }
            "qualified_identifier" => {
                for sub in ch.children(&mut ch.walk()) {
                    if sub.kind() == "template_type" {
                        let raw = sub.utf8_text(src.as_bytes()).unwrap_or("");
                        let before_angle = raw.split('<').next().unwrap_or(raw).trim();
                        if is_collection_template_name(before_angle) {
                            return (false, None);
                        }
                        let base = before_angle.rsplit("::").next().unwrap_or(before_angle).trim();
                        return (true, if base.is_empty() { None } else { Some(base) });
                    }
                }
                let raw = ch.utf8_text(src.as_bytes()).unwrap_or("").trim();
                let base = raw.rsplit("::").next().unwrap_or(raw).trim();
                if base.is_empty()
                    || is_collection_template_name(base)
                    || is_known_scalar_typedef(base)
                    || is_same_file_collection_or_array_alias(node, base, src)
                {
                    return (false, None);
                }
                return (true, Some(base));
            }
            "primitive_type" | "sized_type_specifier" | "enum_specifier" | "placeholder_type_specifier" => {
                return (false, None);
            }
            _ => {}
        }
    }
    (false, None)
}

fn find_record_field_list_in_node<'a>(ch: Node<'a>, target_name: &str, src: &'a str) -> Option<Node<'a>> {
    let g = ch.kind();
    if matches!(g, "struct_specifier" | "union_specifier" | "class_specifier") {
        let mut name_ok = false;
        let mut flist = None;
        for sub in ch.children(&mut ch.walk()) {
            if sub.kind() == "type_identifier"
                && sub.utf8_text(src.as_bytes()).unwrap_or("").trim() == target_name
            {
                name_ok = true;
            } else if sub.kind() == "field_declaration_list" {
                flist = Some(sub);
            }
        }
        if name_ok {
            return flist;
        }
        return None;
    }
    if g == "declaration" {
        for sub in ch.children(&mut ch.walk()) {
            if let Some(fl) = find_record_field_list_in_node(sub, target_name, src) {
                return Some(fl);
            }
        }
    } else if g == "type_definition" {
        let mut anon_flist = None;
        let mut alias_matches = false;
        for sub in ch.children(&mut ch.walk()) {
            let sg = sub.kind();
            if matches!(sg, "struct_specifier" | "union_specifier" | "class_specifier") {
                if let Some(fl) = find_record_field_list_in_node(sub, target_name, src) {
                    return Some(fl);
                }
                for s2 in sub.children(&mut sub.walk()) {
                    if s2.kind() == "field_declaration_list" {
                        anon_flist = Some(s2);
                    }
                }
            } else if sg == "type_identifier"
                && sub.utf8_text(src.as_bytes()).unwrap_or("").trim() == target_name
            {
                alias_matches = true;
            }
        }
        if alias_matches {
            return anon_flist;
        }
    } else if g == "template_declaration" {
        for sub in ch.children(&mut ch.walk()) {
            if let Some(fl) = find_record_field_list_in_node(sub, target_name, src) {
                return Some(fl);
            }
        }
    }
    None
}

fn resolve_struct_field_kind<'a>(
    anchor: Node<'a>,
    struct_name: &str,
    field_name: Option<&str>,
    positional_idx: usize,
    src: &'a str,
) -> (bool, Option<&'a str>) {
    let mut flist_opt = None;
    let mut cur = anchor.parent();
    'outer: while let Some(sc) = cur {
        if matches!(
            sc.kind(),
            "compound_statement" | "declaration_list" | "field_declaration_list" | "translation_unit"
        ) {
            for ch in sc.children(&mut sc.walk()) {
                if let Some(fl) = find_record_field_list_in_node(ch, struct_name, src) {
                    flist_opt = Some(fl);
                    break 'outer;
                }
            }
        }
        cur = sc.parent();
    }
    let Some(flist) = flist_opt else {
        return (false, None);
    };

    let mut pos_counter = 0usize;
    'fields: for fdecl in flist.children(&mut flist.walk()) {
        if fdecl.kind() != "field_declaration" {
            continue;
        }
        let mut seen_type = false;
        for sub in fdecl.children(&mut fdecl.walk()) {
            let sg = sub.kind();
            if sg == "storage_class_specifier" && sub.utf8_text(src.as_bytes()).unwrap_or("") == "static" {
                continue 'fields;
            }
            if matches!(
                sg,
                "primitive_type"
                    | "sized_type_specifier"
                    | "struct_specifier"
                    | "union_specifier"
                    | "class_specifier"
                    | "enum_specifier"
                    | "template_type"
                    | "type_identifier"
                    | "qualified_identifier"
            ) && !seen_type
            {
                seen_type = true;
                continue;
            }
            if sg == "function_declarator" {
                continue;
            }
            if matches!(sg, "=" | "initializer_list" | ";" | "bitfield_clause") {
                continue;
            }
            if is_declarator_like_kind(sg) {
                let matched = match field_name {
                    Some(target_f) => declarator_extract_ident(sub, src) == Some(target_f),
                    None => pos_counter == positional_idx,
                };
                pos_counter += 1;
                if matched {
                    if declarator_is_array_or_pointer_or_fn(sub) {
                        return (true, None);
                    }
                    let (is_custom, sub_t) = extract_type_info_from_decl_or_literal(fdecl, src);
                    return (!is_custom, sub_t);
                }
            }
        }
    }
    (false, None)
}

fn is_lhs_var_declared_as_collection(assign_node: Node, src: &str) -> bool {
    let Some(lhs) = assign_node.child(0) else {
        return false;
    };
    let target_var = match lhs.kind() {
        "identifier" | "field_identifier" => lhs.utf8_text(src.as_bytes()).unwrap_or("").trim(),
        "field_expression" => {
            let mut fid = "";
            for sub in lhs.children(&mut lhs.walk()) {
                if matches!(sub.kind(), "field_identifier" | "identifier") {
                    fid = sub.utf8_text(src.as_bytes()).unwrap_or("").trim();
                }
            }
            fid
        }
        _ => return false,
    };
    if target_var.is_empty() {
        return false;
    }

    let mut cur = assign_node.parent();
    while let Some(sc) = cur {
        let sg = sc.kind();
        if matches!(
            sg,
            "compound_statement" | "declaration_list" | "field_declaration_list" | "translation_unit"
        ) {
            for ch in sc.children(&mut sc.walk()) {
                if matches!(ch.kind(), "declaration" | "field_declaration") {
                    let mut seen_type = false;
                    for sub in ch.children(&mut ch.walk()) {
                        let sub_g = sub.kind();
                        if !seen_type
                            && matches!(
                                sub_g,
                                "primitive_type"
                                    | "sized_type_specifier"
                                    | "struct_specifier"
                                    | "union_specifier"
                                    | "class_specifier"
                                    | "enum_specifier"
                                    | "template_type"
                                    | "type_identifier"
                                    | "qualified_identifier"
                                    | "placeholder_type_specifier"
                            )
                        {
                            seen_type = true;
                            continue;
                        }
                        if is_declarator_like_kind(sub_g)
                            && declarator_extract_ident(sub, src) == Some(target_var)
                        {
                            if declarator_is_array_or_pointer_or_fn(sub) {
                                return true;
                            }
                            let (is_custom, _) = extract_type_info_from_decl_or_literal(ch, src);
                            return !is_custom;
                        }
                    }
                }
            }
        } else if sg == "function_definition" {
            for ch in sc.children(&mut sc.walk()) {
                if ch.kind() == "function_declarator" {
                    for sub in ch.children(&mut ch.walk()) {
                        if sub.kind() == "parameter_list" {
                            for p in sub.children(&mut sub.walk()) {
                                if p.kind() == "parameter_declaration" {
                                    let mut seen_type = false;
                                    for ps in p.children(&mut p.walk()) {
                                        let pg = ps.kind();
                                        if !seen_type
                                            && matches!(
                                                pg,
                                                "primitive_type"
                                                    | "sized_type_specifier"
                                                    | "struct_specifier"
                                                    | "union_specifier"
                                                    | "class_specifier"
                                                    | "enum_specifier"
                                                    | "template_type"
                                                    | "type_identifier"
                                                    | "qualified_identifier"
                                            )
                                        {
                                            seen_type = true;
                                            continue;
                                        }
                                        if is_declarator_like_kind(pg)
                                            && declarator_extract_ident(ps, src) == Some(target_var)
                                        {
                                            let (is_custom, _) = extract_type_info_from_decl_or_literal(p, src);
                                            return !is_custom;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        cur = sc.parent();
    }
    false
}

fn should_split_struct_initializer_fields<'a, L: AstLang>(
    root: Node<'a>,
    src: &'a str,
) -> (bool, Option<&'a str>) {
    let mut item_count = 0usize;
    let mut has_subscript_designator = false;
    let mut has_field_designator = false;

    for ch in root.children(&mut root.walk()) {
        let g = ch.kind();
        if matches!(g, "{" | "}" | "," | "comment") {
            continue;
        }
        item_count += 1;
        if g == "initializer_pair" {
            for sub in ch.children(&mut ch.walk()) {
                match sub.kind() {
                    "subscript_designator" => has_subscript_designator = true,
                    "field_designator" | ":" => has_field_designator = true,
                    _ => {}
                }
            }
        }
    }

    if has_subscript_designator || item_count < 2 {
        return (false, None);
    }

    let Some(parent) = root.parent() else {
        return (false, None);
    };

    match parent.kind() {
        "init_declarator" => {
            if let Some(first_decl) = parent.child(0) {
                if declarator_is_array_or_pointer_or_fn(first_decl) {
                    return (false, None);
                }
            }
            let Some(decl) = parent.parent() else {
                return (false, None);
            };
            extract_type_info_from_decl_or_literal(decl, src)
        }
        "field_declaration" => {
            let mut seen_type = false;
            for ch in parent.children(&mut parent.walk()) {
                let g = ch.kind();
                if matches!(g, "=" | "initializer_list") {
                    break;
                }
                if !seen_type
                    && matches!(
                        g,
                        "primitive_type"
                            | "sized_type_specifier"
                            | "struct_specifier"
                            | "union_specifier"
                            | "class_specifier"
                            | "enum_specifier"
                            | "template_type"
                            | "type_identifier"
                            | "qualified_identifier"
                            | "placeholder_type_specifier"
                    )
                {
                    seen_type = true;
                    continue;
                }
                if declarator_is_array_or_pointer_or_fn(ch) {
                    return (false, None);
                }
            }
            extract_type_info_from_decl_or_literal(parent, src)
        }
        "compound_literal_expression" => {
            let (is_custom, t_name) = extract_type_info_from_decl_or_literal(parent, src);
            if !is_custom {
                return (false, None);
            }
            let Some(gp) = parent.parent() else {
                return (false, None);
            };
            match gp.kind() {
                "init_declarator" => {
                    if let Some(first_decl) = gp.child(0) {
                        if declarator_is_array_or_pointer_or_fn(first_decl) {
                            return (false, None);
                        }
                    }
                    (true, t_name)
                }
                "field_declaration" => {
                    for ch in gp.children(&mut gp.walk()) {
                        if matches!(ch.kind(), "=" | "compound_literal_expression") {
                            break;
                        }
                        if declarator_is_array_or_pointer_or_fn(ch) {
                            return (false, None);
                        }
                    }
                    (true, t_name)
                }
                "assignment_expression" => {
                    if parent.prev_sibling().is_some() {
                        (true, t_name)
                    } else {
                        (false, None)
                    }
                }
                "initializer_pair" => {
                    if let Some(outer_list) = gp.parent() {
                        if outer_list.kind() == "initializer_list" {
                            let (outer_splits, _) = should_split_struct_initializer_fields::<L>(outer_list, src);
                            if outer_splits {
                                return (true, t_name);
                            }
                        }
                    }
                    (false, None)
                }
                "initializer_list" => {
                    let (outer_splits, _) = should_split_struct_initializer_fields::<L>(gp, src);
                    if outer_splits {
                        (true, t_name)
                    } else {
                        (false, None)
                    }
                }
                _ => (false, None),
            }
        }
        "assignment_expression" => {
            if root.prev_sibling().is_none() {
                return (false, None);
            }
            if has_field_designator {
                return (true, None);
            }
            if is_lhs_var_declared_as_collection(parent, src) {
                return (false, None);
            }
            (true, None)
        }
        "initializer_pair" => {
            let mut field_name: Option<&str> = None;
            for ch in parent.children(&mut parent.walk()) {
                match ch.kind() {
                    "subscript_designator" => return (false, None),
                    "field_designator" => {
                        for sub in ch.children(&mut ch.walk()) {
                            if matches!(sub.kind(), "field_identifier" | "identifier") {
                                field_name = sub.utf8_text(src.as_bytes()).ok().map(str::trim);
                            }
                        }
                    }
                    "identifier" if field_name.is_none() && ch.next_sibling().map(|n| n.kind()) == Some(":") => {
                        field_name = ch.utf8_text(src.as_bytes()).ok().map(str::trim);
                    }
                    _ => {}
                }
            }
            let Some(outer_list) = parent.parent() else {
                return (false, None);
            };
            if outer_list.kind() != "initializer_list" {
                return (false, None);
            }
            let (outer_splits, outer_type) = should_split_struct_initializer_fields::<L>(outer_list, src);
            if !outer_splits {
                return (false, None);
            }
            if has_field_designator {
                let sub_t = outer_type.and_then(|s_name| resolve_struct_field_kind(outer_list, s_name, field_name, 0, src).1);
                return (true, sub_t);
            }
            if let Some(s_name) = outer_type {
                let (is_coll_field, sub_t) = resolve_struct_field_kind(outer_list, s_name, field_name, 0, src);
                if is_coll_field {
                    return (false, None);
                }
                return (true, sub_t);
            }
            (true, None)
        }
        "initializer_list" => {
            let (outer_splits, outer_type) = should_split_struct_initializer_fields::<L>(parent, src);
            if !outer_splits {
                return (false, None);
            }
            let mut pos_idx = 0usize;
            for sib in parent.children(&mut parent.walk()) {
                if sib.id() == root.id() {
                    break;
                }
                if !matches!(sib.grammar_name(), "{" | "}" | "," | "comment") {
                    pos_idx += 1;
                }
            }
            if has_field_designator {
                let sub_t = outer_type.and_then(|s_name| resolve_struct_field_kind(parent, s_name, None, pos_idx, src).1);
                return (true, sub_t);
            }
            if let Some(s_name) = outer_type {
                let (is_coll_field, sub_t) = resolve_struct_field_kind(parent, s_name, None, pos_idx, src);
                if is_coll_field {
                    return (false, None);
                }
                return (true, sub_t);
            }
            (true, None)
        }
        _ => (false, None),
    }
}

fn has_same_line_trailing_comment_next(node: Node, src: &str) -> bool {
    let Some(next) = node.next_sibling() else {
        return false;
    };
    if next.grammar_name() != "comment" {
        return false;
    }
    let start = node.end_byte().min(src.len());
    let end = next.start_byte().min(src.len());
    if start > end || src[start..end].contains('\n') {
        return false;
    }
    !utils::has_code_after_on_line(next.end_byte(), src)
}

pub fn handle_initializer_list<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let (split_fields, _) = should_split_struct_initializer_fields::<L>(root, src);
    if root.has_error() {
        let raw = root.utf8_text(src.as_bytes()).unwrap_or("");
        if utils::has_embedded_preproc_directive(raw) {
            return utils::format_preproc_initializer_list_mode(raw, split_fields);
        }
    }
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()) + if split_fields { 32 } else { 4 });
    let mut has_newline = split_fields;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if split_fields && result.ends_with("\n\t") && !comment.contains('\n') && utils::has_code_after_on_line(node.end_byte(), src) {
                    let clean_trim = comment
                        .trim_start_matches(utils::COMMENT_OFFSET_SENTINEL)
                        .trim_start_matches(utils::COMMENT_COL0_SENTINEL)
                        .trim_start();
                    if !clean_trim.starts_with("//") {
                        result += clean_trim;
                        result.push(' ');
                    } else {
                        utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
                    }
                } else {
                    utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
                }
                has_newline = has_newline || result.contains('\n');
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                if initializer_list.contains('\n') {
                    has_newline = true;
                }
                result += &initializer_list;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                result += &conditional_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "initializer_pair" => {
                let initializer_pair = handle_initializer_pair(ctx, node, src);
                result += &initializer_pair;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                if L::IS_CPP && has_newline && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    if let Some((head, tail)) = compound_literal_expression.split_once("){") {
                        result += head;
                        result += ")\n\t{";
                        result += tail;
                    } else {
                        result += &compound_literal_expression;
                    }
                } else {
                    if compound_literal_expression.contains('\n') {
                        has_newline = true;
                    }
                    result += &compound_literal_expression;
                }
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                if concatenated_string.contains('\n') {
                    has_newline = true;
                }
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                if raw_string_literal.contains('\n') {
                    has_newline = true;
                }
                result += &raw_string_literal;
            },
            "template_function" => {
                let template_function = lang_node(ctx, node, src);
                result += &template_function;
            },
            "lambda_expression" => {
                let lambda_expression = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                if lambda_expression.contains('\n') {
                    has_newline = true;
                }
                result += lambda_expression.trim_start();
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                result += &new_expression;
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                result += &assignment_expression;
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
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
                    has_newline = true;
                } else if trimmed == ")" && has_newline && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    result.push_str(")\n\t");
                    has_newline = true;
                } else {
                    if error.contains('\n') {
                        has_newline = true;
                    }
                    result += &error;
                }
            },
            "null" => result += ctx.handle_null(node, src),
            "true" => result += "true",
            "false" => result += "false",
            "this" => result += "this",
            "{" => {
                result += "{";
                if split_fields && !has_same_line_trailing_comment_next(node, src) {
                    result += "\n\t";
                }
            },
            "}" => {
                if has_newline {
                    while result.ends_with(' ') || result.ends_with('\t') {
                        result.pop();
                    }
                    if !result.ends_with('\n') {
                        result.push('\n');
                    }
                }
                result += "}";
            },
            "," => {
                if split_fields {
                    let is_trailing_comma = node
                        .next_sibling()
                        .map(|n| n.grammar_name() == "}")
                        .unwrap_or(false);
                    if is_trailing_comma || has_same_line_trailing_comment_next(node, src) {
                        result += ",";
                    } else {
                        result += ",\n\t";
                    }
                } else {
                    result += ", ";
                }
            },
            _ => println!("You shouldn't be here (cpp initializer_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_sizeof_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "sizeof" => result += "sizeof",
            "..." => result += "...",
            "(" => result += "(",
            ")" => result += ")",
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "type_descriptor" => {
                let type_descriptor = handle_type_descriptor(ctx, node, src);
                result += &type_descriptor;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                let _ = write!(result, " {}", field_expression);
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                let _ = write!(result, " {}", subscript_expression);
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                let _ = write!(result, " {}", pointer_expression);
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                let _ = write!(result, " {}", unary_expression);
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                let _ = write!(result, " {}", call_expression);
            },
            "string_literal" if !L::IS_CPP => {
                let string_literal = handle_string_literal(ctx, node, src);
                let _ = write!(result, " {}", string_literal);
            },
            _ => println!("You shouldn't be here (cpp sizeof_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if L::IS_CPP {
        result = result.replace("( ", "(");
    }
    return result;
}

pub fn handle_type_qualifier<'a, L: AstLang>(ctx: &L, root: Node, src: &'a str) -> &'a str {
    let mut result = "";
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "const" => result = "const",
            "constexpr" => result = "constexpr",
            "consteval" => result = "consteval",
            "constinit" => result = "constinit",
            "volatile" => result = "volatile",
            "mutable" => result = "mutable",
            "restrict" => result = "restrict",
            "__restrict" => result = "__restrict",
            "__restrict__" => result = "__restrict__",
            "_Atomic" if !L::IS_CPP => result = "_Atomic",
            _ => println!("You shouldn't be here (cpp type_qualifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if result.is_empty() {
        return root.utf8_text(src.as_bytes()).unwrap_or("");
    }
    result
}

pub fn handle_abstract_pointer_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "abstract_pointer_declarator" => {
                let inner = handle_abstract_pointer_declarator(ctx, node, src);
                result += &inner;
            },
            "abstract_reference_declarator" => {
                let inner = lang_node(ctx, node, src);
                result += &inner;
            },
            "abstract_function_declarator" => {
                let inner = handle_abstract_function_declarator(ctx, node, src);
                result += &inner;
            },
            "abstract_array_declarator" => {
                let inner = handle_abstract_array_declarator(ctx, node, src);
                result += &inner;
            },
            "abstract_parenthesized_declarator" => {
                let inner = handle_abstract_parenthesized_declarator(ctx, node, src);
                result += &inner;
            },
            "ms_pointer_modifier" => {
                let modifier = node.utf8_text(src.as_bytes()).unwrap_or("").trim();
                let _ = write!(result, " {}", modifier);
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                let _ = write!(result, " {}", type_qualifier);
            },
            "*" => result += "*",
            _ => println!("You shouldn't be here (cpp abstract_pointer_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_conditional_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                parts.push(Cow::from(unary_expression));
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                parts.push(Cow::from(pointer_expression));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                parts.push(Cow::from(conditional_expression));
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                parts.push(Cow::from(assignment_expression));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                parts.push(Cow::from(update_expression));
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                if !L::IS_CPP || parts.last().map(|s| s == "=" || s == "return" || s == "?" || s == ":").unwrap_or(false) || parts.is_empty() {
                    parts.push(Cow::from(initializer_list));
                } else if let Some(last) = parts.last_mut() {
                    *last = Cow::Owned(format!("{}{}", last, initializer_list));
                }
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                parts.push(Cow::from(compound_literal_expression));
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                parts.push(Cow::from(new_expression));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                parts.push(Cow::from(concatenated_string));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::from(raw_string_literal));
            },
            "null" => parts.push(Cow::from(ctx.handle_null(node, src).to_string())),
            "this" => parts.push(Cow::Borrowed("this")),
            "true" => parts.push(Cow::Borrowed("true")),
            "false" => parts.push(Cow::Borrowed("false")),
            ":" => parts.push(Cow::Borrowed(":")),
            "?" => parts.push(Cow::Borrowed("?")),
            _ => println!("You shouldn't be here (cpp conditional_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join(" ");
    return result;
}

pub fn handle_unary_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                if L::IS_CPP && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    if let Some((head, tail)) = compound_literal_expression.split_once("){") {
                        result += head;
                        result += ")\n\t{";
                        result += tail;
                    } else {
                        result += &compound_literal_expression;
                    }
                } else {
                    result += &compound_literal_expression;
                }
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                result += &assignment_expression;
            },
            "preproc_defined" => {
                let preproc_defined = handle_preproc_defined(ctx, node, src);
                result += &preproc_defined;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                result += &char_literal;
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                result += &error;
                if error.trim() == "typename"
                    || error.ends_with("typename")
                    || matches!(src.as_bytes().get(node.end_byte()), Some(b' ' | b'\t'))
                {
                    result += " ";
                }
            },
            "true" => result += "true",
            "false" => result += "false",
            "this" => result += "this",
            "!" => result += "!",
            "~" => result += "~",
            "-" => result += "-",
            "+" => result += "+",
            _ => println!("You shouldn't be here (cpp unary_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_array_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                parts.push(Cow::from(number_literal));
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                parts.push(Cow::from(char_literal));
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                parts.push(Cow::from(qualified_identifier));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                parts.push(Cow::from(cast_expression));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                parts.push(Cow::from(sizeof_expression));
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                parts.push(Cow::from(offsetof_expression));
            },
            "alignof_expression" => {
                parts.push(Cow::from(handle_alignof_expression(ctx, node, src)));
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                parts.push(Cow::from(parenthesized_expression));
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                parts.push(Cow::from(field_expression));
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                parts.push(Cow::from(subscript_expression));
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                parts.push(Cow::from(pointer_declarator));
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                parts.push(Cow::from(parenthesized_declarator));
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                parts.push(Cow::from(array_declarator));
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            "type_qualifier" if !L::IS_CPP => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                parts.push(Cow::from(type_qualifier));
            },
            "static" if !L::IS_CPP => parts.push(Cow::Borrowed("static")),
            "*" if !L::IS_CPP => parts.push(Cow::Borrowed("*")),
            "[" => parts.push(Cow::Borrowed("[")),
            "]" => parts.push(Cow::Borrowed("]")),
            _ => println!("You shouldn't be here (cpp array_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let mut result = String::new();
    for p in parts {
        if p.is_empty() {
            continue;
        }
        if let (Some(prev), Some(next)) = (result.chars().last(), p.chars().next()) {
            let prev_word = prev.is_ascii_alphanumeric() || prev == '_' || prev == '>';
            let next_word = next.is_ascii_alphanumeric() || next == '_';
            if prev_word && next_word {
                result.push(' ');
            }
        }
        result.push_str(&p);
    }
    return result;
}

pub fn handle_string_literal<'a, L: AstLang>(ctx: &L, root: Node, src: &'a str) -> Cow<'a, str> {
    if !root.has_error() {
        return Cow::Borrowed(root.utf8_text(src.as_bytes()).unwrap_or(""));
    }
    let mut out = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()));
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "string_content" | "escape_sequence" | "\"" | "L\"" | "u\"" | "U\"" | "u8\"" => {
                out.push_str(node.utf8_text(src.as_bytes()).unwrap_or(""));
            },
            "ERROR" => {
                out.push_str(&handle_error(ctx, node, src));
            },
            _ => println!("You shouldn't be here (cpp string_literal): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    Cow::Owned(out)
}

pub fn handle_concatenated_string<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                parts.push(Cow::from(string_literal));
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                parts.push(Cow::Borrowed(raw_string_literal));
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::Borrowed(identifier));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                parts.push(Cow::from(call_expression));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            _ => println!("You shouldn't be here (cpp concatenated_string): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join(" ");
    return result;
}

pub fn handle_labeled_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let same_line = root.start_position().row == root.end_position().row;
    let has_case = labeled_statement_has_case(root);
    let sep = if same_line { " " } else if L::IS_CPP { "\t" } else { "\n\t" };
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                if same_line && expression_statement.trim() == ";" {
                    result += ";";
                } else {
                    let _ = write!(result, "{}{}", sep, expression_statement);
                }
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, return_statement);
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, if_statement);
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, switch_statement);
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, while_statement);
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, for_statement);
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                let _ = write!(result, "{}{}", sep, for_range_loop);
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, do_statement);
            },
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                let _ = write!(result, "{}{}", sep, goto_statement);
            },
            "declaration" => {
                let declaration = handle_declaration(ctx, node, src);
                let _ = write!(result, "{}{}", sep, declaration);
            },
            "compound_statement" => {
                let compound_statement = handle_inner_compound_statement(ctx, node, src);
                let after_error = node
                    .prev_sibling()
                    .map(|p| p.grammar_name() == "ERROR")
                    .unwrap_or(false);
                if after_error {
                    let _ = write!(result, " {}", compound_statement);
                } else {
                    let _ = write!(result, "{}{}", sep, compound_statement);
                }
            },
            "function_definition" => {
                let function_definition = handle_block_function_definition(ctx, node, src);
                let _ = write!(result, "{}{}", sep, function_definition);
            },
            "case_statement" => {
                let mut case_statement = handle_case_statement(ctx, node, src);
                case_statement = utils::remove_blank_lines(case_statement.split("\n").collect::<Vec<&str>>());
                if same_line {
                    let _ = write!(result, " {}", case_statement.trim_start());
                } else if result.ends_with('\n') {
                    result += &case_statement;
                } else {
                    let _ = write!(result, "\n{}", case_statement);
                }
            },
            "labeled_statement" => {
                let labeled_statement = handle_labeled_statement(ctx, node, src);
                if same_line {
                    let _ = write!(result, " {}", labeled_statement.trim_start());
                } else if has_case {
                    if result.ends_with('\n') {
                        result += &labeled_statement;
                    } else {
                        let _ = write!(result, "\n{}", labeled_statement);
                    }
                } else if !L::IS_CPP {
                    let _ = write!(result, "{}{}", sep, labeled_statement);
                } else {
                    let _ = write!(result, "\n{}", labeled_statement);
                }
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if L::IS_CPP {
                    utils::append_comment_to_result(&mut result, &comment, node.start_byte(), src, "\t", "\n", true);
                } else {
                    utils::append_comment_to_result(&mut result, &comment, node.start_byte(), src, "\n\t", "", false);
                }
            },
            "break_statement" => { let _ = write!(result, "{}break;", sep); },
            "continue_statement" => { let _ = write!(result, "{}continue;", sep); },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let _ = write!(result, "{}{}", sep, error);
            },
            ":" => {
                if !L::IS_CPP || same_line {
                    result += ":";
                } else {
                    result += ":\n";
                }
            },
            ";" => result += ";",
            _ => println!("You shouldn't be here (cpp labeled_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if L::IS_CPP && !has_case {
        result = utils::add_all_leading_tabs(&result);
    }
    return result;
}

pub fn handle_for_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut vec = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    let mut reached_header_end = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "compound_statement" => {
                let compound_statement = handle_compound_statement(ctx, node, src);
                vec.push(Cow::from(compound_statement));
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                vec.push(Cow::from(if_statement));
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                vec.push(Cow::from(while_statement));
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                vec.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                vec.push(Cow::from(for_range_loop));
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                vec.push(Cow::from(do_statement));
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                vec.push(Cow::from(switch_statement));
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                vec.push(Cow::from(return_statement));
            },
            "break_statement" => vec.push(Cow::Borrowed("break;")),
            "continue_statement" => vec.push(Cow::Borrowed("continue;")),
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                vec.push(Cow::from(goto_statement));
            },
            "attributed_statement" => {
                let attributed_statement = handle_attributed_statement(ctx, node, src);
                vec.push(Cow::from(attributed_statement));
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                if !reached_header_end { temp += &update_expression; }
                else { vec.push(Cow::from(update_expression)); }
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                if !reached_header_end { temp += &assignment_expression; }
                else { vec.push(Cow::from(assignment_expression)); }
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                if !reached_header_end { temp += &binary_expression; }
                else { vec.push(Cow::from(binary_expression)); }
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                if !reached_header_end { temp += &call_expression; }
                else { vec.push(Cow::from(call_expression)); }
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                if !reached_header_end { temp += &unary_expression; }
                else { vec.push(Cow::from(unary_expression)); }
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                if !reached_header_end { temp += &parenthesized_expression; }
                else { vec.push(Cow::from(parenthesized_expression)); }
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                if !reached_header_end { temp += &field_expression; }
                else { vec.push(Cow::from(field_expression)); }
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                if !reached_header_end { temp += &subscript_expression; }
                else { vec.push(Cow::from(subscript_expression)); }
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                if !reached_header_end { temp += &identifier; }
                else { vec.push(Cow::from(identifier)); }
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                if !reached_header_end { temp += &qualified_identifier; }
                else { vec.push(Cow::from(qualified_identifier)); }
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                if !reached_header_end { temp += &number_literal; }
                else { vec.push(Cow::from(number_literal)); }
            },
            "pointer_expression" => {
                let mut pointer_expression = handle_pointer_expression(ctx, node, src);
                if !L::IS_CPP {
                    pointer_expression = utils::remove_dereference_spaces(&pointer_expression);
                    temp += &pointer_expression;
                } else if !reached_header_end {
                    temp += &pointer_expression;
                } else {
                    vec.push(Cow::from(pointer_expression));
                }
            },
            "comma_expression" => {
                let comma_expression = handle_comma_expression(ctx, node, src);
                if !L::IS_CPP || !reached_header_end {
                    temp += &comma_expression;
                } else {
                    vec.push(Cow::from(comma_expression));
                }
            },
            "declaration" => {
                let declaration = handle_declaration(ctx, node, src);
                if !reached_header_end { let _ = write!(temp, "{} ", declaration); }
                else { vec.push(Cow::from(declaration)); }
            },
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                vec.push(Cow::from(expression_statement));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !reached_header_end {
                    utils::append_expr_comment(&mut temp, &comment, node.start_byte(), node.end_byte(), src);
                } else {
                    utils::push_expr_comment(&mut vec, &comment, node.start_byte(), node.end_byte(), src);
                }
            },
            "true" => temp += "true",
            "false" => temp += "false",
            ";" => {
                if !reached_header_end {
                    let next_is_empty_clause = node
                        .next_sibling()
                        .map(|nxt| matches!(nxt.grammar_name(), ";" | ")"))
                        .unwrap_or(false);
                    if next_is_empty_clause {
                        temp += ";";
                    } else {
                        temp += "; ";
                    }
                } else {
                    vec.push(Cow::Borrowed(";"));
                }
            },
            "(" => temp += "(",
            ")" => {
                reached_header_end = true;
                temp.truncate(temp.trim_end().len());
                temp += ")";
                vec.push(Cow::from(temp));
                temp = "".to_string();
            },
            "for" => temp += "for ",
            _ => println!("You shouldn't be here (cpp for_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if vec.len() >= 2 {
        let mut last_body_kind = "";
        let mut mid_comments = Vec::<(String, usize, usize)>::new();
        let mut after_paren = false;
        for node in root.children(&mut root.walk()) {
            if node.grammar_name() == ")" {
                after_paren = true;
                continue;
            }
            if !after_paren {
                continue;
            }
            if node.grammar_name() == "comment" {
                if last_body_kind.is_empty() {
                    mid_comments.push((handle_comment(ctx, node, src), node.start_byte(), node.end_byte()));
                }
            } else {
                last_body_kind = node.grammar_name();
            }
        }
        if let Some(body_str) = vec.last().map(|s| s.as_ref().to_string()) {
            if !last_body_kind.is_empty() && last_body_kind != "compound_statement" {
                return format_control_flow_body(&vec[0], &mid_comments, last_body_kind, &body_str, false, src);
            }
        }
    }
    let result = vec.join(" ");
    return result;
}

pub fn handle_struct_specifier<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                let _ = write!(result, " {}", template_type);
            },
            "virtual_specifier" => {
                let virtual_specifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", virtual_specifier);
            },
            "base_class_clause" => {
                let base_class_clause = lang_node(ctx, node, src);
                let _ = write!(result, " {}", base_class_clause);
            },
            "attribute_specifier" | "attribute_declaration" => {
                let attribute = handle_attribute(node, src);
                let _ = write!(result, " {}", attribute);
            },
            "alignas_qualifier" | "alignas_specifier" => {
                let alignas = handle_alignas_qualifier(ctx, node, src);
                let _ = write!(result, " {}", alignas);
            },
            "field_declaration_list" => {
                let field_declaration_list = handle_field_declaration_list(ctx, node, src);
                if result.contains("\n") {
                    result += &field_declaration_list;
                }
                else {
                    result.truncate(result.trim_end().len());
                    let _ = write!(result, "\n{}", field_declaration_list);
                }
            },
            "struct" => result += "struct",
            _ => println!("You shouldn't be here (cpp struct_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_type_definition<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                let _ = write!(result, " {}", template_type);
            },
            "typedef" => {
                if L::IS_CPP { result += "typedef"; } else { result += "typedef "; }
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                if L::IS_CPP { let _ = write!(result, " {}", primitive_type); } else { result += primitive_type; }
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                if L::IS_CPP { let _ = write!(result, " {}", type_qualifier); } else { let _ = write!(result, "{} ", type_qualifier); }
            },
            "sized_type_specifier" => {
                let sized_type_specifier = handle_sized_type_specifier(ctx, node, src);
                if L::IS_CPP { let _ = write!(result, " {}", sized_type_specifier); } else { result += &sized_type_specifier; }
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                let _ = write!(result, " {}", function_declarator);
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                let _ = write!(result, " {}", parenthesized_declarator);
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                let _ = write!(result, " {}", array_declarator);
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                if L::IS_CPP { let _ = write!(result, " {}", struct_specifier); } else { result += &struct_specifier; }
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                if L::IS_CPP { let _ = write!(result, " {}", union_specifier); } else { result += &union_specifier; }
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", class_specifier);
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                result.truncate(result.trim_end().len());
                result += &pointer_declarator;
            },
            "pointer_type_declarator" => {
                let pointer_type_declarator = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                result += &pointer_type_declarator;
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                if !L::IS_CPP {
                    result.truncate(result.trim_end().len());
                }
                let _ = write!(result, " {}", enum_specifier.trim_end());
            },
            "dependent_type" => {
                let dependent_type = lang_node(ctx, node, src);
                let _ = write!(result, " {}", dependent_type);
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                let _ = write!(result, " {}", reference_declarator);
            },
            ";" => result += ";",
            "," => result += ", ",
            _ => println!("You shouldn't be here (cpp type_definition): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_field_declaration_list<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut pending_incomplete_decl = false;
    let mut skip_until_byte: usize = 0;
    for node in root.children(&mut root.walk()) {
        if node.start_byte() < skip_until_byte {
            continue;
        }
        match node.grammar_name() {
            "field_declaration" => {
                let missing_semi = node_has_missing_semicolon(node);
                let mut field_declaration = handle_field_declaration(ctx, node, src);
                if !L::IS_CPP && field_declaration.contains("*") {
                    field_declaration = utils::remove_pointer_spaces(&field_declaration);
                }
                if pending_incomplete_decl {
                    utils::merge_incomplete_decl_into_parts(&mut parts, &field_declaration);
                } else {
                    parts.push(Cow::from(utils::add_all_leading_tabs(&field_declaration)));
                }
                pending_incomplete_decl = missing_semi;
            },
            "declaration" => {
                let missing_semi = node_has_missing_semicolon(node);
                let declaration = handle_declaration(ctx, node, src);
                if pending_incomplete_decl {
                    utils::merge_incomplete_decl_into_parts(&mut parts, &declaration);
                } else {
                    parts.push(Cow::from(utils::add_all_leading_tabs(&declaration)));
                }
                pending_incomplete_decl = missing_semi;
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                if pending_incomplete_decl {
                    utils::merge_incomplete_decl_into_parts(&mut parts, &error);
                    if error.trim_end().ends_with(';') {
                        pending_incomplete_decl = false;
                    }
                } else {
                    parts.push(Cow::from(utils::add_all_leading_tabs(&error)));
                }
            },
            "template_declaration" => {
                pending_incomplete_decl = false;
                let template_declaration = utils::add_all_leading_tabs(&lang_node(ctx, node, src));
                parts.push(Cow::from(template_declaration));
            },
            "friend_declaration" => {
                pending_incomplete_decl = false;
                let friend_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", friend_declaration)));
            },
            "alias_declaration" => {
                pending_incomplete_decl = false;
                let alias_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", alias_declaration)));
            },
            "using_declaration" => {
                pending_incomplete_decl = false;
                let using_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", using_declaration)));
            },
            "static_assert_declaration" => {
                pending_incomplete_decl = false;
                let static_assert_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", static_assert_declaration)));
            },
            "struct_specifier" => {
                pending_incomplete_decl = false;
                let mut struct_specifier = handle_struct_specifier(ctx, node, src);
                struct_specifier = format!("{};", struct_specifier.trim_end());
                struct_specifier = utils::add_all_leading_tabs(&struct_specifier);
                parts.push(Cow::from(struct_specifier));
            },
            "union_specifier" => {
                pending_incomplete_decl = false;
                let mut union_specifier = handle_union_specifier(ctx, node, src);
                union_specifier = format!("{};", union_specifier.trim_end());
                union_specifier = utils::add_all_leading_tabs(&union_specifier);
                parts.push(Cow::from(union_specifier));
            },
            "enum_specifier" => {
                pending_incomplete_decl = false;
                let mut enum_specifier = handle_enum_specifier(ctx, node, src);
                enum_specifier = format!("{};", enum_specifier.trim_end());
                enum_specifier = utils::add_all_leading_tabs(&enum_specifier);
                parts.push(Cow::from(enum_specifier));
            },
            "class_specifier" => {
                pending_incomplete_decl = false;
                let class_specifier = format!("{};", lang_node(ctx, node, src).trim_end());
                let class_specifier = utils::add_all_leading_tabs(&class_specifier);
                parts.push(Cow::from(class_specifier));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, true);
            },
            "access_specifier" => {
                pending_incomplete_decl = false;
                let access_specifier = lang_node(ctx, node, src);
                if parts.len() > 1 {
                    parts.push(Cow::from(format!("\n{}", access_specifier)));
                } else {
                    parts.push(Cow::from(access_specifier));
                }
            },
            "type_definition" => {
                pending_incomplete_decl = false;
                let type_definition = handle_type_definition(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", type_definition)));
            },
            "preproc_ifdef" => {
                pending_incomplete_decl = false;
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                parts.push(Cow::from(preproc_ifdef));
            },
            "preproc_if" => {
                pending_incomplete_decl = false;
                let preproc_if = handle_preproc_if(ctx, node, src);
                parts.push(Cow::from(preproc_if));
            },
            "preproc_def" => {
                pending_incomplete_decl = false;
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_def));
            },
            "preproc_function_def" => {
                pending_incomplete_decl = false;
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_function_def));
            },
            "preproc_call" => {
                pending_incomplete_decl = false;
                let preproc_call = handle_preproc_call(ctx, node, src);
                parts.push(Cow::from(preproc_call));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                pending_incomplete_decl = false;
                let macro_type_specifier = lang_node(ctx, node, src);
                let has_semi = node
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    parts.push(Cow::from(format!("\t{};", macro_type_specifier)));
                } else {
                    parts.push(Cow::from(format!("\t{}", macro_type_specifier)));
                }
            },
            "function_definition" => {
                pending_incomplete_decl = false;
                let mut function_definition = handle_function_definition(ctx, node, src);
                function_definition = utils::add_all_leading_tabs(&function_definition);
                if function_definition.trim_end().ends_with(';') {
                    parts.push(Cow::from(function_definition));
                } else {
                    parts.push(Cow::from(format!("{}\n", function_definition)));
                }
            },
            "{" => {
                pending_incomplete_decl = false;
                parts.push(Cow::Borrowed("{"));
            },
            "}" => {
                pending_incomplete_decl = false;
                if L::IS_CPP {
                    if let Some(last) = parts.last_mut() {
                        if last.ends_with('\n') {
                            last.to_mut().pop();
                        }
                    }
                }
                parts.push(Cow::Borrowed("}"));
            },
            ":" => (),
            ";" => {
                if pending_incomplete_decl && !node.is_missing() {
                    if let Some(last) = parts.last_mut() {
                        last.to_mut().push(';');
                    }
                    pending_incomplete_decl = false;
                }
            },
            _ => println!("You shouldn't be here (cpp field_declaration_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_field_declaration<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, "{} ", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", qualified_identifier);
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                let _ = write!(result, "{} ", primitive_type);
            },
            "sized_type_specifier" => {
                let sized_type_specifier = handle_sized_type_specifier(ctx, node, src);
                let _ = write!(result, "{} ", sized_type_specifier);
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", template_type);
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                let _ = write!(result, "{} ", type_qualifier);
            },
            "placeholder_type_specifier" => {
                let placeholder_type_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", placeholder_type_specifier.trim());
            },
            "decltype" => {
                let decltype = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", decltype);
            },
            "explicit_function_specifier" => {
                let explicit_function_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", explicit_function_specifier);
            },
            "array_declarator" => {
                let array_declarator = handle_array_declarator(ctx, node, src);
                let _ = write!(result, "{} ", array_declarator);
            },
            "reference_declarator" => {
                let reference_declarator = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", reference_declarator);
            },
            "pointer_declarator" => {
                let pointer_declarator = handle_pointer_declarator(ctx, node, src);
                let _ = write!(result, "{} ", pointer_declarator);
            },
            "parenthesized_declarator" => {
                let parenthesized_declarator = handle_parenthesized_declarator(ctx, node, src);
                let glued_macro = !parenthesized_declarator.starts_with("(*")
                    && !parenthesized_declarator.starts_with("(&")
                    && !parenthesized_declarator.starts_with("(^")
                    && node
                        .prev_sibling()
                        .map(|prev| prev.end_byte() == node.start_byte())
                        .unwrap_or(false);
                if glued_macro {
                    result.truncate(result.trim_end().len());
                }
                let _ = write!(result, "{} ", parenthesized_declarator);
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                let _ = write!(result, "{} ", compound_literal_expression);
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                result.truncate(result.trim_end().len());
                if result.ends_with('=') {
                    let _ = write!(result, " {} ", initializer_list);
                } else {
                    let _ = write!(result, "{} ", initializer_list);
                }
            },
            "function_declarator" => {
                let function_declarator = handle_function_declarator(ctx, node, src);
                let _ = write!(result, "{} ", function_declarator);
            },
            "optional_parameter_declaration" => {
                let optional_parameter_declaration = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", optional_parameter_declaration);
            },
            "default_method_clause" => {
                let default_method_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                result += &default_method_clause;
            },
            "delete_method_clause" => {
                let delete_method_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                result += &delete_method_clause;
            },
            "bitfield_clause" => {
                let bitfield_clause = handle_bitfield_clause(ctx, node, src);
                let _ = write!(result, "{} ", bitfield_clause);
            },
            "storage_class_specifier" => {
                let storage_class_specifier = handle_storage_class_specifier(ctx, node, src);
                let _ = write!(result, "{} ", storage_class_specifier);
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                let _ = write!(result, "{} ", struct_specifier);
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                let _ = write!(result, "{} ", union_specifier);
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", class_specifier);
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                let _ = write!(result, "{} ", enum_specifier);
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                let _ = write!(result, "{} ", number_literal);
            },
            "char_literal" => {
                let char_literal = handle_char_literal(node, src);
                let _ = write!(result, "{} ", char_literal);
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                let _ = write!(result, "{} ", string_literal);
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                let _ = write!(result, "{} ", pointer_expression);
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                let _ = write!(result, "{} ", call_expression);
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                let _ = write!(result, "{} ", cast_expression);
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                let _ = write!(result, "{} ", binary_expression);
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                let _ = write!(result, "{} ", unary_expression);
            },
            "conditional_expression" => {
                let conditional_expression = handle_conditional_expression(ctx, node, src);
                let _ = write!(result, "{} ", conditional_expression);
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                let _ = write!(result, "{} ", parenthesized_expression);
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                let _ = write!(result, "{} ", sizeof_expression);
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                let _ = write!(result, "{} ", offsetof_expression);
            },
            "alignof_expression" => {
                let alignof_expression = handle_alignof_expression(ctx, node, src);
                let _ = write!(result, "{} ", alignof_expression);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                let expr = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", expr);
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                let _ = write!(result, "{} ", subscript_expression);
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                let _ = write!(result, "{} ", field_expression);
            },
            "new_expression" => {
                let new_expression = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", new_expression);
            },
            "lambda_expression" => {
                let lambda_expression = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", lambda_expression);
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                let _ = write!(result, "{} ", concatenated_string);
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                let _ = write!(result, "{} ", raw_string_literal);
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                let _ = write!(result, "{} ", update_expression);
            },
            "dependent_type" => {
                let dependent_type = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", dependent_type);
            },
            "declaration" if !L::IS_CPP => {
                let declaration = handle_declaration(ctx, node, src);
                let _ = write!(result, "{}\n", declaration);
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", macro_type_specifier);
            },
            "pure_virtual_clause" => {
                let pure_virtual_clause = lang_node(ctx, node, src);
                result.truncate(result.trim_end().len());
                result += &pure_virtual_clause;
            },
            "attribute_specifier" | "attribute_declaration" => {
                let attribute = handle_attribute(node, src);
                let _ = write!(result, "{} ", attribute);
            },
            "alignas_qualifier" | "alignas_specifier" => {
                let alignas = handle_alignas_qualifier(ctx, node, src);
                let _ = write!(result, "{} ", alignas);
            },
            "requires_clause" if L::IS_CPP => {
                let requires_clause = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", requires_clause);
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let _ = write!(result, "{} ", macro_type_specifier);
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let _ = write!(result, "{} ", error);
            },
            "virtual" => result += "virtual ",
            "inline" => result += "inline ",
            "constexpr" => result += "constexpr ",
            "consteval" => result += "consteval ",
            "constinit" => result += "constinit ",
            "true" => result += "true",
            "false" => result += "false",
            "null" => result += ctx.handle_null(node, src),
            "this" => result += "this",
            ";" => {
                if !node.is_missing() {
                    result += ";";
                }
            },
            "=" => result += " = ",
            "," => result += ", ",
            _ => println!("You shouldn't be here (cpp field_declaration): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    result = utils::remove_unnecessary_spaces(&result);
    if L::IS_CPP {
        if result.contains("*") { result = utils::remove_pointer_spaces(&result); }
        if result.contains("&") { result = utils::remove_reference_spaces(&result); }
    }
    return result;
}

pub fn handle_abstract_array_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "subscript_expression" => {
                let subscript_expression = handle_subscript_expression(ctx, node, src);
                result += &subscript_expression;
            },
            "field_expression" => {
                let field_expression = handle_field_expression(ctx, node, src);
                result += &field_expression;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "sizeof_expression" => {
                let sizeof_expression = handle_sizeof_expression(ctx, node, src);
                result += &sizeof_expression;
            },
            "offsetof_expression" => {
                let offsetof_expression = handle_offsetof_expression(ctx, node, src);
                result += &offsetof_expression;
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "cast_expression" => {
                let cast_expression = handle_cast_expression(ctx, node, src);
                result += &cast_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "abstract_parenthesized_declarator" => {
                let abstract_parenthesized_declarator = handle_abstract_parenthesized_declarator(ctx, node, src);
                result += &abstract_parenthesized_declarator;
            },
            "abstract_array_declarator" => {
                let abstract_array_declarator = handle_abstract_array_declarator(ctx, node, src);
                result += &abstract_array_declarator;
            },
            "abstract_pointer_declarator" => {
                let abstract_pointer_declarator = handle_abstract_pointer_declarator(ctx, node, src);
                result += &abstract_pointer_declarator;
            },
            "*" => result += "*",
            "[" => result += "[",
            "]" => result += "]",
            _ => println!("You shouldn't be here (cpp abstract_array_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_sized_type_specifier<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                parts.push(Cow::from(primitive_type));
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                parts.push(Cow::from(identifier));
            },
            "long" => parts.push(Cow::Borrowed("long")),
            "short" => parts.push(Cow::Borrowed("short")),
            "unsigned" => parts.push(Cow::Borrowed("unsigned")),
            "signed" => parts.push(Cow::Borrowed("signed")),
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                let trimmed = error.trim();
                if trimmed.starts_with(',') && !parts.is_empty() {
                    if let Some(last) = parts.last_mut() {
                        *last = Cow::Owned(format!("{}{}", last, trimmed));
                    }
                } else {
                    parts.push(Cow::from(error));
                }
            },
            _ => println!("You shouldn't be here (cpp sized_type_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join(" ");
    return result;
}

pub fn handle_enum_specifier<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let single_line = root.start_position().row == root.end_position().row;
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                let _ = write!(result, " {}", primitive_type);
            },
            "sized_type_specifier" => {
                let sized_type_specifier = handle_sized_type_specifier(ctx, node, src);
                let _ = write!(result, " {}", sized_type_specifier);
            },
            ":" => result += " :",
            "enumerator_list" => {
                let enumerator_list = handle_enumerator_list(ctx, node, src);
                result.truncate(result.trim_end().len());
                if single_line && !enumerator_list.contains("//") && enumerator_list.len() < 80 {
                    let inline_list = enumerator_list
                        .lines()
                        .map(|l| l.trim())
                        .collect::<Vec<&str>>()
                        .join(" ");
                    let _ = write!(result, " {}", inline_list);
                } else {
                    let _ = write!(result, "\n{}", enumerator_list);
                }
            },
            "field_declaration_list" => {
                let field_declaration_list = handle_field_declaration_list(ctx, node, src);
                if result.contains("\n") {
                    result += &field_declaration_list;
                }
                else {
                    result.truncate(result.trim_end().len());
                    let _ = write!(result, "\n{}", field_declaration_list);
                }
            },
            "enum" => result += "enum",
            "class" => result += " class",
            "struct" => result += " struct",
            _ => println!("You shouldn't be here (cpp enum_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_union_specifier<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                let _ = write!(result, " {}", qualified_identifier);
            },
            "attribute_specifier" | "attribute_declaration" => {
                let attribute = handle_attribute(node, src);
                let _ = write!(result, " {}", attribute);
            },
            "alignas_qualifier" | "alignas_specifier" => {
                let alignas = handle_alignas_qualifier(ctx, node, src);
                let _ = write!(result, " {}", alignas);
            },
            "field_declaration_list" => {
                let field_declaration_list = handle_field_declaration_list(ctx, node, src);
                if result.contains("\n") {
                    result += &field_declaration_list;
                }
                else {
                    result.truncate(result.trim_end().len());
                    let _ = write!(result, "\n{}", field_declaration_list);
                }
            },
            "union" => result += "union",
            _ => println!("You shouldn't be here (cpp union_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_enumerator_list<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "enumerator" => {
                let enumerator = handle_enumerator(ctx, node, src);
                let _ = write!(temp, "\t{}", enumerator);
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !temp.is_empty() {
                    if let Some(gap) = utils::trailing_comment_gap(node.start_byte(), src) {
                        let clean = comment
                            .trim_start_matches(utils::COMMENT_OFFSET_SENTINEL)
                            .trim_start_matches(utils::COMMENT_COL0_SENTINEL);
                        if clean.trim_start().starts_with("/*") && utils::has_code_after_on_line(node.end_byte(), src) {
                            let _ = write!(temp, "{}{}", gap, clean);
                        } else {
                            let _ = write!(temp, "{}{}", gap, clean);
                            parts.push(Cow::from(temp));
                            temp = String::new();
                        }
                    } else {
                        parts.push(Cow::from(temp));
                        temp = String::new();
                        parts.push(Cow::from(utils::add_all_leading_tabs(&comment)));
                    }
                } else {
                    utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, true);
                }
            },
            "preproc_if" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(temp));
                    temp = String::new();
                }
                let preproc_if = handle_preproc_if(ctx, node, src);
                parts.push(Cow::from(preproc_if));
            },
            "preproc_ifdef" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(temp));
                    temp = String::new();
                }
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                parts.push(Cow::from(preproc_ifdef));
            },
            "preproc_def" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(temp));
                    temp = String::new();
                }
                let preproc_def = handle_preproc_def(node, src);
                parts.push(Cow::from(preproc_def));
            },
            "preproc_call" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(temp));
                    temp = String::new();
                }
                let preproc_call = handle_preproc_call(ctx, node, src);
                parts.push(Cow::from(preproc_call));
            },
            "," => {
                temp += ",";
                parts.push(Cow::from(temp));
                temp = String::new();
            },
            "{" => parts.push(Cow::Borrowed("{")),
            "}" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(temp));
                    temp = String::new();
                }
                parts.push(Cow::Borrowed("}"));
            },
            _ => println!("You shouldn't be here (cpp enumerator_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_enumerator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => parts.push(Cow::from(handle_identifier(ctx, node, src).to_string())),
            "=" => parts.push(Cow::Borrowed("=")),
            "number_literal" => parts.push(Cow::from(handle_number_literal(node, src).to_string())),
            "char_literal" => parts.push(Cow::from(handle_char_literal(node, src).to_string())),
            "binary_expression" => parts.push(Cow::from(handle_binary_expression(ctx, node, src))),
            "unary_expression" => parts.push(Cow::from(handle_unary_expression(ctx, node, src))),
            "parenthesized_expression" => parts.push(Cow::from(handle_parenthesized_expression(ctx, node, src))),
            "cast_expression" => parts.push(Cow::from(handle_cast_expression(ctx, node, src))),
            "call_expression" => parts.push(Cow::from(handle_call_expression(ctx, node, src))),
            "sizeof_expression" => parts.push(Cow::from(handle_sizeof_expression(ctx, node, src))),
            "offsetof_expression" => parts.push(Cow::from(handle_offsetof_expression(ctx, node, src))),
            "alignof_expression" => parts.push(Cow::from(handle_alignof_expression(ctx, node, src))),
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                parts.push(Cow::from(lang_node(ctx, node, src)));
            },
            "conditional_expression" => parts.push(Cow::from(handle_conditional_expression(ctx, node, src))),
            "qualified_identifier" => parts.push(Cow::from(lang_node(ctx, node, src))),
            _ => parts.push(Cow::from(node.utf8_text(src.as_bytes()).unwrap_or("").to_string())),
        }
    }
    return parts.join(" ");
}

pub fn handle_storage_class_specifier<'a, L: AstLang>(_ctx: &L, root: Node, src: &'a str) -> Cow<'a, str> {
    if !L::IS_CPP {
        let mut result = "";
        for node in root.children(&mut root.walk()) {
            match node.grammar_name() {
                "static" => result = "static",
                "extern" => result = "extern",
                "register" => result = "register",
                "auto" => result = "auto",
                "inline" => result = "inline",
                "__inline" => result = "__inline",
                "__inline__" => result = "__inline__",
                "_Thread_local" => result = "_Thread_local",
                "thread_local" => result = "thread_local",
                _ => println!("You shouldn't be here (c storage_class_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
            }
        }
        if result.is_empty() {
            return Cow::Borrowed(root.utf8_text(src.as_bytes()).unwrap_or(""));
        }
        return Cow::Borrowed(result);
    }

    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "static" => result += "static ",
            "inline" => result += "inline ",
            "extern" => result += "extern ",
            "register" => result += "register ",
            "thread_local" => result += "thread_local ",
            "mutable" => result += "mutable ",
            "constexpr" => result += "constexpr ",
            _ => println!("You shouldn't be here (cpp storage_class_specifier): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    Cow::Owned(result.trim_end().to_string())
}

pub fn handle_preproc_ifdef<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    let mut skip_until_byte: usize = 0;
    for node in root.children(&mut root.walk()) {
        if node.start_byte() < skip_until_byte {
            continue;
        }
        match node.grammar_name() {
            "#ifndef" => {
                temp += "#ifndef ";
            },
            "#ifdef" => {
                temp += "#ifdef ";
            },
            "#endif" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("#endif"));
                }
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                temp += &identifier;
                parts.push(Cow::from(temp));
                temp = String::new();
            },
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_def));
            },
            "preproc_call" => {
                let preproc_call = handle_preproc_call(ctx, node, src);
                parts.push(Cow::from(preproc_call));
            },
            "field_declaration" => {
                let field_declaration = handle_field_declaration(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", field_declaration)));
            },
            "declaration" => {
                let declaration = handle_declaration(ctx, node, src);
                parts.push(Cow::from(declaration));
            },
            "type_definition" => {
                let type_definition = handle_type_definition(ctx, node, src);
                parts.push(Cow::from(type_definition));
            },
            "alias_declaration" => {
                let alias_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(alias_declaration));
            },
            "using_declaration" => {
                let using_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(using_declaration));
            },
            "template_declaration" => {
                let template_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(template_declaration));
            },
            "template_instantiation" => {
                let template_instantiation = lang_node(ctx, node, src);
                parts.push(Cow::from(template_instantiation));
            },
            "linkage_specification" => {
                let linkage_specification = lang_node(ctx, node, src);
                parts.push(Cow::from(linkage_specification));
            },
            "namespace_definition" => {
                let namespace_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_definition));
            },
            "namespace_alias_definition" => {
                let namespace_alias_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_alias_definition));
            },
            "static_assert_declaration" => {
                let static_assert_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(static_assert_declaration));
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("{};", class_specifier.trim_end())));
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", struct_specifier.trim_end())));
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", union_specifier.trim_end())));
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", enum_specifier.trim_end())));
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                parts.push(Cow::from(if_statement));
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                parts.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                parts.push(Cow::from(for_range_loop));
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                parts.push(Cow::from(while_statement));
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                parts.push(Cow::from(do_statement));
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                parts.push(Cow::from(switch_statement));
            },
            "break_statement" => parts.push(Cow::Borrowed("break;")),
            "continue_statement" => parts.push(Cow::Borrowed("continue;")),
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                parts.push(Cow::from(goto_statement));
            },
            "compound_statement" => {
                let compound_statement = handle_compound_statement(ctx, node, src);
                parts.push(Cow::from(compound_statement));
            },
            "access_specifier" => {
                let access_specifier = lang_node(ctx, node, src);
                if parts.len() > 1 {
                    parts.push(Cow::from(format!("\n{}", access_specifier)));
                } else {
                    parts.push(Cow::from(access_specifier));
                }
            },
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                parts.push(Cow::from(expression_statement));
            },
            "preproc_include" => {
                let preproc_include = handle_preproc_include(node, src);
                parts.push(Cow::from(preproc_include));
            },
            "preproc_if" => {
                let preproc_if = handle_preproc_if(ctx, node, src);
                parts.push(Cow::from(preproc_if));
            },
            "preproc_ifdef" => {
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                parts.push(Cow::from(preproc_ifdef));
            },
            "preproc_elif" => {
                let preproc_elif = handle_preproc_elif(ctx, node, src);
                parts.push(Cow::from(preproc_elif));
            },
            "preproc_else" => {
                let preproc_else = handle_preproc_else(ctx, node, src);
                parts.push(Cow::from(preproc_else));
            },
            "preproc_function_def" => {
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_function_def));
            },
            "function_definition" => {
                let function_definition = handle_function_definition(ctx, node, src);
                parts.push(Cow::from(function_definition));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !temp.is_empty() {
                    let _ = write!(temp, " {}", comment);
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, false);
                }
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                parts.push(Cow::from(return_statement));
            },
            "enumerator" => {
                let enumerator = handle_enumerator(ctx, node, src);
                parts.push(Cow::from(format!("\t{},", enumerator)));
            },
            "case_statement" => {
                let mut case_statement = handle_case_statement(ctx, node, src);
                case_statement = utils::remove_blank_lines(case_statement.split("\n").collect::<Vec<&str>>());
                parts.push(Cow::from(case_statement));
            },
            "attributed_statement" => {
                let attributed_statement = handle_attributed_statement(ctx, node, src);
                parts.push(Cow::from(attributed_statement));
            },
            "labeled_statement" => {
                let labeled_statement = handle_labeled_statement(ctx, node, src);
                parts.push(Cow::from(labeled_statement));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let has_semi = node
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    parts.push(Cow::Owned(format!("{};", macro_type_specifier)));
                } else {
                    parts.push(macro_type_specifier);
                }
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            "," => (),
            ";" => (),
            ":" => (),
            "::" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("::"));
                }
            },
            "\n" => (),
            "}" => parts.push(Cow::Borrowed("}")),
            _ => println!("You shouldn't be here (cpp preproc_ifdef): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_preproc_if<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    let mut skip_until_byte: usize = 0;
    for node in root.children(&mut root.walk()) {
        if node.start_byte() < skip_until_byte {
            continue;
        }
        match node.grammar_name() {
            "#if" => {
                temp += "#if ";
            },
            "#endif" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("#endif"));
                }
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &binary_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(binary_expression));
                }
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &unary_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(unary_expression));
                }
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &parenthesized_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(parenthesized_expression));
                }
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                parts.push(Cow::from(return_statement));
            },
            "preproc_if" => {
                let preproc_if = handle_preproc_if(ctx, node, src);
                parts.push(Cow::from(preproc_if));
            },
            "preproc_ifdef" => {
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                parts.push(Cow::from(preproc_ifdef));
            },
            "declaration" => {
                let declaration = handle_declaration(ctx, node, src);
                parts.push(Cow::from(declaration));
            },
            "field_declaration" => {
                let field_declaration = handle_field_declaration(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", field_declaration)));
            },
            "type_definition" => {
                let type_definition = handle_type_definition(ctx, node, src);
                parts.push(Cow::from(type_definition));
            },
            "alias_declaration" => {
                let alias_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(alias_declaration));
            },
            "using_declaration" => {
                let using_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(using_declaration));
            },
            "template_declaration" => {
                let template_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(template_declaration));
            },
            "template_instantiation" => {
                let template_instantiation = lang_node(ctx, node, src);
                parts.push(Cow::from(template_instantiation));
            },
            "linkage_specification" => {
                let linkage_specification = lang_node(ctx, node, src);
                parts.push(Cow::from(linkage_specification));
            },
            "namespace_definition" => {
                let namespace_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_definition));
            },
            "static_assert_declaration" => {
                let static_assert_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(static_assert_declaration));
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("{};", class_specifier.trim_end())));
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", struct_specifier.trim_end())));
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", union_specifier.trim_end())));
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", enum_specifier.trim_end())));
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                parts.push(Cow::from(if_statement));
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                parts.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                parts.push(Cow::from(for_range_loop));
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                parts.push(Cow::from(while_statement));
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                parts.push(Cow::from(do_statement));
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                parts.push(Cow::from(switch_statement));
            },
            "break_statement" => parts.push(Cow::Borrowed("break;")),
            "continue_statement" => parts.push(Cow::Borrowed("continue;")),
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                parts.push(Cow::from(goto_statement));
            },
            "compound_statement" => {
                let compound_statement = handle_compound_statement(ctx, node, src);
                parts.push(Cow::from(compound_statement));
            },
            "access_specifier" => {
                let access_specifier = lang_node(ctx, node, src);
                if parts.len() > 1 {
                    parts.push(Cow::from(format!("\n{}", access_specifier)));
                } else {
                    parts.push(Cow::from(access_specifier));
                }
            },
            "function_definition" => {
                let function_definition = handle_function_definition(ctx, node, src);
                parts.push(Cow::from(function_definition));
            },
            "preproc_else" => {
                let preproc_else = handle_preproc_else(ctx, node, src);
                parts.push(Cow::from(preproc_else));
            },
            "preproc_call" => {
                let preproc_call = handle_preproc_call(ctx, node, src);
                parts.push(Cow::from(preproc_call));
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &call_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(call_expression));
                }
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !temp.is_empty() {
                    let _ = write!(temp, " {}", comment);
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, false);
                }
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                if !temp.is_empty() {
                    temp += &number_literal;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(number_literal));
                }
            },
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                parts.push(Cow::from(expression_statement));
            },
            "namespace_alias_definition" => {
                let namespace_alias_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_alias_definition));
            },
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_def));
            },
            "preproc_include" => {
                let preproc_include = handle_preproc_include(node, src);
                parts.push(Cow::from(preproc_include));
            },
            "preproc_elif" => {
                let preproc_elif = handle_preproc_elif(ctx, node, src);
                parts.push(Cow::from(preproc_elif));
            },
            "preproc_defined" => {
                let preproc_defined = handle_preproc_defined(ctx, node, src);
                if !temp.is_empty() {
                    temp += &preproc_defined;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(preproc_defined));
                }
            },
            "preproc_function_def" => {
                if !temp.is_empty() {
                    parts.push(Cow::from(std::mem::take(&mut temp)));
                }
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_function_def));
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                if !temp.is_empty() {
                    temp += &identifier;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(identifier));
                }
            },
            "enumerator" => {
                let enumerator = handle_enumerator(ctx, node, src);
                parts.push(Cow::from(format!("\t{},", enumerator)));
            },
            "case_statement" => {
                let mut case_statement = handle_case_statement(ctx, node, src);
                case_statement = utils::remove_blank_lines(case_statement.split("\n").collect::<Vec<&str>>());
                parts.push(Cow::from(case_statement));
            },
            "attributed_statement" => {
                let attributed_statement = handle_attributed_statement(ctx, node, src);
                parts.push(Cow::from(attributed_statement));
            },
            "labeled_statement" => {
                let labeled_statement = handle_labeled_statement(ctx, node, src);
                parts.push(Cow::from(labeled_statement));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let has_semi = node
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    parts.push(Cow::Owned(format!("{};", macro_type_specifier)));
                } else {
                    parts.push(macro_type_specifier);
                }
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            "," => (),
            "\n" => (),
            ";" => (),
            ":" => (),
            "::" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("::"));
                }
            },
            "}" => parts.push(Cow::Borrowed("}")),
            _ => println!("You shouldn't be here (cpp preproc_if): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_preproc_else<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut skip_until_byte: usize = 0;
    for node in root.children(&mut root.walk()) {
        if node.start_byte() < skip_until_byte {
            continue;
        }
        match node.grammar_name() {
            "#else" => {
                parts.push(Cow::Borrowed("#else"));
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                parts.push(Cow::from(return_statement));
            },
            "declaration" => {
                let declaration = handle_declaration(ctx, node, src);
                parts.push(Cow::from(declaration));
            },
            "field_declaration" => {
                let field_declaration = handle_field_declaration(ctx, node, src);
                parts.push(Cow::from(format!("\t{}", field_declaration)));
            },
            "type_definition" => {
                let type_definition = handle_type_definition(ctx, node, src);
                parts.push(Cow::from(type_definition));
            },
            "alias_declaration" => {
                let alias_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(alias_declaration));
            },
            "using_declaration" => {
                let using_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(using_declaration));
            },
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                parts.push(Cow::from(expression_statement));
            },
            "template_declaration" => {
                let template_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(template_declaration));
            },
            "template_instantiation" => {
                let template_instantiation = lang_node(ctx, node, src);
                parts.push(Cow::from(template_instantiation));
            },
            "linkage_specification" => {
                let linkage_specification = lang_node(ctx, node, src);
                parts.push(Cow::from(linkage_specification));
            },
            "namespace_definition" => {
                let namespace_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_definition));
            },
            "static_assert_declaration" => {
                let static_assert_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(static_assert_declaration));
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("{};", class_specifier.trim_end())));
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", struct_specifier.trim_end())));
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", union_specifier.trim_end())));
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};", enum_specifier.trim_end())));
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                parts.push(Cow::from(if_statement));
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                parts.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                parts.push(Cow::from(for_range_loop));
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                parts.push(Cow::from(while_statement));
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                parts.push(Cow::from(do_statement));
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                parts.push(Cow::from(switch_statement));
            },
            "break_statement" => parts.push(Cow::Borrowed("break;")),
            "continue_statement" => parts.push(Cow::Borrowed("continue;")),
            "goto_statement" => {
                let goto_statement = handle_goto_statement(ctx, node, src);
                parts.push(Cow::from(goto_statement));
            },
            "compound_statement" => {
                let compound_statement = handle_compound_statement(ctx, node, src);
                parts.push(Cow::from(compound_statement));
            },
            "access_specifier" => {
                let access_specifier = lang_node(ctx, node, src);
                if parts.len() > 1 {
                    parts.push(Cow::from(format!("\n{}", access_specifier)));
                } else {
                    parts.push(Cow::from(access_specifier));
                }
            },
            "preproc_if" => {
                let preproc_if = handle_preproc_if(ctx, node, src);
                parts.push(Cow::from(preproc_if));
            },
            "preproc_call" => {
                let preproc_call = handle_preproc_call(ctx, node, src);
                parts.push(Cow::from(preproc_call));
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                parts.push(Cow::from(binary_expression));
            },
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_def));
            },
            "preproc_ifdef" => {
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                parts.push(Cow::from(preproc_ifdef));
            },
            "preproc_elif" => {
                let preproc_elif = handle_preproc_elif(ctx, node, src);
                parts.push(Cow::from(preproc_elif));
            },
            "preproc_include" => {
                let preproc_include = handle_preproc_include(node, src);
                parts.push(Cow::from(preproc_include));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, false);
            },
            "function_definition" => {
                let function_definition = handle_function_definition(ctx, node, src);
                parts.push(Cow::from(function_definition));
            },
            "preproc_defined" => {
                let preproc_defined = handle_preproc_defined(ctx, node, src);
                parts.push(Cow::from(preproc_defined));
            },
            "preproc_function_def" => {
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_function_def));
            },
            "enumerator" => {
                let enumerator = handle_enumerator(ctx, node, src);
                parts.push(Cow::from(format!("\t{},", enumerator)));
            },
            "case_statement" => {
                let mut case_statement = handle_case_statement(ctx, node, src);
                case_statement = utils::remove_blank_lines(case_statement.split("\n").collect::<Vec<&str>>());
                parts.push(Cow::from(case_statement));
            },
            "attributed_statement" => {
                let attributed_statement = handle_attributed_statement(ctx, node, src);
                parts.push(Cow::from(attributed_statement));
            },
            "labeled_statement" => {
                let labeled_statement = handle_labeled_statement(ctx, node, src);
                parts.push(Cow::from(labeled_statement));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let has_semi = node
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    parts.push(Cow::Owned(format!("{};", macro_type_specifier)));
                } else {
                    parts.push(macro_type_specifier);
                }
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            "," => (),
            ";" => (),
            ":" => (),
            "::" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("::"));
                }
            },
            "\n" => (),
            "}" => parts.push(Cow::Borrowed("}")),
            _ => println!("You shouldn't be here (cpp preproc_else): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_variadic_parameter<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "..." => result += "...",
            _ => println!("You shouldn't be here (cpp variadic_parameter): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_comma_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "assignment_expression" => {
                let assignment_expression = handle_assignment_expression(ctx, node, src);
                result += &assignment_expression;
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                result += &unary_expression;
            },
            "update_expression" => {
                let update_expression = handle_update_expression(node, src);
                result += &update_expression;
            },
            "pointer_expression" => {
                let pointer_expression = handle_pointer_expression(ctx, node, src);
                result += &pointer_expression;
            },
            "comma_expression" => {
                let comma_expression = handle_comma_expression(ctx, node, src);
                result += &comma_expression;
            },
            "sizeof_expression" => {
                result += &handle_sizeof_expression(ctx, node, src);
            },
            "offsetof_expression" => {
                result += &handle_offsetof_expression(ctx, node, src);
            },
            "alignof_expression" => {
                result += &handle_alignof_expression(ctx, node, src);
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                if L::IS_CPP && result.rsplit('\n').next().unwrap_or("").trim_start().starts_with('#') {
                    if let Some((head, tail)) = compound_literal_expression.split_once("){") {
                        result += head;
                        result += ")\n\t{";
                        result += tail;
                    } else {
                        result += &compound_literal_expression;
                    }
                } else {
                    result += &compound_literal_expression;
                }
            },
            "dependent_type" if L::IS_CPP => {
                let dependent_type = lang_node(ctx, node, src);
                result += &dependent_type;
            },
            "new_expression" | "template_function" if L::IS_CPP => {
                let expr = lang_node(ctx, node, src);
                result += &expr;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            "," => result += ", ",
            _ => println!("You shouldn't be here (cpp comma_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_preproc_params<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "(" => result += "(",
            ")" => result += ")",
            "," => result += ", ",
            "..." => result += "...",
            _ => println!("You shouldn't be here (cpp preproc_params): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_preproc_call<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "preproc_directive" => {
                parts.push(Cow::from(node.utf8_text(src.as_bytes()).unwrap().trim().to_string()));
            },
            "preproc_arg" => {
                parts.push(Cow::from(node.utf8_text(src.as_bytes()).unwrap().trim().to_string()));
            },
            "comment" => {
                parts.push(Cow::from(handle_comment(ctx, node, src)));
            },
            _ => println!("You shouldn't be here (cpp preproc_call): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return parts.join(" ");
}

pub fn handle_do_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut pre_body_comments = Vec::<(String, usize, usize)>::new();
    let mut post_body_comments = Vec::<(String, usize, usize)>::new();
    let mut body_kind = "";
    let mut body_str = String::new();
    let mut seen_body = false;
    let mut seen_while = false;
    let mut cond_parts = Vec::<Cow<'_, str>>::new();
    let mut has_semi = false;

    for node in root.children(&mut root.walk()) {
        let kind = node.grammar_name();
        match kind {
            "do" => {},
            "while" => seen_while = true,
            ";" => {
                if !seen_body && !seen_while {
                    seen_body = true;
                    body_kind = ";";
                    body_str = ";".to_string();
                } else {
                    has_semi = true;
                }
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !seen_body {
                    pre_body_comments.push((comment, node.start_byte(), node.end_byte()));
                } else if !seen_while {
                    post_body_comments.push((comment, node.start_byte(), node.end_byte()));
                } else {
                    utils::push_expr_comment(&mut cond_parts, &comment, node.start_byte(), node.end_byte(), src);
                }
            },
            "parenthesized_expression" if seen_while => {
                cond_parts.push(Cow::Owned(handle_parenthesized_expression(ctx, node, src)));
            },
            "compound_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_compound_statement(ctx, node, src);
            },
            "expression_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_expression_statement(ctx, node, src);
            },
            "attributed_statement" => {
                seen_body = true;
                let has_compound = node.children(&mut node.walk()).any(|c| c.grammar_name() == "compound_statement");
                body_kind = if has_compound { "compound_statement" } else { kind };
                body_str = handle_attributed_statement(ctx, node, src);
            },
            "if_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_if_statement(ctx, node, src);
            },
            "for_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_for_statement(ctx, node, src);
            },
            "for_range_loop" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "while_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_while_statement(ctx, node, src);
            },
            "do_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_do_statement(ctx, node, src);
            },
            "switch_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_switch_statement(ctx, node, src);
            },
            "try_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "return_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_return_statement(ctx, node, src);
            },
            "break_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "break;".to_string();
            },
            "continue_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = "continue;".to_string();
            },
            "goto_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = handle_goto_statement(ctx, node, src);
            },
            "throw_statement" => {
                seen_body = true;
                body_kind = kind;
                body_str = lang_node(ctx, node, src).into_owned();
            },
            "ERROR" => {
                let err = handle_error(ctx, node, src);
                if !seen_body && !seen_while {
                    seen_body = true;
                    body_kind = kind;
                    body_str = err;
                } else if seen_while {
                    cond_parts.push(Cow::Owned(err));
                }
            },
            _ => println!("You shouldn't be here (cpp do_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }

    let cond_str = utils::join_expr_parts(&cond_parts);
    let semi_str = if has_semi { ";" } else { "" };
    let is_empty_semi = body_kind == ";" || (body_kind == "expression_statement" && body_str.trim() == ";");
    let needs_braces = body_kind != "compound_statement"
        && !is_empty_semi
        && !body_kind.is_empty()
        && (!pre_body_comments.is_empty()
            || !post_body_comments.is_empty()
            || body_str.contains('\n')
            || cond_str.contains('\n')
            || 3 + body_str.len() + 7 + cond_str.len() + semi_str.len() > 88
            || matches!(
                body_kind,
                "if_statement"
                    | "for_statement"
                    | "for_range_loop"
                    | "while_statement"
                    | "do_statement"
                    | "switch_statement"
                    | "try_statement"
            ));

    if needs_braces {
        let mut braced = format_control_flow_body("do", &pre_body_comments, "for_statement", &body_str, false, src);
        if !post_body_comments.is_empty() {
            if let Some(stripped) = braced.strip_suffix("\n}") {
                let mut inner = stripped.to_string();
                for (comment, _start_b, _end_b) in &post_body_comments {
                    inner.push('\n');
                    inner.push_str(&utils::add_all_leading_tabs(comment));
                }
                inner.push_str("\n}");
                braced = inner;
            }
        }
        return format!("{} while {}{}", braced, cond_str, semi_str);
    }

    let mut do_body = if !pre_body_comments.is_empty() && body_kind == "compound_statement" && body_str.starts_with("{\n") {
        let mut head = "do {".to_string();
        for (comment, start_b, _end_b) in &pre_body_comments {
            if !head.contains('\n') {
                if let Some(gap) = utils::trailing_comment_gap(*start_b, src) {
                    let clean = comment
                        .trim_start_matches(utils::COMMENT_OFFSET_SENTINEL)
                        .trim_start_matches(utils::COMMENT_COL0_SENTINEL);
                    head.push_str(gap);
                    head.push_str(clean);
                    continue;
                }
            }
            head.push('\n');
            head.push_str(&utils::add_all_leading_tabs(comment));
        }
        format!("{}\n{}", head, &body_str[2..])
    } else {
        format!("do {}", body_str)
    };

    if post_body_comments.is_empty() {
        return format!("{} while {}{}", do_body, cond_str, semi_str);
    }

    let mut all = Vec::<Cow<'_, str>>::with_capacity(2 + post_body_comments.len());
    all.push(Cow::Owned(std::mem::take(&mut do_body)));
    let mut force_newline_next = false;
    for (comment, start_b, end_b) in post_body_comments {
        utils::push_tail_comment(&mut all, &mut force_newline_next, &comment, start_b, end_b, src);
    }
    utils::push_tail_clause(&mut all, &mut force_newline_next, format!("while {}{}", cond_str, semi_str));
    utils::join_expr_parts(&all)
}

pub fn handle_inner_field_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    return handle_field_expression(ctx, root, src);
}

pub fn handle_parameter_list<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()) + 4);
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "(" => result += "(",
            ")" => result += ")",
            "()" => result += "()",
            "," => result += ", ",
            "..." => {
                if result.ends_with(' ') || result.ends_with('(') {
                    result += "...";
                } else {
                    result += " ...";
                }
            },
            "parameter_declaration" => {
                let mut parameter_declaration = handle_parameter_declaration(ctx, node, src);
                parameter_declaration = utils::remove_pointer_spaces_owned(parameter_declaration);
                if L::IS_CPP {
                    parameter_declaration = utils::remove_reference_spaces_owned(parameter_declaration);
                }
                result += &parameter_declaration;
            },
            "optional_parameter_declaration" => {
                let mut optional_parameter_declaration = lang_node(ctx, node, src).into_owned();
                optional_parameter_declaration = utils::remove_pointer_spaces_owned(optional_parameter_declaration);
                optional_parameter_declaration = utils::remove_reference_spaces_owned(optional_parameter_declaration);
                result += &optional_parameter_declaration;
            },
            "variadic_parameter_declaration" => {
                let mut variadic_parameter_declaration = lang_node(ctx, node, src).into_owned();
                variadic_parameter_declaration = utils::remove_pointer_spaces_owned(variadic_parameter_declaration);
                variadic_parameter_declaration = utils::remove_reference_spaces_owned(variadic_parameter_declaration);
                result += &variadic_parameter_declaration;
            },
            "variadic_parameter" => {
                let variadic_parameter = handle_variadic_parameter(ctx, node, src);
                result += &variadic_parameter;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_param_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp parameter_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_initializer_pair<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()) + 4);
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "field_designator" => result += handle_field_designator(ctx, node, src).as_str(),
            "subscript_designator" => result += handle_subscript_designator(ctx, node, src).as_str(),
            "identifier" => result += handle_identifier(ctx, node, src),
            "qualified_identifier" => result += &lang_node(ctx, node, src),
            "number_literal" => result += handle_number_literal(node, src),
            "char_literal" => result += handle_char_literal(node, src),
            "string_literal" => result += &handle_string_literal(ctx, node, src),
            "concatenated_string" => result += handle_concatenated_string(ctx, node, src).as_str(),
            "binary_expression" => result += handle_binary_expression(ctx, node, src).as_str(),
            "unary_expression" => result += handle_unary_expression(ctx, node, src).as_str(),
            "cast_expression" => result += handle_cast_expression(ctx, node, src).as_str(),
            "call_expression" => result += handle_call_expression(ctx, node, src).as_str(),
            "field_expression" => result += handle_field_expression(ctx, node, src).as_str(),
            "subscript_expression" => result += handle_subscript_expression(ctx, node, src).as_str(),
            "pointer_expression" => result += handle_pointer_expression(ctx, node, src).as_str(),
            "conditional_expression" => result += handle_conditional_expression(ctx, node, src).as_str(),
            "parenthesized_expression" => result += handle_parenthesized_expression(ctx, node, src).as_str(),
            "sizeof_expression" => result += handle_sizeof_expression(ctx, node, src).as_str(),
            "offsetof_expression" => result += handle_offsetof_expression(ctx, node, src).as_str(),
            "alignof_expression" => result += handle_alignof_expression(ctx, node, src).as_str(),
            "generic_expression" | "fold_expression" | "user_defined_literal" | "requires_expression" => {
                result += &lang_node(ctx, node, src);
            },
            "initializer_list" => result += handle_initializer_list(ctx, node, src).as_str(),
            "compound_literal_expression" => result += handle_compound_literal_expression(ctx, node, src).as_str(),
            "raw_string_literal" => result += handle_raw_string_literal(node, src),
            "lambda_expression" => result += &lang_node(ctx, node, src),
            "template_function" => result += &lang_node(ctx, node, src),
            "new_expression" => result += &lang_node(ctx, node, src),
            "ERROR" => result += handle_error(ctx, node, src).as_str(),
            "null" => result += ctx.handle_null(node, src),
            "this" => result += "this",
            "true" => result += "true",
            "false" => result += "false",
            "=" => result += " = ",
            ":" => result += ": ",
            _ => println!("You shouldn't be here (cpp initializer_pair): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_field_designator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()) + 2);
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "." => result += ".",
            "identifier" => result += handle_identifier(ctx, node, src),
            _ => println!("You shouldn't be here (cpp field_designator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_subscript_designator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::with_capacity(root.end_byte().saturating_sub(root.start_byte()) + 2);
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "[" => result += "[",
            "]" => result += "]",
            "..." => result += " ... ",
            "number_literal" => result += handle_number_literal(node, src),
            "identifier" => result += handle_identifier(ctx, node, src),
            "qualified_identifier" => result += &lang_node(ctx, node, src),
            "char_literal" => result += handle_char_literal(node, src),
            "true" => result += "true",
            "false" => result += "false",
            "binary_expression" => result += handle_binary_expression(ctx, node, src).as_str(),
            "unary_expression" => result += handle_unary_expression(ctx, node, src).as_str(),
            "call_expression" => result += handle_call_expression(ctx, node, src).as_str(),
            "parenthesized_expression" => result += handle_parenthesized_expression(ctx, node, src).as_str(),
            "cast_expression" => result += handle_cast_expression(ctx, node, src).as_str(),
            "sizeof_expression" => result += handle_sizeof_expression(ctx, node, src).as_str(),
            "offsetof_expression" => result += handle_offsetof_expression(ctx, node, src).as_str(),
            "alignof_expression" => result += handle_alignof_expression(ctx, node, src).as_str(),
            "conditional_expression" => result += handle_conditional_expression(ctx, node, src).as_str(),
            "subscript_expression" => result += handle_subscript_expression(ctx, node, src).as_str(),
            "field_expression" => result += handle_field_expression(ctx, node, src).as_str(),
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => {
                if let Some(expr) = try_handle_common_expr(ctx, node, src) {
                    result += &expr;
                } else {
                    println!("You shouldn't be here (cpp subscript_designator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or(""));
                }
            },
        }
    }
    return result;
}

pub fn handle_linkage_specification<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "extern" => result += "extern ",
            "string_literal" => {
                let _ = write!(result, "{} ", handle_string_literal(ctx, node, src));
            },
            "declaration_list" => {
                let declaration_list = handle_declaration_list(ctx, node, src);
                result += &declaration_list;
            },
            "declaration" => result += handle_declaration(ctx, node, src).as_str(),
            "function_definition" => result += handle_function_definition(ctx, node, src).as_str(),
            "type_definition" => result += handle_type_definition(ctx, node, src).as_str(),
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp linkage_specification): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    result.trim_end().to_string()
}

pub fn handle_compound_literal_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "(" => result += "(",
            ")" => result += ")",
            "type_descriptor" => result += handle_type_descriptor(ctx, node, src).as_str(),
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "primitive_type" => {
                let primitive_type = handle_primitive_type(node, src);
                result += &primitive_type;
            },
            "initializer_list" => {
                let initializer_list = handle_initializer_list(ctx, node, src);
                result += &initializer_list;
            },
            "template_type" => {
                let template_type = lang_node(ctx, node, src);
                result += &template_type;
            },
            "dependent_type" if L::IS_CPP => {
                let dependent_type = lang_node(ctx, node, src);
                result += &dependent_type;
            },
            "new_expression" | "template_function" if L::IS_CPP => {
                let expr = lang_node(ctx, node, src);
                result += &expr;
            },
            "compound_literal_expression" => {
                let compound_literal_expression = handle_compound_literal_expression(ctx, node, src);
                result += &compound_literal_expression;
            },
            "string_literal" => {
                let string_literal = handle_string_literal(ctx, node, src);
                result += &string_literal;
            },
            "concatenated_string" => {
                let concatenated_string = handle_concatenated_string(ctx, node, src);
                result += &concatenated_string;
            },
            "raw_string_literal" => {
                let raw_string_literal = handle_raw_string_literal(node, src);
                result += raw_string_literal;
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp compound_literal_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_offsetof_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "offsetof" => result += "offsetof",
            "(" => result += "(",
            ")" => {
                if !node.is_missing() {
                    result += ")";
                }
            },
            "," => result += ", ",
            "type_descriptor" => result += handle_type_descriptor(ctx, node, src).as_str(),
            "identifier" | "field_identifier" => result += handle_identifier(ctx, node, src),
            "field_expression" => result += handle_field_expression(ctx, node, src).as_str(),
            "subscript_expression" => result += handle_subscript_expression(ctx, node, src).as_str(),
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut result, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                utils::append_error_token(&mut result, &error, node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp offsetof_expression): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_bitfield_clause<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                result += &call_expression;
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                result += &number_literal;
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                result += &identifier;
            },
            "qualified_identifier" => {
                let qualified_identifier = lang_node(ctx, node, src);
                result += &qualified_identifier;
            },
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                result += &binary_expression;
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                result += &parenthesized_expression;
            },
            "=" => result += " = ",
            ";" => result += ";",
            "::" => result += "::",
            ":" => result += ": ",
            "default" => result += "default",
            _ => println!("You shouldn't be here (cpp bitfield_clause): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_abstract_function_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "parameter_list" => {
                let parameter_list = handle_parameter_list(ctx, node, src);
                parts.push(Cow::from(parameter_list));
            },
            "type_qualifier" => {
                let type_qualifier = handle_type_qualifier(ctx, node, src);
                parts.push(Cow::from(type_qualifier));
            },
            "trailing_return_type" => {
                let trailing_return_type = lang_node(ctx, node, src);
                parts.push(Cow::from(trailing_return_type));
            },
            "abstract_parenthesized_declarator" => {
                let abstract_parenthesized_declarator = handle_abstract_parenthesized_declarator(ctx, node, src);
                parts.push(Cow::from(abstract_parenthesized_declarator));
            },
            "noexcept" => parts.push(Cow::Owned(handle_noexcept(ctx, node, src))),
            "ref_qualifier" | "requires_clause" if L::IS_CPP => {
                parts.push(lang_node(ctx, node, src));
            },
            "mutable" => parts.push(Cow::Borrowed("mutable")),
            "constexpr" => parts.push(Cow::Borrowed("constexpr")),
            "consteval" => parts.push(Cow::Borrowed("consteval")),
            "attribute_specifier" | "attribute_declaration" | "ms_call_modifier" => {
                parts.push(Cow::Borrowed(node.utf8_text(src.as_bytes()).unwrap_or("").trim()));
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_expr_comment(&mut parts, &comment, node.start_byte(), node.end_byte(), src);
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            _ => println!("You shouldn't be here (cpp abstract_function_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    if L::IS_CPP {
        parts.join(" ")
    } else {
        parts.join("")
    }
}

pub fn handle_abstract_parenthesized_declarator<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "abstract_reference_declarator" => {
                let abstract_reference_declarator = lang_node(ctx, node, src);
                result += &abstract_reference_declarator;
            },
            "abstract_pointer_declarator" => {
                let abstract_pointer_declarator = handle_abstract_pointer_declarator(ctx, node, src);
                result += &abstract_pointer_declarator;
            },
            "abstract_function_declarator" => {
                let abstract_function_declarator = handle_abstract_function_declarator(ctx, node, src);
                result += &abstract_function_declarator;
            },
            "abstract_array_declarator" if !L::IS_CPP => {
                let abstract_array_declarator = handle_abstract_array_declarator(ctx, node, src);
                result += &abstract_array_declarator;
            },
            "qualified_identifier" if L::IS_CPP => {
                let qi = lang_node(ctx, node, src);
                result += &qi;
            },
            "pointer_type_declarator" if L::IS_CPP => {
                let ptd = lang_node(ctx, node, src);
                result += ptd.replacen("* ", "*", 1).as_str();
            },
            "(" => result += "(",
            ")" => result += ")",
            "," => result += ",",
            ";" => result += ";",
            _ => println!("You shouldn't be here (cpp abstract_parenthesized_declarator): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return result;
}

pub fn handle_preproc_defined<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "defined" => result += "defined",
            "(" => result += "(",
            ")" => result += ")",
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                let _ = write!(result, " {}", identifier);
            },
            _ => println!("You shouldn't be here (cpp preproc_defined): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    result = result.replace("( ", "(");
    return result;
}

pub fn handle_preproc_elif<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::new();
    let mut temp = String::new();
    let mut skip_until_byte: usize = 0;
    for node in root.children(&mut root.walk()) {
        if node.start_byte() < skip_until_byte {
            continue;
        }
        match node.grammar_name() {
            "#elif" => temp += "#elif ",
            "\n" => (),
            "binary_expression" => {
                let binary_expression = handle_binary_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &binary_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(binary_expression));
                }
            },
            "unary_expression" => {
                let unary_expression = handle_unary_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &unary_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(unary_expression));
                }
            },
            "parenthesized_expression" => {
                let parenthesized_expression = handle_parenthesized_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &parenthesized_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(parenthesized_expression));
                }
            },
            "identifier" => {
                let identifier = handle_identifier(ctx, node, src);
                if !temp.is_empty() {
                    temp += &identifier;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(identifier));
                }
            },
            "preproc_defined" => {
                let preproc_defined = handle_preproc_defined(ctx, node, src);
                if !temp.is_empty() {
                    temp += &preproc_defined;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(preproc_defined));
                }
            },
            "number_literal" => {
                let number_literal = handle_number_literal(node, src);
                if !temp.is_empty() {
                    temp += &number_literal;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(number_literal));
                }
            },
            "call_expression" => {
                let call_expression = handle_call_expression(ctx, node, src);
                if !temp.is_empty() {
                    temp += &call_expression;
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    parts.push(Cow::from(call_expression));
                }
            },
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_def));
            },
            "preproc_include" => parts.push(Cow::from(handle_preproc_include(node, src))),
            "preproc_if" => parts.push(Cow::from(handle_preproc_if(ctx, node, src))),
            "preproc_ifdef" => parts.push(Cow::from(handle_preproc_ifdef(ctx, node, src))),
            "preproc_elif" => parts.push(Cow::from(handle_preproc_elif(ctx, node, src))),
            "preproc_function_def" => {
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_function_def));
            },
            "preproc_else" => parts.push(Cow::from(handle_preproc_else(ctx, node, src))),
            "preproc_call" => parts.push(Cow::from(handle_preproc_call(ctx, node, src))),
            "expression_statement" => parts.push(Cow::from(handle_expression_statement(ctx, node, src))),
            "declaration" => parts.push(Cow::from(handle_declaration(ctx, node, src))),
            "field_declaration" => parts.push(Cow::from(format!("\t{}", handle_field_declaration(ctx, node, src)))),
            "function_definition" => parts.push(Cow::from(handle_function_definition(ctx, node, src))),
            "type_definition" => parts.push(Cow::from(handle_type_definition(ctx, node, src))),
            "return_statement" => parts.push(Cow::from(handle_return_statement(ctx, node, src))),
            "if_statement" => parts.push(Cow::from(handle_if_statement(ctx, node, src))),
            "for_statement" => parts.push(Cow::from(handle_for_statement(ctx, node, src))),
            "for_range_loop" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "while_statement" => parts.push(Cow::from(handle_while_statement(ctx, node, src))),
            "do_statement" => parts.push(Cow::from(handle_do_statement(ctx, node, src))),
            "switch_statement" => parts.push(Cow::from(handle_switch_statement(ctx, node, src))),
            "case_statement" => {
                let mut case_statement = handle_case_statement(ctx, node, src);
                case_statement = utils::remove_blank_lines(case_statement.split("\n").collect::<Vec<&str>>());
                parts.push(Cow::from(case_statement));
            },
            "compound_statement" => parts.push(Cow::from(handle_compound_statement(ctx, node, src))),
            "break_statement" => parts.push(Cow::Borrowed("break;")),
            "continue_statement" => parts.push(Cow::Borrowed("continue;")),
            "goto_statement" => parts.push(Cow::from(handle_goto_statement(ctx, node, src))),
            "labeled_statement" => parts.push(Cow::from(handle_labeled_statement(ctx, node, src))),
            "attributed_statement" => parts.push(Cow::from(handle_attributed_statement(ctx, node, src))),
            "class_specifier" => parts.push(Cow::from(format!("{};", lang_node(ctx, node, src).trim_end()))),
            "struct_specifier" => parts.push(Cow::from(format!("{};", handle_struct_specifier(ctx, node, src).trim_end()))),
            "union_specifier" => parts.push(Cow::from(format!("{};", handle_union_specifier(ctx, node, src).trim_end()))),
            "enum_specifier" => parts.push(Cow::from(format!("{};", handle_enum_specifier(ctx, node, src).trim_end()))),
            "alias_declaration" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "using_declaration" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "template_declaration" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "template_instantiation" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "linkage_specification" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "namespace_definition" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "namespace_alias_definition" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "static_assert_declaration" => parts.push(Cow::from(lang_node(ctx, node, src))),
            "access_specifier" => {
                let access_specifier = lang_node(ctx, node, src);
                if parts.len() > 1 {
                    parts.push(Cow::from(format!("\n{}", access_specifier)));
                } else {
                    parts.push(Cow::from(access_specifier));
                }
            },
            "enumerator" => parts.push(Cow::from(format!("\t{},", handle_enumerator(ctx, node, src)))),
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let has_semi = node
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    parts.push(Cow::Owned(format!("{};", macro_type_specifier)));
                } else {
                    parts.push(macro_type_specifier);
                }
            },
            "ERROR" => parts.push(Cow::from(handle_error(ctx, node, src))),
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                if !temp.is_empty() {
                    let _ = write!(temp, " {}", comment);
                    parts.push(Cow::from(temp));
                    temp = String::new();
                } else {
                    utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, false);
                }
            },
            "," => (),
            ";" => (),
            ":" => (),
            "::" => {
                if !node.is_missing() {
                    parts.push(Cow::Borrowed("::"));
                }
            },
            "}" => parts.push(Cow::Borrowed("}")),
            _ => println!("You shouldn't be here (cpp preproc_elif): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    return parts.join("\n");
}

pub fn handle_declaration_list<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut parts = Vec::<Cow<'_, str>>::with_capacity(root.child_count());
    let mut pending_incomplete_decl = false;
    let mut skip_until_byte: usize = 0;
    for node in root.children(&mut root.walk()) {
        if node.start_byte() < skip_until_byte {
            continue;
        }
        match node.grammar_name() {
            "{" => {
                pending_incomplete_decl = false;
                parts.push(Cow::Borrowed("{"));
            },
            "}" => {
                pending_incomplete_decl = false;
                parts.push(Cow::Borrowed("}"));
            },
            ";" => {
                if L::IS_CPP && pending_incomplete_decl && !node.is_missing() {
                    if let Some(last) = parts.last_mut() {
                        last.to_mut().push(';');
                    }
                    pending_incomplete_decl = false;
                }
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::push_comment_to_parts(&mut parts, &comment, node.start_byte(), src, false);
            },
            "declaration" => {
                let missing_semi = node_has_missing_semicolon(node);
                let mut declaration = handle_declaration(ctx, node, src);
                if !L::IS_CPP && declaration.contains(" *") {
                    declaration = utils::remove_pointer_spaces_owned(declaration);
                }
                if pending_incomplete_decl {
                    utils::merge_incomplete_decl_into_parts(&mut parts, &declaration);
                } else {
                    parts.push(Cow::from(declaration));
                }
                pending_incomplete_decl = missing_semi;
            },
            "function_definition" => {
                let function_definition = handle_function_definition(ctx, node, src);
                if pending_incomplete_decl {
                    utils::merge_incomplete_decl_into_parts(&mut parts, &format!("{}\n", function_definition));
                    pending_incomplete_decl = false;
                } else {
                    parts.push(Cow::from(format!("{}\n", function_definition)));
                }
            },
            "struct_specifier" => {
                let struct_specifier = handle_struct_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};\n", struct_specifier.trim_end())));
            },
            "union_specifier" => {
                let union_specifier = handle_union_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};\n", union_specifier.trim_end())));
            },
            "enum_specifier" => {
                let enum_specifier = handle_enum_specifier(ctx, node, src);
                parts.push(Cow::from(format!("{};\n", enum_specifier.trim_end())));
            },
            "class_specifier" => {
                let class_specifier = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("{};\n", class_specifier.trim_end())));
            },
            "template_declaration" => {
                let template_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(format!("{}\n", template_declaration)));
            },
            "template_instantiation" => {
                let template_instantiation = lang_node(ctx, node, src);
                parts.push(Cow::from(template_instantiation));
            },
            "type_definition" => {
                let td = handle_type_definition(ctx, node, src);
                if !L::IS_CPP && td.contains('{') {
                    parts.push(Cow::from(format!("{}\n", td)));
                } else {
                    parts.push(Cow::from(td));
                }
            },
            "alias_declaration" => {
                let alias_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(alias_declaration));
            },
            "using_declaration" => {
                let using_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(using_declaration));
            },
            "namespace_definition" => {
                let namespace_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_definition));
            },
            "namespace_alias_definition" => {
                let namespace_alias_definition = lang_node(ctx, node, src);
                parts.push(Cow::from(namespace_alias_definition));
            },
            "linkage_specification" => {
                let linkage_specification = lang_node(ctx, node, src);
                parts.push(Cow::from(linkage_specification));
            },
            "static_assert_declaration" => {
                let static_assert_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(static_assert_declaration));
            },
            "expression_statement" => {
                let expression_statement = handle_expression_statement(ctx, node, src);
                parts.push(Cow::from(expression_statement));
            },
            "preproc_include" => parts.push(Cow::from(handle_preproc_include(node, src))),
            "preproc_def" => {
                let (preproc_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_def));
            },
            "preproc_function_def" => {
                let (preproc_function_def, end_b) = utils::consume_define_node(node, src);
                skip_until_byte = end_b;
                parts.push(Cow::from(preproc_function_def));
            },
            "preproc_call" => parts.push(Cow::from(handle_preproc_call(ctx, node, src))),
            "preproc_ifdef" => {
                let preproc_ifdef = handle_preproc_ifdef(ctx, node, src);
                parts.push(Cow::from(preproc_ifdef));
            },
            "preproc_if" => {
                let preproc_if = handle_preproc_if(ctx, node, src);
                parts.push(Cow::from(preproc_if));
            },
            "preproc_elif" => {
                let preproc_elif = handle_preproc_elif(ctx, node, src);
                parts.push(Cow::from(preproc_elif));
            },
            "preproc_else" => {
                let preproc_else = handle_preproc_else(ctx, node, src);
                parts.push(Cow::from(preproc_else));
            },
            "friend_declaration" => {
                let friend_declaration = lang_node(ctx, node, src);
                parts.push(Cow::from(friend_declaration));
            },
            "if_statement" => {
                let if_statement = handle_if_statement(ctx, node, src);
                parts.push(Cow::from(if_statement));
            },
            "for_statement" => {
                let for_statement = handle_for_statement(ctx, node, src);
                parts.push(Cow::from(for_statement));
            },
            "for_range_loop" => {
                let for_range_loop = lang_node(ctx, node, src);
                parts.push(Cow::from(for_range_loop));
            },
            "while_statement" => {
                let while_statement = handle_while_statement(ctx, node, src);
                parts.push(Cow::from(while_statement));
            },
            "do_statement" => {
                let do_statement = handle_do_statement(ctx, node, src);
                parts.push(Cow::from(do_statement));
            },
            "switch_statement" => {
                let switch_statement = handle_switch_statement(ctx, node, src);
                parts.push(Cow::from(switch_statement));
            },
            "return_statement" => {
                let return_statement = handle_return_statement(ctx, node, src);
                parts.push(Cow::from(return_statement));
            },
            "attributed_statement" => {
                let attributed_statement = handle_attributed_statement(ctx, node, src);
                parts.push(Cow::from(attributed_statement));
            },
            "macro_type_specifier" if !L::IS_CPP => {
                let macro_type_specifier = lang_node(ctx, node, src);
                let has_semi = node
                    .next_sibling()
                    .map(|s| s.grammar_name() == ";" && !s.is_missing())
                    .unwrap_or(false);
                if has_semi {
                    parts.push(Cow::Owned(format!("{};", macro_type_specifier)));
                } else {
                    parts.push(macro_type_specifier);
                }
            },
            "ERROR" => {
                let error = handle_error(ctx, node, src);
                parts.push(Cow::from(error));
            },
            _ => println!("You shouldn't be here (cpp declaration_list): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let result = parts.join("\n");
    return result;
}

pub fn handle_attributed_statement<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut attrs = Vec::<Cow<'_, str>>::new();
    let mut stmt = String::new();
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "attribute_declaration" | "attribute_specifier" => {
                attrs.push(Cow::Borrowed(handle_attribute(node, src)));
            },
            "expression_statement" => stmt = handle_expression_statement(ctx, node, src),
            "return_statement" => stmt = handle_return_statement(ctx, node, src),
            "if_statement" => stmt = handle_if_statement(ctx, node, src),
            "switch_statement" => stmt = handle_switch_statement(ctx, node, src),
            "for_statement" => stmt = handle_for_statement(ctx, node, src),
            "for_range_loop" => stmt = lang_node(ctx, node, src).into_owned(),
            "while_statement" => stmt = handle_while_statement(ctx, node, src),
            "do_statement" => stmt = handle_do_statement(ctx, node, src),
            "compound_statement" => stmt = handle_inner_compound_statement(ctx, node, src),
            "break_statement" => stmt = "break;".to_string(),
            "continue_statement" => stmt = "continue;".to_string(),
            "goto_statement" => stmt = handle_goto_statement(ctx, node, src),
            "case_statement" => stmt = handle_case_statement(ctx, node, src),
            "labeled_statement" => stmt = handle_labeled_statement(ctx, node, src),
            "function_definition" => stmt = handle_block_function_definition(ctx, node, src),
            "attributed_statement" => stmt = handle_attributed_statement(ctx, node, src),
            "throw_statement" => stmt = lang_node(ctx, node, src).into_owned(),
            "try_statement" => stmt = lang_node(ctx, node, src).into_owned(),
            ";" => {
                if !stmt.ends_with(';') {
                    stmt += ";";
                }
            },
            "comment" => {
                let comment = handle_comment(ctx, node, src);
                utils::append_expr_comment(&mut stmt, &comment, node.start_byte(), node.end_byte(), src);
            },
            _ => println!("You shouldn't be here (cpp attributed_statement): {}: {}\n", node.grammar_name(), node.utf8_text(src.as_bytes()).unwrap_or("")),
        }
    }
    let attr_str = attrs.join(" ");
    let trimmed = stmt.trim();
    if trimmed.is_empty() || trimmed == ";" {
        format!("{};", attr_str)
    } else {
        format!("{} {}", attr_str, stmt)
    }
}

pub fn try_handle_common_expr<'a, L: AstLang>(ctx: &L, node: Node, src: &'a str) -> Option<Cow<'a, str>> {
    match node.grammar_name() {
        "identifier" | "field_identifier" | "type_identifier" => {
            Some(Cow::Borrowed(handle_identifier(ctx, node, src)))
        },
        "number_literal" => Some(Cow::Borrowed(handle_number_literal(node, src))),
        "char_literal" => Some(Cow::Borrowed(handle_char_literal(node, src))),
        "string_literal" => Some(handle_string_literal(ctx, node, src)),
        "concatenated_string" => Some(Cow::Owned(handle_concatenated_string(ctx, node, src))),
        "raw_string_literal" => Some(Cow::Borrowed(handle_raw_string_literal(node, src))),
        "true" => Some(Cow::Borrowed("true")),
        "false" => Some(Cow::Borrowed("false")),
        "this" => Some(Cow::Borrowed("this")),
        "null" => Some(Cow::Borrowed(ctx.handle_null(node, src))),
        "binary_expression" => Some(Cow::Owned(handle_binary_expression(ctx, node, src))),
        "unary_expression" => Some(Cow::Owned(handle_unary_expression(ctx, node, src))),
        "update_expression" => Some(handle_update_expression(node, src)),
        "call_expression" => Some(Cow::Owned(handle_call_expression(ctx, node, src))),
        "field_expression" => Some(Cow::Owned(handle_field_expression(ctx, node, src))),
        "subscript_expression" => Some(Cow::Owned(handle_subscript_expression(ctx, node, src))),
        "pointer_expression" => Some(Cow::Owned(handle_pointer_expression(ctx, node, src))),
        "parenthesized_expression" => Some(Cow::Owned(handle_parenthesized_expression(ctx, node, src))),
        "cast_expression" => Some(Cow::Owned(handle_cast_expression(ctx, node, src))),
        "conditional_expression" => Some(Cow::Owned(handle_conditional_expression(ctx, node, src))),
        "assignment_expression" => Some(Cow::Owned(handle_assignment_expression(ctx, node, src))),
        "comma_expression" => Some(Cow::Owned(handle_comma_expression(ctx, node, src))),
        "sizeof_expression" => Some(Cow::Owned(handle_sizeof_expression(ctx, node, src))),
        "alignof_expression" => Some(Cow::Owned(handle_alignof_expression(ctx, node, src))),
        "offsetof_expression" => Some(Cow::Owned(handle_offsetof_expression(ctx, node, src))),
        "compound_literal_expression" => Some(Cow::Owned(handle_compound_literal_expression(ctx, node, src))),
        "initializer_list" => Some(Cow::Owned(handle_initializer_list(ctx, node, src))),
        "preproc_defined" => Some(Cow::Owned(handle_preproc_defined(ctx, node, src))),
        "qualified_identifier"
        | "template_type"
        | "template_function"
        | "template_method"
        | "new_expression"
        | "delete_expression"
        | "lambda_expression"
        | "fold_expression"
        | "user_defined_literal"
        | "requires_expression"
        | "parameter_pack_expansion"
        | "generic_expression"
        | "decltype" => ctx.dispatch_node(node, src),
        "ERROR" => Some(Cow::Owned(handle_error(ctx, node, src))),
        _ => None,
    }
}

pub fn handle_alignof_expression<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        let g = node.grammar_name();
        match g {
            "alignof" | "_Alignof" | "__alignof__" | "__alignof" => result += g,
            "(" => result += "(",
            ")" => result += ")",
            "type_descriptor" => {
                let td = handle_type_descriptor(ctx, node, src);
                result += utils::remove_pointer_spaces(&td).as_str();
            },
            _ => {
                if let Some(expr) = try_handle_common_expr(ctx, node, src) {
                    result += &expr;
                } else {
                    result += node.utf8_text(src.as_bytes()).unwrap_or("");
                }
            },
        }
    }
    result
}

pub fn handle_alignas_qualifier<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        let g = node.grammar_name();
        match g {
            "alignas" | "_Alignas" => result += g,
            "(" => result += "(",
            ")" => result += ")",
            "..." => result += "...",
            "type_descriptor" => {
                let td = handle_type_descriptor(ctx, node, src);
                result += utils::remove_pointer_spaces(&td).as_str();
            },
            _ => {
                if let Some(expr) = try_handle_common_expr(ctx, node, src) {
                    result += &expr;
                } else {
                    result += node.utf8_text(src.as_bytes()).unwrap_or("");
                }
            },
        }
    }
    result
}

pub fn handle_noexcept<L: AstLang>(ctx: &L, root: Node, src: &str) -> String {
    if root.child_count() == 0 {
        return "noexcept".to_string();
    }
    let mut result = String::new();
    for node in root.children(&mut root.walk()) {
        let g = node.grammar_name();
        match g {
            "noexcept" => {
                if node.child_count() == 0 {
                    result += "noexcept";
                } else {
                    result += &handle_noexcept(ctx, node, src);
                }
            },
            "(" => result += "(",
            ")" => result += ")",
            _ => {
                if let Some(expr) = try_handle_common_expr(ctx, node, src) {
                    result += &expr;
                } else {
                    result += node.utf8_text(src.as_bytes()).unwrap_or("");
                }
            },
        }
    }
    result
}
