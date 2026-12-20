use std::borrow::Cow;
use tree_sitter::Node;

use crate::ast::{self, AstLang};
use crate::{comment_utils, init_utils, spacing_utils};

pub enum ControlTailItem {
    Comment(String, usize, usize),
    Clause(String),
}

pub fn node_has_missing_semicolon(root: Node) -> bool {
    for child in root.children(&mut root.walk()) {
        if child.grammar_name() == ";" && child.is_missing() {
            return true;
        }
    }
    false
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

pub fn is_declaration_specifier<L: AstLang>(node: Node) -> bool {
    if L::IS_CPP {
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
    }
}

pub fn is_typeof_keyword(s: &str) -> bool {
    matches!(s, "typeof" | "__typeof__" | "__typeof" | "typeof_unqual")
}

pub fn append_glued_decl_part<'a>(
    parts: &mut [Cow<'a, str>],
    seen_declarator: bool,
    current_decl: &mut [Cow<'a, str>],
    specifiers: &mut [Cow<'a, str>],
    suffix: &str,
) {
    if let Some(last) = parts.last_mut() {
        *last = Cow::Owned(format!("{}{}", last, suffix));
    }
    if seen_declarator {
        if let Some(last) = current_decl.last_mut() {
            *last = Cow::Owned(format!("{}{}", last, suffix));
        }
    } else if let Some(last) = specifiers.last_mut() {
        *last = Cow::Owned(format!("{}{}", last, suffix));
    }
}

pub fn try_split_multi_declarators<'a, L: AstLang>(
    specifiers: &[Cow<'a, str>],
    declarators: &[Cow<'a, str>],
) -> Option<String> {
    if declarators.len() <= 1 {
        return None;
    }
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
    if !all_decls_balanced {
        return None;
    }
    let mut lines = Vec::<String>::with_capacity(declarators.len());
    for decl in declarators {
        let mut line = format!("{} {};", spec_str, decl);
        line = spacing_utils::remove_unnecessary_spaces_owned(line);
        if line.contains(" *") {
            line = spacing_utils::remove_pointer_spaces_owned(line);
        }
        if L::IS_CPP && line.contains(" &") {
            line = spacing_utils::remove_reference_spaces_owned(line);
        }
        lines.push(line);
    }
    Some(lines.join("\n"))
}

pub fn finalize_declaration_text<L: AstLang>(parts: &[Cow<'_, str>]) -> String {
    let mut result = parts.join(" ");
    if result.contains(" ,") {
        result = spacing_utils::remove_whitespace_before_commas(&result);
    }
    result = spacing_utils::remove_unnecessary_spaces_owned(result);
    if L::IS_CPP && result.contains("= \t[") {
        let idx = result.find("= \t[").unwrap();
        result.remove(idx + 2);
    }
    if result.contains(" *") {
        result = spacing_utils::remove_pointer_spaces_owned(result);
    }
    if L::IS_CPP {
        if result.contains(" &") {
            result = spacing_utils::remove_reference_spaces_owned(result);
        }
        if result.contains("::") && !result.contains("operator") {
            result = spacing_utils::remove_object_constructor_space(&result);
        }
    }
    result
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
            comment_utils::push_expr_comment(&mut parts, comment, *start_b, *end_b, src);
        }
        if !body_str.is_empty() {
            parts.push(Cow::Borrowed(body_str));
        }
        return comment_utils::join_expr_parts(&parts);
    }

    let mut out = format!("{} {{", header);
    for (comment, start_b, _end_b) in mid_comments {
        if !out.contains('\n') {
            if let Some(gap) = comment_utils::trailing_comment_gap(*start_b, src) {
                let clean = comment
                    .trim_start_matches(comment_utils::COMMENT_OFFSET_SENTINEL)
                    .trim_start_matches(comment_utils::COMMENT_COL0_SENTINEL);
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
                    .trim_start_matches(comment_utils::COMMENT_OFFSET_SENTINEL)
                    .trim_start_matches(comment_utils::COMMENT_COL0_SENTINEL);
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
        out.push_str(&spacing_utils::add_all_leading_tabs(&clean_lines));
    }
    out.push('\n');
    out.push_str(&spacing_utils::add_all_leading_tabs(body_str));
    out.push_str("\n}");
    out
}

pub fn append_control_tail_items(
    first: String,
    tail_items: Vec<ControlTailItem>,
    src: &str,
) -> String {
    if tail_items.is_empty() {
        return first;
    }
    let mut all = Vec::<Cow<'_, str>>::with_capacity(1 + tail_items.len());
    all.push(Cow::Owned(first));
    let mut force_newline_next = false;
    for item in tail_items {
        match item {
            ControlTailItem::Comment(comment, start_b, end_b) => {
                comment_utils::push_tail_comment(
                    &mut all,
                    &mut force_newline_next,
                    &comment,
                    start_b,
                    end_b,
                    src,
                );
            },
            ControlTailItem::Clause(clause) => {
                comment_utils::push_tail_clause(&mut all, &mut force_newline_next, clause);
            },
        }
    }
    comment_utils::join_expr_parts(&all)
}

pub fn format_do_while_body(
    body_kind: &str,
    body_str: &str,
    pre_body_comments: &[(String, usize, usize)],
    post_body_comments: Vec<(String, usize, usize)>,
    cond_parts: &[Cow<'_, str>],
    has_semi: bool,
    src: &str,
) -> String {
    let cond_str = comment_utils::join_expr_parts(cond_parts);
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
        let mut braced = format_control_flow_body("do", pre_body_comments, "for_statement", body_str, false, src);
        if !post_body_comments.is_empty() {
            if let Some(stripped) = braced.strip_suffix("\n}") {
                let mut inner = stripped.to_string();
                for (comment, _start_b, _end_b) in &post_body_comments {
                    inner.push('\n');
                    inner.push_str(&spacing_utils::add_all_leading_tabs(comment));
                }
                inner.push_str("\n}");
                braced = inner;
            }
        }
        return format!("{} while {}{}", braced, cond_str, semi_str);
    }

    let mut do_body = if !pre_body_comments.is_empty() && body_kind == "compound_statement" && body_str.starts_with("{\n") {
        let mut head = "do {".to_string();
        for (comment, start_b, _end_b) in pre_body_comments {
            if !head.contains('\n') {
                if let Some(gap) = comment_utils::trailing_comment_gap(*start_b, src) {
                    let clean = comment
                        .trim_start_matches(comment_utils::COMMENT_OFFSET_SENTINEL)
                        .trim_start_matches(comment_utils::COMMENT_COL0_SENTINEL);
                    head.push_str(gap);
                    head.push_str(clean);
                    continue;
                }
            }
            head.push('\n');
            head.push_str(&spacing_utils::add_all_leading_tabs(comment));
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
        comment_utils::push_tail_comment(&mut all, &mut force_newline_next, &comment, start_b, end_b, src);
    }
    comment_utils::push_tail_clause(
        &mut all,
        &mut force_newline_next,
        format!("while {}{}", cond_str, semi_str),
    );
    comment_utils::join_expr_parts(&all)
}

pub fn try_format_for_loop_body<L: AstLang>(
    ctx: &L,
    root: Node,
    vec: &[Cow<'_, str>],
    ignore_semi_body: bool,
    src: &str,
) -> Option<String> {
    if vec.len() < 2 {
        return None;
    }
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
                mid_comments.push((
                    ast::handle_comment(ctx, node, src),
                    node.start_byte(),
                    node.end_byte(),
                ));
            }
        } else {
            last_body_kind = node.grammar_name();
        }
    }
    let body_str = vec.last()?;
    if !last_body_kind.is_empty()
        && last_body_kind != "compound_statement"
        && !(ignore_semi_body && last_body_kind == ";")
    {
        return Some(format_control_flow_body(
            &vec[0],
            &mid_comments,
            last_body_kind,
            body_str,
            false,
            src,
        ));
    }
    None
}

pub fn append_error_token(result: &mut String, error: &str, end_byte: usize, src: &str) {
    if result
        .chars()
        .last()
        .map(|c| c.is_ascii_alphanumeric() || c == '_')
        .unwrap_or(false)
        && error
            .chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric() || c == '_')
            .unwrap_or(false)
    {
        result.push(' ');
    }
    if error.trim() == "typename" {
        result.push_str("typename ");
        return;
    }
    result.push_str(error);
    let followed_by_spaced_token = matches!(
        src.as_bytes().get(end_byte),
        Some(b' ' | b'\t' | b'\n' | b'\r')
    ) && {
        let next_non_ws = src.as_bytes()[end_byte..]
            .iter()
            .copied()
            .find(|b| !b.is_ascii_whitespace());
        !matches!(next_non_ws, None | Some(b',' | b')' | b']' | b';'))
    };
    if (error.ends_with("typename") || followed_by_spaced_token) && !result.ends_with(' ') {
        result.push(' ');
    }
}

pub fn normalize_inline_error_chunk(error: &str) -> String {
    let mut collapsed = String::with_capacity(error.len());
    for word in error.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    let spaced = spacing_utils::ensure_space_after_char_owned(collapsed, ',');
    if spaced.contains(" ,") {
        spacing_utils::remove_whitespace_before_commas(&spaced)
    } else {
        spaced
    }
}

pub fn tighten_error_member_access(mut s: String) -> String {
    if s.contains("->") && (s.contains(" ->") || s.contains("-> ")) {
        s = s.replace(" -> ", "->").replace(" ->", "->").replace("-> ", "->");
    }
    s
}

pub fn is_standalone_statement_macro_token(tok: &str) -> bool {
    if tok.len() < 3 || matches!(tok, "NULL" | "TRUE" | "FALSE" | "EOF") {
        return false;
    }
    let first = tok.chars().next().unwrap_or(' ');
    if !(first.is_ascii_uppercase() || first == '_') {
        return false;
    }
    let mut has_upper = false;
    for c in tok.chars() {
        if c.is_ascii_uppercase() {
            has_upper = true;
        } else if !(c.is_ascii_digit() || c == '_') {
            return false;
        }
    }
    has_upper
}

pub fn merge_incomplete_decl_into_parts<'a>(parts: &mut Vec<Cow<'a, str>>, continuation: &str) {
    if let Some(last) = parts.last_mut() {
        let s = last.to_mut();
        let mut nl_count = 0usize;
        while s.ends_with('\n') {
            s.pop();
            nl_count += 1;
        }
        while s.ends_with(' ') || s.ends_with('\t') {
            s.pop();
        }
        s.push(' ');
        s.push_str(continuation.trim_start());
        for _ in 0..nl_count {
            s.push('\n');
        }
    } else {
        parts.push(Cow::Owned(continuation.to_string()));
    }
}

pub fn merge_incomplete_decl_into_result(result: &mut String, continuation: &str) {
    let mut nl_count = 0usize;
    while result.ends_with('\n') {
        result.pop();
        nl_count += 1;
    }
    while result.ends_with(' ') || result.ends_with('\t') {
        result.pop();
    }
    result.push(' ');
    result.push_str(continuation.trim_start());
    for _ in 0..nl_count {
        result.push('\n');
    }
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

    let (close_brace_b, semi_b) =
        init_utils::find_matching_brace_and_semi(src, open_brace_b, root.end_byte())?;
    let init_raw = &src[open_brace_b..=close_brace_b];
    if !init_utils::has_embedded_preproc_directive(init_raw) {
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
                        let fmt_decl = ast::handle_declaration(ctx, inner, &wrapped_decl);
                        if let Some(stripped) = fmt_decl.strip_suffix(" 0;") {
                            parsed_head = Some(stripped.to_string());
                        }
                        break;
                    }
                }
                break;
            }
        }
        parsed_head.unwrap_or_else(|| normalize_inline_error_chunk(head_trimmed))
    };

    let init_formatted = init_utils::format_preproc_initializer_list(init_raw);
    let mut full_decl =
        spacing_utils::add_all_leading_tabs(&format!("{} {};", head_formatted, init_formatted));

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
            || (trimmed_same.starts_with("/*")
                && trimmed_same.ends_with("*/")
                && !trimmed_same[2..trimmed_same.len() - 2].contains("*/"))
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
    let formatted_compound = ast::handle_compound_statement(ctx, compound, &wrapped);
    let inner = formatted_compound
        .strip_prefix("{\n")
        .unwrap_or(&formatted_compound)
        .strip_suffix('}')
        .unwrap_or(&formatted_compound);
    Some((format!("{}\n{}", full_decl, inner), end_idx))
}

