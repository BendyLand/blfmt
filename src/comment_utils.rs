use std::{borrow::Cow, sync::OnceLock};
use regex::Regex;
use tree_sitter::Node;

use crate::spacing_utils;

pub const COMMENT_OFFSET_SENTINEL: char = '\x01';
pub const COMMENT_COL0_SENTINEL: char = '\x02';

pub fn visual_col_width(ws: &str) -> usize {
    let mut col = 0usize;
    for ch in ws.chars() {
        if ch == '\t' {
            col += 4 - (col % 4);
        } else {
            col += 1;
        }
    }
    col
}

pub fn line_prefix_before(byte_idx: usize, src: &str) -> &str {
    let clamped = byte_idx.min(src.len());
    let prefix = &src[..clamped];
    match prefix.rfind('\n') {
        Some(nl) => &prefix[nl + 1..],
        None => prefix,
    }
}

pub fn trailing_comment_gap<'a>(start_byte: usize, src: &'a str) -> Option<&'a str> {
    let before = line_prefix_before(start_byte, src);
    if before.trim().is_empty() {
        return None;
    }
    let trimmed = before.trim_end_matches(|c: char| c == ' ' || c == '\t');
    Some(&before[trimmed.len()..])
}

pub fn has_code_after_on_line(end_byte: usize, src: &str) -> bool {
    let clamped = end_byte.min(src.len());
    let rest = &src[clamped..];
    let after = match rest.find('\n') {
        Some(nl) => &rest[..nl],
        None => rest,
    };
    !after.trim().is_empty()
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

pub fn is_valid_ref_sibling(is_cpp: bool, node: Node, src: &str) -> bool {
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
    ) || (is_cpp && g == "access_specifier")
        || g.starts_with("preproc_")
        || g.starts_with('#')
    {
        return false;
    }
    trailing_comment_gap(node.start_byte(), src).is_none()
}

pub fn find_comment_ref_byte(is_cpp: bool, root: Node, src: &str) -> (Option<usize>, bool) {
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
                if is_valid_ref_sibling(is_cpp, cur, src) {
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
        if is_valid_ref_sibling(is_cpp, sib, src) {
            return (Some(sib.start_byte()), false);
        }
        sib_opt = sib.next_sibling();
    }
    sib_opt = root.prev_sibling();
    while let Some(sib) = sib_opt {
        if is_valid_ref_sibling(is_cpp, sib, src) {
            return (Some(sib.start_byte()), false);
        }
        sib_opt = sib.prev_sibling();
    }
    (None, false)
}

pub fn has_same_line_trailing_comment_next(node: Node, src: &str) -> bool {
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
    !has_code_after_on_line(next.end_byte(), src)
}

pub fn format_standalone_comment_indent(
    raw: &str,
    comment_start_byte: usize,
    ref_start_byte: Option<usize>,
    src: &str,
    is_top_level: bool,
) -> String {
    if trailing_comment_gap(comment_start_byte, src).is_some() {
        return raw.to_string();
    }
    let comment_ws = line_prefix_before(comment_start_byte, src);
    let comment_col = visual_col_width(comment_ws);

    if is_top_level {
        if comment_col > 0 {
            return format!("{}{}{}", COMMENT_OFFSET_SENTINEL, comment_ws, raw);
        }
        return raw.to_string();
    }

    let Some(ref_byte) = ref_start_byte else {
        if comment_col == 0 {
            return raw
                .split('\n')
                .map(|l| format!("{}{}", COMMENT_COL0_SENTINEL, l))
                .collect::<Vec<_>>()
                .join("\n");
        }
        return raw.to_string();
    };

    let ref_ws = line_prefix_before(ref_byte, src);
    // Only compare if ref_ws really is pure leading indentation
    if !ref_ws.trim().is_empty() {
        return raw.to_string();
    }
    let ref_col = visual_col_width(ref_ws);

    if comment_col == ref_col {
        return raw.to_string();
    }

    if comment_col == 0 && ref_col > 0 {
        return raw
            .split('\n')
            .map(|l| format!("{}{}", COMMENT_COL0_SENTINEL, l))
            .collect::<Vec<_>>()
            .join("\n");
    }

    if comment_col > ref_col {
        let extra_ws: Cow<'_, str> = if comment_ws.starts_with(ref_ws) {
            Cow::Borrowed(&comment_ws[ref_ws.len()..])
        } else {
            Cow::Owned(" ".repeat(comment_col - ref_col))
        };
        let mut lines_iter = raw.split('\n');
        let mut out_lines = Vec::<String>::new();
        if let Some(first) = lines_iter.next() {
            out_lines.push(format!("{}{}{}", COMMENT_OFFSET_SENTINEL, extra_ws, first));
        }
        for sub in lines_iter {
            let sub_rest = if sub.starts_with(ref_ws) {
                &sub[ref_ws.len()..]
            } else {
                sub
            };
            out_lines.push(format!("{}{}", COMMENT_OFFSET_SENTINEL, sub_rest));
        }
        return out_lines.join("\n");
    }

    raw.to_string()
}