pub fn try_split_leading_statement_macro<L: AstLang>(
    ctx: &L,
    children: &[Node],
    idx: usize,
    src: &str,
) -> Option<(String, usize)> {
    let node = children[idx];
    if node.start_position().row >= node.end_position().row {
        return None;
    }
    if comment_utils::trailing_comment_gap(node.start_byte(), src).is_some() {
        return None;
    }
    let span = &src[node.start_byte()..node.end_byte()];
    let rel_nl = span.find('\n')?;
    let first_line = &span[..rel_nl];
    let macro_tok = comment_utils::strip_trailing_comment(first_line).trim();
    if !is_standalone_statement_macro_token(macro_tok) {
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
            if nxt_txt == "else"
                || nxt_txt.starts_with("else ")
                || nxt_txt.starts_with("else\t")
                || nxt_txt.starts_with("else{")
            {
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

    let formatted_compound = ast::handle_compound_statement(ctx, compound, &wrapped);
    let inner = formatted_compound
        .strip_prefix("{\n")
        .unwrap_or(&formatted_compound)
        .strip_suffix('}')
        .unwrap_or(&formatted_compound);
    let first_formatted = first_line.trim();
    Some((format!("\t{}\n{}", first_formatted, inner), end_idx))
}

pub fn try_consume_error_else_macro_loop<L: AstLang>(
    ctx: &L,
    error_txt: &str,
    children: &[Node],
    idx: usize,
    src: &str,
) -> Option<(String, usize)> {
    let trimmed = error_txt.trim();
    if let Some(after_else) = trimmed.strip_prefix("else") {
        if after_else.starts_with(char::is_whitespace)
            && idx < children.len()
            && children[idx].grammar_name() == "compound_statement"
        {
            let macro_hdr = normalize_inline_error_chunk(after_else.trim());
            if macro_hdr.ends_with(')') {
                let body_str = ast::handle_inner_compound_statement(ctx, children[idx], src);
                let inner_loop = format_control_flow_body(
                    &macro_hdr,
                    &[],
                    "compound_statement",
                    &body_str,
                    false,
                    src,
                );
                let else_block =
                    format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
                return Some((spacing_utils::add_all_leading_tabs(&else_block), idx + 1));
            }
        }
    }
    if trimmed == "else" && idx < children.len() && children[idx].grammar_name() == "function_definition" {
        let inner_loop = ast::handle_block_function_definition(ctx, children[idx], src);
        if inner_loop.contains('{') {
            let else_block =
                format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
            return Some((spacing_utils::add_all_leading_tabs(&else_block), idx + 1));
        }
    }
    if trimmed != "else" || idx + 1 >= children.len() || children[idx + 1].grammar_name() != "compound_statement" {
        return None;
    }
    let hdr_node = children[idx];
    let macro_hdr = match hdr_node.grammar_name() {
        "declaration" if node_has_missing_semicolon(hdr_node) => {
            ast::handle_declaration(ctx, hdr_node, src)
        },
        "expression_statement" if node_has_missing_semicolon(hdr_node) => {
            ast::handle_expression_statement(ctx, hdr_node, src)
        },
        "macro_type_specifier" if !L::IS_CPP => ast::lang_node(ctx, hdr_node, src).into_owned(),
        _ => return None,
    };
    if !macro_hdr.trim_end().ends_with(')') {
        return None;
    }
    let body_str = ast::handle_inner_compound_statement(ctx, children[idx + 1], src);
    let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &body_str, false, src);
    let else_block = format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src);
    Some((spacing_utils::add_all_leading_tabs(&else_block), idx + 2))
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
                inner_macro = Some(ast::handle_expression_statement(ctx, ch, src));
            },
            "declaration" if node_has_missing_semicolon(ch) => {
                inner_macro = Some(ast::handle_declaration(ctx, ch, src));
            },
            _ => {},
        }
    }
    if let Some(if_ch) = nested_if {
        let fmt_if = ast::handle_if_statement(ctx, if_ch, src);
        let attached = try_attach_trailing_macro_loop_body(ctx, if_ch, &fmt_if, body_node, src)?;
        return Some(format!("else {}", attached));
    }
    let macro_hdr = inner_macro?;
    if !macro_hdr.trim_end().ends_with(')') {
        return None;
    }
    let inner_body = ast::handle_inner_compound_statement(ctx, body_node, src);
    let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &inner_body, false, src);
    Some(format_control_flow_body("else", &[], "for_statement", &inner_loop, false, src))
}

pub fn try_attach_trailing_macro_loop_body<L: AstLang>(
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
                header_parts.push(Cow::Owned(ast::handle_parenthesized_expression(ctx, ch, src)));
            },
            "condition_clause" if !seen_cond => {
                seen_cond = true;
                header_parts.push(ast::lang_node(ctx, ch, src));
            },
            "else_clause" => {
                else_node_opt = Some(ch);
            },
            "expression_statement" if seen_cond && node_has_missing_semicolon(ch) => {
                inner_macro = Some(ast::handle_expression_statement(ctx, ch, src));
            },
            "declaration" if seen_cond && node_has_missing_semicolon(ch) => {
                inner_macro = Some(ast::handle_declaration(ctx, ch, src));
            },
            _ => {},
        }
    }
    if let Some(else_node) = else_node_opt {
        let attached_else = try_attach_trailing_macro_loop_to_else(ctx, else_node, body_node, src)?;
        let raw_else = ast::handle_else_clause(ctx, else_node, src);
        let prefix = formatted_ctrl.strip_suffix(&raw_else)?.trim_end();
        return Some(format!("{}\n{}", prefix, attached_else));
    }
    let macro_hdr = inner_macro?;
    if !macro_hdr.trim_end().ends_with(')') {
        return None;
    }
    let outer_hdr = header_parts.join(" ");
    let inner_body = ast::handle_inner_compound_statement(ctx, body_node, src);
    let inner_loop = format_control_flow_body(&macro_hdr, &[], "compound_statement", &inner_body, false, src);
    Some(format_control_flow_body(&outer_hdr, &[], "for_statement", &inner_loop, false, src))
}