pub fn attach_trailing_comment(
    target: &mut String,
    gap: &str,
    comment: &str,
    ensure_nl_for_line_comment: bool,
) {
    let mut nl_count = 0usize;
    while target.ends_with('\n') {
        target.pop();
        nl_count += 1;
    }
    while target.ends_with(' ') || target.ends_with('\t') {
        target.pop();
    }
    let clean_comment = comment
        .trim_start_matches(COMMENT_OFFSET_SENTINEL)
        .trim_start_matches(COMMENT_COL0_SENTINEL);
    target.push_str(gap);
    target.push_str(clean_comment);
    if nl_count > 0 {
        for _ in 0..nl_count {
            target.push('\n');
        }
    } else if ensure_nl_for_line_comment && clean_comment.trim_start().starts_with("//") {
        target.push('\n');
    }
}

pub fn append_comment_to_result(
    result: &mut String,
    comment: &str,
    start_byte: usize,
    src: &str,
    standalone_prefix: &str,
    standalone_suffix: &str,
    ensure_nl_for_line_comment: bool,
) -> bool {
    if !result.trim().is_empty() {
        if let Some(gap) = trailing_comment_gap(start_byte, src) {
            attach_trailing_comment(result, gap, comment, ensure_nl_for_line_comment);
            return true;
        }
    }
    result.push_str(standalone_prefix);
    result.push_str(comment);
    result.push_str(standalone_suffix);
    false
}

pub fn push_comment_to_parts<'a>(
    parts: &mut Vec<Cow<'a, str>>,
    comment: &str,
    start_byte: usize,
    src: &str,
    indent_with_tab: bool,
) -> bool {
    if let Some(last) = parts.last_mut() {
        if !last.trim().is_empty() {
            if let Some(gap) = trailing_comment_gap(start_byte, src) {
                attach_trailing_comment(last.to_mut(), gap, comment, false);
                return true;
            }
        }
    }
    if indent_with_tab {
        parts.push(Cow::Owned(spacing_utils::add_all_leading_tabs(comment)));
    } else {
        parts.push(Cow::Owned(comment.to_string()));
    }
    false
}

pub fn push_expr_comment<'a>(
    parts: &mut Vec<Cow<'a, str>>,
    comment: &str,
    start_byte: usize,
    end_byte: usize,
    src: &str,
) {
    let clean_trim = comment
        .trim_start_matches(COMMENT_OFFSET_SENTINEL)
        .trim_start_matches(COMMENT_COL0_SENTINEL)
        .trim_start();
    let is_line_comment = clean_trim.starts_with("//");
    let has_after = has_code_after_on_line(end_byte, src);

    if let Some(gap) = trailing_comment_gap(start_byte, src) {
        if let Some(last) = parts.last_mut() {
            let s = last.to_mut();
            while s.ends_with(' ') || s.ends_with('\t') {
                s.pop();
            }
            s.push_str(gap);
            s.push_str(comment);
            if is_line_comment || !has_after {
                s.push_str("\n\t");
            }
            return;
        }
    }

    // Standalone comment inside an expression/header
    if let Some(last) = parts.last_mut() {
        if last.ends_with("\n\t") || last.ends_with('\n') {
            let s = last.to_mut();
            while s.ends_with('\t') || s.ends_with(' ') {
                s.pop();
            }
            s.push_str(comment);
            if is_line_comment || !has_after {
                s.push_str("\n\t");
            }
            return;
        }
    }
    if is_line_comment || !has_after {
        parts.push(Cow::Owned(format!("\n{}\n\t", comment)));
    } else {
        parts.push(Cow::Owned(format!("\n{}", comment)));
    }
}