pub fn try_format_block_macro_loop<L: AstLang>(
    ctx: &L,
    root: Node,
    src: &str,
) -> Option<String> {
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
    if !has_compound {
        return None;
    }
    if let (Some(f), Some(s)) = (first_non_comment, second_non_comment) {
        if f.grammar_name() == "identifier"
            && f.utf8_text(src.as_bytes()).unwrap_or("").trim() == "else"
            && matches!(s.grammar_name(), "function_declarator" | "macro_type_specifier")
        {
            let mut header = String::new();
            let mut body_str = String::new();
            for node in root.children(&mut root.walk()) {
                match node.grammar_name() {
                    "function_declarator" => header += &ast::handle_function_declarator(ctx, node, src),
                    "macro_type_specifier" => header += &ast::lang_node(ctx, node, src),
                    "compound_statement" => {
                        body_str = ast::handle_inner_compound_statement(ctx, node, src);
                    },
                    _ => {},
                }
            }
            let inner_loop =
                format_control_flow_body(&header, &[], "compound_statement", &body_str, false, src);
            return Some(format_control_flow_body(
                "else",
                &[],
                "for_statement",
                &inner_loop,
                false,
                src,
            ));
        }
    }
    let is_macro_loop = match (first_non_comment, second_non_comment) {
        (Some(f), _)
            if f.grammar_name() == "function_declarator" || f.grammar_name() == "macro_type_specifier" =>
        {
            true
        },
        (Some(f), Some(s))
            if f.grammar_name() == "identifier"
                && (s.grammar_name() == "parenthesized_declarator"
                    || s.grammar_name() == "function_declarator")
                && f.end_byte() == s.start_byte() =>
        {
            true
        },
        _ => false,
    };
    if !is_macro_loop {
        return None;
    }
    let mut header = String::new();
    let mut mid_comments = Vec::<(String, usize, usize)>::new();
    let mut body_str = String::new();
    let mut seen_decl = false;
    let mut seen_body = false;
    for node in root.children(&mut root.walk()) {
        match node.grammar_name() {
            "function_declarator" => {
                header += &ast::handle_function_declarator(ctx, node, src);
                seen_decl = true;
            },
            "macro_type_specifier" => {
                header += &ast::lang_node(ctx, node, src);
                seen_decl = true;
            },
            "identifier" => {
                header += ast::handle_identifier(ctx, node, src);
            },
            "parenthesized_declarator" => {
                header += &ast::handle_parenthesized_declarator(ctx, node, src);
                seen_decl = true;
            },
            "compound_statement" => {
                body_str = ast::handle_inner_compound_statement(ctx, node, src);
                seen_body = true;
            },
            "comment" => {
                let comment = ast::handle_comment(ctx, node, src);
                if seen_decl && !seen_body {
                    mid_comments.push((comment, node.start_byte(), node.end_byte()));
                } else {
                    comment_utils::append_expr_comment(
                        &mut header,
                        &comment,
                        node.start_byte(),
                        node.end_byte(),
                        src,
                    );
                }
            },
            _ => {},
        }
    }
    Some(format_control_flow_body(
        &header,
        &mid_comments,
        "compound_statement",
        &body_str,
        false,
        src,
    ))
}

pub fn try_format_cpp_bool_template_call<L: AstLang>(
    ctx: &L,
    root: Node,
    src: &str,
) -> Option<String> {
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
        "identifier" => Cow::Borrowed(ast::handle_identifier(ctx, callee, src)),
        "qualified_identifier" => ast::lang_node(ctx, callee, src),
        "field_expression" => Cow::Owned(ast::handle_field_expression(ctx, callee, src)),
        _ => return None,
    };
    let targ_str: Cow<'_, str> = match targ.grammar_name() {
        "true" => Cow::Borrowed("true"),
        "false" => Cow::Borrowed("false"),
        "number_literal" => Cow::Borrowed(ast::handle_number_literal(targ, src)),
        "identifier" => Cow::Borrowed(ast::handle_identifier(ctx, targ, src)),
        "qualified_identifier" => ast::lang_node(ctx, targ, src),
        _ => return None,
    };
    let args_str = ast::handle_parenthesized_expression(ctx, rhs, src);
    Some(format!("{}<{}>{}", callee_str, targ_str, args_str))
}