pub fn join_expr_parts<'a>(parts: &[Cow<'a, str>]) -> String {
    let mut out = String::new();
    for part in parts {
        if part.is_empty() {
            continue;
        }
        if !out.is_empty()
            && !out.ends_with('\n')
            && !out.ends_with('\t')
            && !out.ends_with(' ')
            && !part.starts_with('\n')
        {
            out.push(' ');
        }
        out.push_str(part);
    }
    out
}

pub fn push_tail_comment<'a>(
    parts: &mut Vec<Cow<'a, str>>,
    force_newline_next: &mut bool,
    comment: &str,
    start_byte: usize,
    end_byte: usize,
    src: &str,
) {
    let clean_comment = comment
        .trim_start_matches(COMMENT_OFFSET_SENTINEL)
        .trim_start_matches(COMMENT_COL0_SENTINEL);
    let is_line_comment = clean_comment.trim_start().starts_with("//");
    let has_after = has_code_after_on_line(end_byte, src);

    if !*force_newline_next {
        if let Some(gap) = trailing_comment_gap(start_byte, src) {
            if let Some(last) = parts.last_mut() {
                let s = last.to_mut();
                while s.ends_with(' ') || s.ends_with('\t') {
                    s.pop();
                }
                s.push_str(gap);
                s.push_str(clean_comment);
                *force_newline_next = is_line_comment || !has_after;
                return;
            }
        }
    }

    parts.push(Cow::Owned(format!("\n{}", comment)));
    *force_newline_next = is_line_comment || !has_after;
}

pub fn push_tail_clause<'a>(
    parts: &mut Vec<Cow<'a, str>>,
    force_newline_next: &mut bool,
    clause: String,
) {
    if *force_newline_next {
        parts.push(Cow::Owned(format!("\n{}", clause)));
        *force_newline_next = false;
    } else {
        parts.push(Cow::Owned(clause));
    }
}

pub fn append_expr_comment(
    result: &mut String,
    comment: &str,
    start_byte: usize,
    end_byte: usize,
    src: &str,
) {
    let clean_trim = comment
        .trim_start_matches(COMMENT_OFFSET_SENTINEL)
        .trim_start_matches(COMMENT_COL0_SENTINEL)
        .trim_start();
    let is_line_comment = clean_trim.starts_with("//");
    let has_after = has_code_after_on_line(end_byte, src);

    if let Some(gap) = trailing_comment_gap(start_byte, src) {
        if !result.trim().is_empty() {
            while result.ends_with(' ') || result.ends_with('\t') {
                result.pop();
            }
            result.push_str(gap);
            result.push_str(comment);
            if is_line_comment || !has_after {
                result.push_str("\n\t");
            } else if matches!(src.as_bytes().get(end_byte), Some(b' ' | b'\t')) {
                result.push(' ');
            }
            return;
        }
    }

    if !is_line_comment && !clean_trim.contains('\n') && has_after {
        result.push_str(clean_trim);
        if matches!(src.as_bytes().get(end_byte), Some(b' ' | b'\t')) {
            result.push(' ');
        }
        return;
    }

    while result.ends_with(' ') || result.ends_with('\t') {
        result.pop();
    }
    if !result.ends_with('\n') {
        result.push('\n');
    }
    result.push_str(comment);
    if is_line_comment || !has_after {
        result.push_str("\n\t");
    }
}

pub fn append_param_comment(
    result: &mut String,
    comment: &str,
    start_byte: usize,
    end_byte: usize,
    src: &str,
) {
    let clean_trim = comment
        .trim_start_matches(COMMENT_OFFSET_SENTINEL)
        .trim_start_matches(COMMENT_COL0_SENTINEL)
        .trim_start();
    let is_line_comment = clean_trim.starts_with("//");
    if !is_line_comment && !clean_trim.contains('\n') {
        if let Some(gap) = trailing_comment_gap(start_byte, src) {
            while result.ends_with(' ') || result.ends_with('\t') {
                result.pop();
            }
            if !gap.is_empty() && !result.ends_with('(') {
                result.push(' ');
            }
            result.push_str(clean_trim);
            if matches!(src.as_bytes().get(end_byte), Some(b' ' | b'\t')) {
                result.push(' ');
            }
            return;
        }
    }
    append_expr_comment(result, comment, start_byte, end_byte, src);
}

pub fn strip_trailing_comment(line: &str) -> &str {
    if !line.contains("//") && !line.contains("/*") {
        return line;
    }
    let bytes = line.as_bytes();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut i = 0usize;
    let mut last_code_end = 0usize;
    let mut comment_start: Option<usize> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            last_code_end = i;
            continue;
        }
        if b == b'\\' && (in_string || in_char) {
            escaped = true;
            i += 1;
            last_code_end = i;
            continue;
        }
        if b == b'"' && !in_char {
            in_string = !in_string;
            i += 1;
            last_code_end = i;
            continue;
        }
        if b == b'\'' && !in_string {
            in_char = !in_char;
            i += 1;
            last_code_end = i;
            continue;
        }
        if !in_string && !in_char && i + 1 < bytes.len() && b == b'/' {
            if bytes[i + 1] == b'/' {
                return line[..i].trim_end();
            }
            if bytes[i + 1] == b'*' {
                let start = i;
                i += 2;
                let mut closed = false;
                while i + 1 < bytes.len() {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return line[..start].trim_end();
                }
                if comment_start.is_none() {
                    comment_start = Some(start);
                }
                continue;
            }
        }
        if !b.is_ascii_whitespace() {
            comment_start = None;
            last_code_end = i + 1;
        }
        i += 1;
    }

    if let Some(cs) = comment_start {
        line[..cs].trim_end()
    } else {
        let _ = last_code_end;
        line
    }
}

pub(crate) fn has_unclosed_block_comment(line: &str) -> bool {
    if !line.contains("/*") {
        return false;
    }
    let bytes = line.as_bytes();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if b == b'\\' && (in_string || in_char) {
            escaped = true;
            i += 1;
            continue;
        }
        if b == b'"' && !in_char {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if b == b'\'' && !in_string {
            in_char = !in_char;
            i += 1;
            continue;
        }
        if !in_string && !in_char && i + 1 < bytes.len() && b == b'/' {
            if bytes[i + 1] == b'/' {
                return false;
            }
            if bytes[i + 1] == b'*' {
                i += 2;
                let mut closed = false;
                while i + 1 < bytes.len() {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return true;
                }
                continue;
            }
        }
        i += 1;
    }
    false
}

pub fn line_trimmed_for_comment_check(line: &str) -> &str {
    line.trim_start()
        .trim_start_matches(COMMENT_OFFSET_SENTINEL)
        .trim_start_matches(COMMENT_COL0_SENTINEL)
        .trim_start()
}

fn line_is_function_def(line: &str, pattern: &Regex) -> bool {
    pattern.is_match(line)
}

fn line_is_doc_comment(line: &str) -> bool {
    line.trim_start().starts_with('*') && line.contains("*/")
}

fn find_next_function_def(remaining_lines: &[&str], pattern: &Regex) -> i32 {
    for (i, line) in remaining_lines.iter().enumerate() {
        if line_is_function_def(line, pattern) {
            return i as i32;
        }
    }
    -1
}

fn find_next_doc_comment(remaining_lines: &[&str]) -> i32 {
    for (i, line) in remaining_lines.iter().enumerate() {
        if line.trim_start().starts_with('*') && line.contains("*/") {
            return i as i32;
        }
    }
    -1
}

fn doc_comment_fn_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(\w+\s+)+\w+\(.*\)\s*;?\s*$").unwrap())
}

pub(crate) fn ensure_proper_doc_comment_spacing(file: &mut String) {
    if !file.contains("*/") {
        return;
    }
    let updated = {
        let lines: Vec<&str> = file.trim().lines().collect();
        let mut result: Vec<&str> = Vec::with_capacity(lines.len());
        let mut changed = false;
        for (i, &line) in lines.iter().enumerate() {
            if i > 0 && i + 1 < lines.len() && line.trim().is_empty() && line_is_doc_comment(lines[i - 1]) {
                if line_is_function_def(lines[i + 1], doc_comment_fn_regex()) {
                    changed = true;
                    continue;
                }
            }
            result.push(line);
        }
        if !changed {
            None
        } else {
            let mut out = result.join("\n");
            out.truncate(out.trim_end().len());
            out.push('\n');
            Some(out)
        }
    };
    if let Some(s) = updated {
        *file = s;
    }
}
