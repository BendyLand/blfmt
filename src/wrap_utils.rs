use std::borrow::Cow;

use crate::comment_utils::{
    has_unclosed_block_comment, line_trimmed_for_comment_check, strip_trailing_comment,
};
use crate::spacing_utils::{count_leading_chars, last_word};
use crate::style_utils::Style;

fn display_width(line: &str) -> usize {
    if line.is_ascii() {
        let tabs = line.bytes().filter(|&b| b == b'\t').count();
        return line.len() + tabs * 3;
    }
    let mut col = 0;
    for c in line.chars() {
        if c == '\t' {
            col += 4;
        } else {
            col += 1;
        }
    }
    col
}


fn is_clean_paren_suffix(s: &str) -> bool {
    if s.is_empty() || s == ";" || s == "," || s == "{}" {
        return true;
    }
    let has_term = s.ends_with(';') || s.ends_with("{}");
    let without_term = s
        .strip_suffix(';')
        .or_else(|| s.strip_suffix("{}"))
        .unwrap_or(s)
        .trim();
    if without_term.is_empty() {
        return true;
    }
    if without_term.contains('{') || without_term.contains('[') {
        return false;
    }
    if without_term.starts_with("const")
        || without_term.starts_with("override")
        || without_term.starts_with("final")
        || without_term.starts_with("noexcept")
        || without_term.starts_with("->")
        || without_term == "= 0"
        || without_term == "= default"
        || without_term == "= delete"
    {
        return true;
    }
    // Trailing attribute macro on a function declaration/definition, e.g. `) _PRINTF_FORMAT_ATTRIBUTE_2_0;` or `) _PRINTF_FORMAT_ATTRIBUTE_2_0 {}`
    if has_term {
        let first_ch = without_term.chars().next().unwrap_or(' ');
        let has_expr_ops = without_term.contains("&&")
            || without_term.contains("||")
            || without_term.contains("==")
            || without_term.contains("!=")
            || without_term.contains('?')
            || without_term.contains('+');
        if (first_ch == '_' || first_ch.is_ascii_alphabetic()) && !has_expr_ops {
            return true;
        }
    }
    false
}

fn split_top_level_args(chars: &[char]) -> Vec<String> {
    let mut args = Vec::<String>::new();
    let mut current = String::new();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut angle_depth = 0usize;
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            current.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            current.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            current.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            current.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < chars.len() && c == '/' && chars[i + 1] == '*' {
                current.push('/');
                current.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        current.push('*');
                        current.push('/');
                        i += 2;
                        break;
                    }
                    current.push(chars[i]);
                    i += 1;
                }
                continue;
            }
            match c {
                '(' => paren_depth += 1,
                ')' => paren_depth = paren_depth.saturating_sub(1),
                '[' => bracket_depth += 1,
                ']' => bracket_depth = bracket_depth.saturating_sub(1),
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '<' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                    let prev_is_ident = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
                    let next_c = chars.get(i + 1).copied();
                    if prev_is_ident && next_c != Some('<') && next_c != Some('=') && last_word(&current) != "operator" {
                        angle_depth += 1;
                    }
                }
                '>' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth > 0 => {
                    if !(i > 0 && chars[i - 1] == '-') {
                        angle_depth = angle_depth.saturating_sub(1);
                    }
                }
                ',' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth == 0 => {
                    let trimmed = current.trim().to_string();
                    if !trimmed.is_empty() {
                        args.push(trimmed);
                    }
                    current.clear();
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        current.push(c);
        i += 1;
    }

    let trimmed = current.trim().to_string();
    if !trimmed.is_empty() {
        args.push(trimmed);
    }
    args
}

pub(crate) fn split_top_level_args_slices(s: &str) -> Vec<&str> {
    let bytes = s.as_bytes();
    let n = bytes.len();
    let mut args = Vec::<&str>::new();
    let mut seg_start = 0usize;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut angle_depth = 0usize;
    let mut i = 0usize;

    while i < n {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += if b.is_ascii() {
                1
            } else {
                s[i..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1)
            };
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
        if !in_string && !in_char {
            if i + 1 < n && b == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < n {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match b {
                b'(' => paren_depth += 1,
                b')' => paren_depth = paren_depth.saturating_sub(1),
                b'[' => bracket_depth += 1,
                b']' => bracket_depth = bracket_depth.saturating_sub(1),
                b'{' => brace_depth += 1,
                b'}' => brace_depth = brace_depth.saturating_sub(1),
                b'<' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                    let prev_is_ident = i > 0
                        && (bytes[i - 1].is_ascii_alphanumeric()
                            || bytes[i - 1] == b'_'
                            || (!bytes[i - 1].is_ascii()
                                && s[..i].chars().next_back().map(|ch| ch.is_alphanumeric()).unwrap_or(false)));
                    let next_b = bytes.get(i + 1).copied();
                    if prev_is_ident
                        && next_b != Some(b'<')
                        && next_b != Some(b'=')
                        && last_word(&s[seg_start..i]) != "operator"
                    {
                        angle_depth += 1;
                    }
                }
                b'>' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth > 0 => {
                    if !(i > 0 && bytes[i - 1] == b'-') {
                        angle_depth = angle_depth.saturating_sub(1);
                    }
                }
                b',' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth == 0 => {
                    let trimmed = s[seg_start..i].trim();
                    if !trimmed.is_empty() {
                        args.push(trimmed);
                    }
                    seg_start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }

    let trimmed = s[seg_start..].trim();
    if !trimmed.is_empty() {
        args.push(trimmed);
    }
    args
}

fn has_top_level_logical_op(code: &str) -> bool {
    if !code.contains(" && ") && !code.contains(" || ") {
        return false;
    }
    let bytes = code.as_bytes();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += if b.is_ascii() {
                1
            } else {
                code[i..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1)
            };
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
        if !in_string && !in_char {
            if i + 1 < bytes.len() && b == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match b {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'|' | b'&'
                    if depth == 0
                        && i > 0
                        && i + 2 < bytes.len()
                        && bytes[i - 1] == b' '
                        && bytes[i + 1] == b
                        && bytes[i + 2] == b' ' =>
                {
                    return true;
                }
                _ => {}
            }
        }
        i += 1;
    }
    false
}

fn try_split_concatenated_strings(line: &str, base_tabs: usize) -> Option<Vec<String>> {
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];
    let trimmed = code_part.trim_start();
    if !trimmed.starts_with('"') {
        return None;
    }

    let chars: Vec<char> = trimmed.chars().collect();
    let mut segments = Vec::<String>::new();
    let mut i = 0usize;

    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        if chars[i] == ',' || chars[i] == ';' {
            if i + 1 == chars.len() {
                if let Some(last) = segments.last_mut() {
                    last.push(chars[i]);
                }
                break;
            }
            return None;
        }
        if chars[i] != '"' {
            return None;
        }
        let mut lit = String::new();
        lit.push('"');
        i += 1;
        let mut escaped = false;
        let mut closed = false;
        while i < chars.len() {
            let c = chars[i];
            lit.push(c);
            i += 1;
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if c == '"' {
                closed = true;
                break;
            }
        }
        if !closed {
            return None;
        }
        segments.push(lit);
    }

    if segments.len() < 2 {
        return None;
    }

    let indent = "\t".repeat(base_tabs);
    let mut out: Vec<String> = segments
        .into_iter()
        .map(|seg| format!("{}{}", indent, seg))
        .collect();
    if !trailing_comment.is_empty() {
        if let Some(last) = out.last_mut() {
            last.push_str(trailing_comment);
        }
    }
    Some(out)
}

fn try_expand_paren_call(line: &str, target_len: usize, rec_depth: usize) -> Option<Vec<String>> {
    let base_tabs = line.chars().take_while(|&c| c == '\t').count();
    let base_indent = "\t".repeat(base_tabs);
    let arg_indent = "\t".repeat(base_tabs + 1);

    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];

    let chars: Vec<char> = code_part.chars().collect();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut current_open: Option<usize> = None;
    let mut candidates = Vec::<(usize, usize)>::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < chars.len() && c == '/' && chars[i + 1] == '*' {
                i += 2;
                while i + 1 < chars.len() {
                    if chars[i] == '*' && chars[i + 1] == '/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match c {
                '[' => bracket_depth += 1,
                ']' => bracket_depth = bracket_depth.saturating_sub(1),
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '(' => {
                    if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 {
                        current_open = Some(i);
                    }
                    paren_depth += 1;
                }
                ')' => {
                    if paren_depth == 1 && bracket_depth == 0 && brace_depth == 0 {
                        if let Some(open_idx) = current_open.take() {
                            candidates.push((open_idx, i));
                        }
                    }
                    paren_depth = paren_depth.saturating_sub(1);
                }
                _ => {}
            }
        }
        i += 1;
    }

    for (open_idx, close_idx) in candidates {
        if open_idx == 0 {
            continue;
        }
        let prev_c = chars[open_idx - 1];
        let before_str: String = chars[..open_idx].iter().collect();
        let prev_w = last_word(&before_str);
        if matches!(
            prev_w,
            "if" | "while" | "for" | "switch" | "catch" | "sizeof" | "alignof" | "return" | "case" | "delete" | "throw"
        ) {
            continue;
        }
        let is_call_like_open = prev_c.is_alphanumeric()
            || matches!(prev_c, '_' | '>' | ')' | ']')
            || (before_str.contains("operator") && !prev_c.is_whitespace());
        if !is_call_like_open {
            continue;
        }

        let after_close_raw: String = chars[close_idx + 1..].iter().collect();
        if !is_clean_paren_suffix(after_close_raw.trim()) {
            continue;
        }

        let args = split_top_level_args(&chars[open_idx + 1..close_idx]);
        if args.is_empty() {
            continue;
        }

        let prefix_with_open: String = chars[..=open_idx].iter().collect();
        if args.len() == 1 {
            let arg0 = &args[0];
            let worthwhile = display_width(&prefix_with_open) <= target_len
                && (display_width(arg0) > 12 || arg0.contains('"') || arg0.contains('('));
            if !worthwhile {
                continue;
            }
        }

        let mut out = Vec::<String>::new();
        out.push(prefix_with_open);
        for (idx, arg) in args.iter().enumerate() {
            let suffix = if idx + 1 < args.len() { "," } else { "" };
            let arg_line = format!("{}{}{}", arg_indent, arg, suffix);
            if rec_depth < 4 && display_width(strip_trailing_comment(&arg_line)) > target_len {
                out.extend(wrap_single_long_line_depth(&arg_line, target_len, rec_depth + 1));
            } else {
                out.push(arg_line);
            }
        }
        out.push(format!("{}{}){}{}", base_indent, "", after_close_raw, trailing_comment));
        return Some(out);
    }

    None
}

fn find_control_flow_cond_parens(chars: &[char]) -> Option<(usize, usize)> {
    let n = chars.len();
    let mut i = 0usize;
    while i < n && chars[i].is_whitespace() {
        i += 1;
    }
    if i < n && chars[i] == '}' {
        i += 1;
        while i < n && chars[i].is_whitespace() {
            i += 1;
        }
    }

    let read_word = |start: usize| -> (&str, usize) {
        let mut end = start;
        while end < n && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
            end += 1;
        }
        let s: String = chars[start..end].iter().collect();
        // Match against static keywords so we don't need to return a borrowed String
        let kw = match s.as_str() {
            "if" => "if",
            "else" => "else",
            "while" => "while",
            "constexpr" => "constexpr",
            _ => "",
        };
        (kw, end)
    };

    let (w1, mut pos) = read_word(i);
    if w1 == "else" {
        while pos < n && chars[pos].is_whitespace() {
            pos += 1;
        }
        let (w2, pos2) = read_word(pos);
        if w2 != "if" {
            return None;
        }
        pos = pos2;
    } else if w1 != "if" && w1 != "while" {
        return None;
    }

    while pos < n && chars[pos].is_whitespace() {
        pos += 1;
    }
    if w1 == "if" || w1 == "else" {
        let (w_ce, pos_ce) = read_word(pos);
        if w_ce == "constexpr" {
            pos = pos_ce;
            while pos < n && chars[pos].is_whitespace() {
                pos += 1;
            }
        }
    }

    if pos >= n || chars[pos] != '(' {
        return None;
    }
    let open_idx = pos;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut k = open_idx;
    while k < n {
        let c = chars[k];
        if escaped {
            escaped = false;
            k += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            k += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            k += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            k += 1;
            continue;
        }
        if !in_string && !in_char {
            if k + 1 < n && c == '/' && chars[k + 1] == '*' {
                k += 2;
                while k + 1 < n {
                    if chars[k] == '*' && chars[k + 1] == '/' {
                        k += 2;
                        break;
                    }
                    k += 1;
                }
                continue;
            }
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((open_idx, k));
                }
            }
        }
        k += 1;
    }
    None
}

fn align_trailing_logical_ops(lines: &mut [String], target_len: usize) {
    let mut op_lines: Vec<(usize, String, &'static str, usize)> = Vec::new();
    for (idx, l) in lines.iter().enumerate() {
        let op = if l.ends_with(" &&") {
            Some("&&")
        } else if l.ends_with(" ||") {
            Some("||")
        } else {
            None
        };
        if let Some(op_str) = op {
            let prefix = l[..l.len() - 3].trim_end().to_string();
            let pre_w = display_width(&prefix);
            op_lines.push((idx, prefix, op_str, pre_w));
        }
    }
    if op_lines.len() < 2 {
        return;
    }
    let max_pre_w = op_lines.iter().map(|(_, _, _, w)| *w).max().unwrap_or(0);
    if max_pre_w + 3 > target_len {
        return;
    }
    for (idx, prefix, op_str, pre_w) in op_lines {
        let pad = " ".repeat(max_pre_w - pre_w + 1);
        lines[idx] = format!("{}{}{}", prefix, pad, op_str);
    }
}

fn try_wrap_conditional_groups(line: &str, target_len: usize, rec_depth: usize) -> Option<Vec<String>> {
    if !line.contains(" && ") && !line.contains(" || ") {
        return None;
    }
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    if !code_part.contains(" && ") && !code_part.contains(" || ") {
        return None;
    }
    let trailing_comment = &line[code_part.len()..];
    let trimmed_code = code_part.trim_start();
    if trimmed_code.starts_with("template ") || trimmed_code.starts_with("template<") {
        return None;
    }

    let base_tabs = line.chars().take_while(|&c| c == '\t').count();
    let cont_indent = "\t".repeat(base_tabs + 1);
    let chars: Vec<char> = code_part.chars().collect();
    let (scan_start, scan_end) = match find_control_flow_cond_parens(&chars) {
        Some((open_idx, close_idx)) => (open_idx + 1, close_idx),
        None => (0, chars.len()),
    };
    if scan_start >= scan_end {
        return None;
    }

    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut min_comma_depth: Option<usize> = None;
    let mut min_ternary_depth: Option<usize> = None;
    let mut logic_ops: Vec<(usize, usize)> = Vec::new();
    let mut i = scan_start;

    while i < scan_end {
        let c = chars[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < scan_end && c == '/' && chars[i + 1] == '*' {
                i += 2;
                while i + 1 < scan_end {
                    if chars[i] == '*' && chars[i + 1] == '/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match c {
                '(' => paren_depth += 1,
                ')' => paren_depth = paren_depth.saturating_sub(1),
                '[' => bracket_depth += 1,
                ']' => bracket_depth = bracket_depth.saturating_sub(1),
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                ',' if brace_depth == 0 && bracket_depth == 0 => {
                    min_comma_depth = Some(match min_comma_depth {
                        Some(d) => d.min(paren_depth),
                        None => paren_depth,
                    });
                }
                '?' if brace_depth == 0
                    && bracket_depth == 0
                    && i > scan_start
                    && i + 1 < scan_end
                    && chars[i - 1] == ' '
                    && chars[i + 1] == ' ' =>
                {
                    min_ternary_depth = Some(match min_ternary_depth {
                        Some(d) => d.min(paren_depth),
                        None => paren_depth,
                    });
                }
                '&' | '|'
                    if brace_depth == 0
                        && bracket_depth == 0
                        && i > scan_start
                        && i + 2 < scan_end
                        && chars[i - 1] == ' '
                        && chars[i + 1] == c
                        && chars[i + 2] == ' '
                        && chars[scan_start..i].iter().any(|ch| !ch.is_whitespace()) =>
                {
                    logic_ops.push((i, paren_depth));
                }
                _ => {}
            }
        }
        i += 1;
    }

    if logic_ops.is_empty() {
        return None;
    }
    let min_d = logic_ops.iter().map(|&(_, d)| d).min().unwrap();
    if min_d > 1 {
        return None;
    }
    if let Some(cd) = min_comma_depth {
        if cd <= min_d {
            return None;
        }
    }
    if let Some(td) = min_ternary_depth {
        if td < min_d {
            return None;
        }
    }

    let outer_ops: Vec<usize> = logic_ops
        .iter()
        .filter(|&&(_, d)| d == min_d)
        .map(|&(pos, _)| pos)
        .collect();
    if outer_ops.is_empty() {
        return None;
    }
    let has_compound_subgroup = logic_ops.iter().any(|&(_, d)| d > min_d);

    let mut clauses: Vec<(String, Option<&'static str>)> = Vec::with_capacity(outer_ops.len() + 1);
    for (k, &op_pos) in outer_ops.iter().enumerate() {
        let op_str = if chars[op_pos] == '&' { "&&" } else { "||" };
        if k == 0 {
            let first_seg: String = chars[..op_pos].iter().collect();
            clauses.push((first_seg.trim_end().to_string(), Some(op_str)));
        } else {
            let prev_end = outer_ops[k - 1] + 2;
            let mid_seg: String = chars[prev_end..op_pos].iter().collect();
            clauses.push((mid_seg.trim().to_string(), Some(op_str)));
        }
    }
    let last_start = *outer_ops.last().unwrap() + 2;
    let last_seg: String = chars[last_start..].iter().collect();
    clauses.push((last_seg.trim().to_string(), None));

    let mut packed_lines = Vec::<String>::new();
    if has_compound_subgroup {
        for (k, (seg, op)) in clauses.iter().enumerate() {
            let prefix = if k == 0 { "" } else { cont_indent.as_str() };
            let formatted = match op {
                Some(op_s) => format!("{}{} {}", prefix, seg, op_s),
                None => format!("{}{}", prefix, seg),
            };
            packed_lines.push(formatted);
        }
    } else {
        let mut cur_line = match clauses[0].1 {
            Some(op_s) => format!("{} {}", clauses[0].0, op_s),
            None => clauses[0].0.clone(),
        };
        for (seg, op) in clauses.iter().skip(1) {
            let piece = match op {
                Some(op_s) => format!("{} {}", seg, op_s),
                None => seg.clone(),
            };
            let candidate = format!("{} {}", cur_line, piece);
            if display_width(&candidate) <= target_len {
                cur_line = candidate;
            } else {
                packed_lines.push(cur_line);
                cur_line = format!("{}{}", cont_indent, piece);
            }
        }
        packed_lines.push(cur_line);
    }

    if packed_lines.len() < 2 {
        return None;
    }

    let mut out_lines = Vec::<String>::new();
    for pl in packed_lines {
        if rec_depth < 4 && display_width(&pl) > target_len {
            out_lines.extend(wrap_single_long_line_depth(&pl, target_len, rec_depth + 1));
        } else {
            out_lines.push(pl);
        }
    }

    if rec_depth == 0 {
        align_trailing_logical_ops(&mut out_lines, target_len);
    }

    if !trailing_comment.is_empty() {
        if let Some(last) = out_lines.last_mut() {
            last.push_str(trailing_comment);
        }
    }

    Some(out_lines)
}

fn try_expand_brace_initializer(line: &str, target_len: usize, rec_depth: usize) -> Option<Vec<String>> {
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];
    if !code_part.ends_with("};") {
        return None;
    }

    let bytes = code_part.as_bytes();
    let n = bytes.len();
    if n < 5 {
        return None;
    }
    let close_brace_idx = n - 2; // byte index of `}` in `};`

    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut eq_brace_open: Option<usize> = None;
    let mut matching_close: Option<usize> = None;
    let mut i = 0usize;

    while i < n {
        let b = bytes[i];
        if escaped {
            escaped = false;
            i += if b.is_ascii() {
                1
            } else {
                code_part[i..].chars().next().map(|ch| ch.len_utf8()).unwrap_or(1)
            };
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
        if !in_string && !in_char {
            if i + 1 < n && b == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < n {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match b {
                b'(' => paren_depth += 1,
                b')' => paren_depth = paren_depth.saturating_sub(1),
                b'[' => bracket_depth += 1,
                b']' => bracket_depth = bracket_depth.saturating_sub(1),
                b'=' if eq_brace_open.is_none()
                    && paren_depth == 0
                    && bracket_depth == 0
                    && brace_depth == 0 =>
                {
                    let prev_ok = i == 0 || !matches!(bytes[i - 1], b'=' | b'!' | b'<' | b'>');
                    let next_ok = i + 1 < n && bytes[i + 1] != b'=';
                    if prev_ok && next_ok {
                        let mut k = i + 1;
                        while k < n {
                            if bytes[k].is_ascii_whitespace() {
                                k += 1;
                            } else if !bytes[k].is_ascii() {
                                let ch = code_part[k..].chars().next().unwrap_or('x');
                                if ch.is_whitespace() {
                                    k += ch.len_utf8();
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                        if k < n && bytes[k] == b'{' {
                            eq_brace_open = Some(k);
                        }
                    }
                }
                b'{' => brace_depth += 1,
                b'}' => {
                    brace_depth = brace_depth.saturating_sub(1);
                    if eq_brace_open.is_some() && brace_depth == 0 && matching_close.is_none() {
                        matching_close = Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }

    let open_brace_idx = eq_brace_open?;
    if matching_close != Some(close_brace_idx) || open_brace_idx + 1 >= close_brace_idx {
        return None;
    }

    let elems = split_top_level_args_slices(&code_part[open_brace_idx + 1..close_brace_idx]);
    if elems.is_empty() {
        return None;
    }

    let prefix_with_brace = &code_part[..=open_brace_idx];
    if elems[0].starts_with('{') {
        let first_inline_width = display_width(prefix_with_brace) + display_width(elems[0]) + 1;
        if first_inline_width <= target_len {
            return None;
        }
    }

    let base_tabs = line.bytes().take_while(|&b| b == b'\t').count();
    let elem_indent = "\t".repeat(base_tabs + 1);
    let indent_w = (base_tabs + 1) * 4;

    let mut packed_lines = Vec::<String>::new();
    packed_lines.push(prefix_with_brace.to_string());

    let mut cur_line = String::new();
    let mut cur_w = 0usize;
    for (idx, &elem) in elems.iter().enumerate() {
        let suffix = if idx + 1 < elems.len() { "," } else { "};" };
        let piece_w = display_width(elem) + suffix.len();
        if cur_line.is_empty() {
            cur_line = String::with_capacity(target_len.max(elem_indent.len() + elem.len() + suffix.len()) + 16);
            cur_line.push_str(&elem_indent);
            cur_line.push_str(elem);
            cur_line.push_str(suffix);
            cur_w = indent_w + piece_w;
        } else if cur_w + 1 + piece_w <= target_len {
            cur_line.push(' ');
            cur_line.push_str(elem);
            cur_line.push_str(suffix);
            cur_w += 1 + piece_w;
        } else {
            packed_lines.push(cur_line);
            cur_line = String::with_capacity(target_len.max(elem_indent.len() + elem.len() + suffix.len()) + 16);
            cur_line.push_str(&elem_indent);
            cur_line.push_str(elem);
            cur_line.push_str(suffix);
            cur_w = indent_w + piece_w;
        }
    }
    if !cur_line.is_empty() {
        packed_lines.push(cur_line);
    }

    let mut out_lines = Vec::<String>::with_capacity(packed_lines.len());
    for pl in packed_lines {
        if rec_depth < 4 && display_width(&pl) > target_len {
            out_lines.extend(wrap_single_long_line_depth(&pl, target_len, rec_depth + 1));
        } else {
            out_lines.push(pl);
        }
    }

    if !trailing_comment.is_empty() {
        if let Some(last) = out_lines.last_mut() {
            last.push_str(trailing_comment);
        }
    }

    Some(out_lines)
}

fn try_wrap_template_declaration(line: &str, target_len: usize, rec_depth: usize) -> Option<Vec<String>> {
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];
    let trimmed_code = code_part.trim_start();
    if !(trimmed_code.starts_with("template ") || trimmed_code.starts_with("template<")) {
        return None;
    }

    let chars: Vec<char> = code_part.chars().collect();
    let n = chars.len();
    let base_tabs = line.chars().take_while(|&c| c == '\t').count();
    let base_indent = "\t".repeat(base_tabs);
    let cont_indent = "\t".repeat(base_tabs + 1);

    let mut idx = 0usize;
    while idx < n && chars[idx].is_whitespace() {
        idx += 1;
    }
    // Skip "template"
    idx += "template".len();
    while idx < n && chars[idx].is_whitespace() {
        idx += 1;
    }
    if idx >= n || chars[idx] != '<' {
        return None;
    }
    let tmpl_open_idx = idx;

    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut angle_depth = 0usize;
    let mut tmpl_close_idx: Option<usize> = None;
    let mut top_commas: Vec<usize> = Vec::new();
    let mut i = tmpl_open_idx;

    while i < n {
        let c = chars[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < n && c == '/' && chars[i + 1] == '*' {
                i += 2;
                while i + 1 < n {
                    if chars[i] == '*' && chars[i + 1] == '/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match c {
                '(' => paren_depth += 1,
                ')' => paren_depth = paren_depth.saturating_sub(1),
                '[' => bracket_depth += 1,
                ']' => bracket_depth = bracket_depth.saturating_sub(1),
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '<' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                    if i > tmpl_open_idx && i + 1 < n && chars[i + 1] == '<' {
                        i += 2;
                        continue;
                    }
                    angle_depth += 1;
                }
                '>' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                    if i > 0 && chars[i - 1] == '-' {
                        i += 1;
                        continue;
                    }
                    angle_depth = angle_depth.saturating_sub(1);
                    if angle_depth == 0 {
                        tmpl_close_idx = Some(i);
                        break;
                    }
                }
                ',' if angle_depth == 1
                    && paren_depth == 0
                    && bracket_depth == 0
                    && brace_depth == 0 =>
                {
                    top_commas.push(i);
                }
                _ => {}
            }
        }
        i += 1;
    }

    let close_idx = tmpl_close_idx?;
    let after_tmpl_raw: String = chars[close_idx + 1..].iter().collect();
    let after_tmpl = after_tmpl_raw.trim_start();

    // Case A: `template <...> decl` exceeds column limit -> break right after `template <...>` at `base_indent`
    if !after_tmpl.is_empty() {
        let tmpl_line: String = chars[..=close_idx].iter().collect();
        let decl_line = format!("{}{}{}", base_indent, after_tmpl, trailing_comment);
        let mut out_lines = Vec::<String>::new();
        if rec_depth < 4 && display_width(&tmpl_line) > target_len {
            out_lines.extend(wrap_single_long_line_depth(&tmpl_line, target_len, rec_depth + 1));
        } else {
            out_lines.push(tmpl_line);
        }
        if rec_depth < 4 && display_width(strip_trailing_comment(&decl_line)) > target_len {
            out_lines.extend(wrap_single_long_line_depth(&decl_line, target_len, rec_depth + 1));
        } else {
            out_lines.push(decl_line);
        }
        return Some(out_lines);
    }

    // Case B: `template <...>` alone exceeds column limit -> wrap at top-level template parameter commas
    if top_commas.is_empty() {
        return None;
    }

    let prefix_open: String = chars[..=tmpl_open_idx].iter().collect();
    let mut params: Vec<String> = Vec::with_capacity(top_commas.len() + 1);
    let mut seg_start = tmpl_open_idx + 1;
    for &c_pos in &top_commas {
        let seg: String = chars[seg_start..c_pos].iter().collect();
        params.push(seg.trim().to_string());
        seg_start = c_pos + 1;
    }
    let last_seg: String = chars[seg_start..close_idx].iter().collect();
    params.push(last_seg.trim().to_string());

    let mut packed = Vec::<String>::new();
    let mut cur_line = String::new();
    for (k, param) in params.iter().enumerate() {
        let suffix = if k + 1 < params.len() { "," } else { ">" };
        let piece = format!("{}{}", param, suffix);
        if k == 0 {
            cur_line = format!("{}{}", prefix_open, piece);
        } else {
            let candidate = format!("{} {}", cur_line, piece);
            if display_width(&candidate) <= target_len {
                cur_line = candidate;
            } else {
                packed.push(cur_line);
                cur_line = format!("{}{}", cont_indent, piece);
            }
        }
    }
    if !cur_line.is_empty() {
        packed.push(cur_line);
    }
    if packed.len() < 2 {
        return None;
    }
    if !trailing_comment.is_empty() {
        if let Some(last) = packed.last_mut() {
            last.push_str(trailing_comment);
        }
    }
    Some(packed)
}

pub(crate) fn find_braceless_ctrl_header_split(chars: &[char]) -> Option<usize> {
    let n = chars.len();
    let mut i = 0usize;
    while i < n && chars[i].is_whitespace() {
        i += 1;
    }
    let started_with_close_brace = if i < n && chars[i] == '}' {
        i += 1;
        while i < n && chars[i].is_whitespace() {
            i += 1;
        }
        true
    } else {
        false
    };

    let read_ident = |start: usize| -> (String, usize) {
        let mut end = start;
        while end < n && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
            end += 1;
        }
        (chars[start..end].iter().collect(), end)
    };

    let (w1, mut pos) = read_ident(i);
    if w1.is_empty() {
        return None;
    }
    if started_with_close_brace && w1 != "else" {
        return None;
    }

    let is_macro_loop = w1 != "else" && w1 != "if" && w1 != "for" && w1 != "while" && w1.contains("for_each");
    if w1 == "else" {
        let after_else = pos;
        while pos < n && chars[pos].is_whitespace() {
            pos += 1;
        }
        let (w2, pos2) = read_ident(pos);
        if w2 != "if" {
            // Plain `else body;`
            return Some(after_else);
        }
        pos = pos2;
    } else if w1 != "if" && w1 != "for" && w1 != "while" && !is_macro_loop {
        return None;
    }

    while pos < n && chars[pos].is_whitespace() {
        pos += 1;
    }
    if w1 == "if" || w1 == "else" {
        let (w_ce, pos_ce) = read_ident(pos);
        if w_ce == "constexpr" {
            pos = pos_ce;
            while pos < n && chars[pos].is_whitespace() {
                pos += 1;
            }
        }
    }

    if pos >= n || chars[pos] != '(' {
        return None;
    }

    let mut depth = 0usize;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut k = pos;
    while k < n {
        let c = chars[k];
        if escaped {
            escaped = false;
            k += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            k += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            k += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            k += 1;
            continue;
        }
        if !in_string && !in_char {
            if k + 1 < n && c == '/' && chars[k + 1] == '*' {
                k += 2;
                while k + 1 < n {
                    if chars[k] == '*' && chars[k + 1] == '/' {
                        k += 2;
                        break;
                    }
                    k += 1;
                }
                continue;
            }
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if is_macro_loop {
                        let mut b_idx = k + 1;
                        while b_idx < n && chars[b_idx].is_whitespace() {
                            b_idx += 1;
                        }
                        let starts_stmt = b_idx < n
                            && (chars[b_idx].is_ascii_alphabetic() || chars[b_idx] == '_');
                        if !starts_stmt {
                            return None;
                        }
                    }
                    return Some(k + 1);
                }
            }
        }
        k += 1;
    }
    None
}

fn try_expand_braceless_do_while(
    line: &str,
    target_len: usize,
    rec_depth: usize,
    style: Style,
) -> Option<Vec<String>> {
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];
    let trimmed = code_part.trim_start();
    let rest = trimmed
        .strip_prefix("do ")
        .or_else(|| trimmed.strip_prefix("do\t"))?
        .trim_start();
    if rest.is_empty() || rest.starts_with('{') || rest.starts_with(';') {
        return None;
    }

    let chars: Vec<char> = rest.chars().collect();
    let n = chars.len();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut semi_idx: Option<usize> = None;
    let mut i = 0usize;
    while i < n {
        let c = chars[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < n && c == '/' && chars[i + 1] == '*' {
                i += 2;
                while i + 1 < n {
                    if chars[i] == '*' && chars[i + 1] == '/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                ';' if depth == 0 => {
                    semi_idx = Some(i);
                    break;
                }
                _ => {}
            }
        }
        i += 1;
    }

    let s_idx = semi_idx?;
    let body: String = chars[..=s_idx].iter().collect();
    let body = body.trim();
    let after_semi: String = chars[s_idx + 1..].iter().collect();
    let after_semi = after_semi.trim();
    if body.is_empty()
        || !(after_semi.starts_with("while ")
            || after_semi.starts_with("while(")
            || after_semi.starts_with("while\t"))
    {
        return None;
    }

    let base_tabs = line.chars().take_while(|&c| c == '\t').count();
    let base_indent = "\t".repeat(base_tabs);
    let mut out = Vec::<String>::new();
    if matches!(style, Style::Allman) {
        out.push(format!("{}do", base_indent));
        out.push(format!("{}{{", base_indent));
    } else {
        out.push(format!("{}do {{", base_indent));
    }

    let body_line = format!("{}\t{}", base_indent, body);
    if rec_depth < 4 && display_width(strip_trailing_comment(&body_line)) > target_len {
        out.extend(wrap_single_long_line_style(&body_line, target_len, rec_depth + 1, style));
    } else {
        out.push(body_line);
    }

    let close_line = format!("{}}} {}{}", base_indent, after_semi, trailing_comment);
    if rec_depth < 4 && display_width(strip_trailing_comment(&close_line)) > target_len {
        let mut close_wrapped = wrap_single_long_line_style(&close_line, target_len, rec_depth + 1, style);
        if rec_depth == 0 {
            align_trailing_logical_ops(&mut close_wrapped, target_len);
        }
        out.extend(close_wrapped);
    } else {
        out.push(close_line);
    }
    Some(out)
}

fn try_expand_braceless_control_flow(
    line: &str,
    target_len: usize,
    rec_depth: usize,
    style: Style,
) -> Option<Vec<String>> {
    if let Some(do_lines) = try_expand_braceless_do_while(line, target_len, rec_depth, style) {
        return Some(do_lines);
    }
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];
    let chars: Vec<char> = code_part.chars().collect();
    let split_idx = find_braceless_ctrl_header_split(&chars)?;
    if split_idx >= chars.len() {
        return None;
    }
    let body_raw: String = chars[split_idx..].iter().collect();
    let body = body_raw.trim_start();
    if body.is_empty() || body.starts_with('{') || body.starts_with(';') {
        return None;
    }

    let base_tabs = line.chars().take_while(|&c| c == '\t').count();
    let base_indent = "\t".repeat(base_tabs);
    let header_part: String = chars[..split_idx].iter().collect();
    let header_trimmed = header_part.trim_end();

    let mut out = Vec::<String>::new();
    if matches!(style, Style::Allman) {
        if rec_depth < 4 && display_width(header_trimmed) > target_len {
            let mut hdr_lines = wrap_single_long_line_style(header_trimmed, target_len, rec_depth + 1, style);
            if rec_depth == 0 {
                align_trailing_logical_ops(&mut hdr_lines, target_len);
            }
            out.extend(hdr_lines);
        } else {
            out.push(header_trimmed.to_string());
        }
        out.push(format!("{}{{", base_indent));
    } else {
        let hdr_with_brace = format!("{} {{", header_trimmed);
        if rec_depth < 4 && display_width(&hdr_with_brace) > target_len {
            let mut hdr_lines = wrap_single_long_line_style(&hdr_with_brace, target_len, rec_depth + 1, style);
            if rec_depth == 0 {
                align_trailing_logical_ops(&mut hdr_lines, target_len);
            }
            out.extend(hdr_lines);
        } else {
            out.push(hdr_with_brace);
        }
    }

    let body_line = format!("{}\t{}{}", base_indent, body, trailing_comment);
    if rec_depth < 4 && display_width(strip_trailing_comment(&body_line)) > target_len {
        out.extend(wrap_single_long_line_style(&body_line, target_len, rec_depth + 1, style));
    } else {
        out.push(body_line);
    }
    out.push(format!("{}}}", base_indent));
    Some(out)
}

fn wrap_single_long_line(line: &str, target_len: usize, style: Style) -> Vec<String> {
    wrap_single_long_line_style(line, target_len, 0, style)
}

fn wrap_single_long_line_depth(line: &str, target_len: usize, rec_depth: usize) -> Vec<String> {
    wrap_single_long_line_style(line, target_len, rec_depth, Style::Stroustrup)
}

fn try_wrap_member_call_chain(line: &str, target_len: usize, rec_depth: usize) -> Option<Vec<String>> {
    let code_only = strip_trailing_comment(line);
    let code_part = code_only.trim_end();
    let trailing_comment = &line[code_part.len()..];
    let trimmed_code = code_part.trim_start();
    if trimmed_code.starts_with("if ")
        || trimmed_code.starts_with("if(")
        || trimmed_code.starts_with("else ")
        || trimmed_code.starts_with("while ")
        || trimmed_code.starts_with("while(")
        || trimmed_code.starts_with("switch ")
        || trimmed_code.starts_with("switch(")
        || trimmed_code.starts_with("template")
    {
        return None;
    }

    let base_tabs = line.chars().take_while(|&c| c == '\t').count();
    let cont_indent = "\t".repeat(base_tabs + 1);
    let chars: Vec<char> = code_part.chars().collect();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut angle_depth = 0usize;
    let mut chain_splits = Vec::<usize>::new();
    let mut call_member_count = 0usize;
    let mut current_prefix = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            current_prefix.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            current_prefix.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            current_prefix.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            current_prefix.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < chars.len() && c == '/' && chars[i + 1] == '*' {
                current_prefix.push('/');
                current_prefix.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        current_prefix.push('*');
                        current_prefix.push('/');
                        i += 2;
                        break;
                    }
                    current_prefix.push(chars[i]);
                    i += 1;
                }
                continue;
            }
            match c {
                '(' => paren_depth += 1,
                ')' => {
                    if paren_depth == 0 {
                        return None;
                    }
                    paren_depth -= 1;
                }
                '[' => bracket_depth += 1,
                ']' => {
                    if bracket_depth == 0 {
                        return None;
                    }
                    bracket_depth -= 1;
                }
                '{' => brace_depth += 1,
                '}' => {
                    if brace_depth == 0 {
                        return None;
                    }
                    brace_depth -= 1;
                }
                '<' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                    let prev_is_ident = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
                    let next_c = chars.get(i + 1).copied();
                    if prev_is_ident && next_c != Some('<') && next_c != Some('=') && last_word(&current_prefix) != "operator" {
                        angle_depth += 1;
                    }
                }
                '>' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth > 0 => {
                    if !(i > 0 && chars[i - 1] == '-') {
                        angle_depth = angle_depth.saturating_sub(1);
                    }
                }
                '=' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth == 0 => {
                    let prev_c = if i > 0 { chars[i - 1] } else { ' ' };
                    let next_c = chars.get(i + 1).copied().unwrap_or(' ');
                    if next_c != '=' && !matches!(prev_c, '=' | '!' | '<' | '>') {
                        // Reset chain splits before top-level `=` so LHS `a.b = c.d().e()` only splits RHS chain
                        chain_splits.clear();
                        call_member_count = 0;
                    } else {
                        return None;
                    }
                }
                '?' | ':' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth == 0 => {
                    let is_scope = c == ':' && (chars.get(i + 1) == Some(&':') || (i > 0 && chars[i - 1] == ':'));
                    if !is_scope {
                        return None;
                    }
                }
                ',' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth == 0 => {
                    return None;
                }
                '.' | '-' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 && angle_depth == 0 => {
                    let op_len = if c == '.' {
                        if i > 0 && chars[i + 1..].first() != Some(&'.') && chars[i + 1..].first() != Some(&'*') {
                            1
                        } else {
                            0
                        }
                    } else if i > 0 && chars.get(i + 1) == Some(&'>') && chars.get(i + 2) != Some(&'*') {
                        2
                    } else {
                        0
                    };
                    if op_len > 0 {
                        let prev = chars[i - 1];
                        let valid_prev = prev == ')' || prev == ']' || prev == '_' || prev.is_ascii_alphabetic()
                            || (op_len == 2 && prev.is_ascii_digit());
                        if valid_prev && chars[..i].iter().any(|ch| !ch.is_whitespace()) {
                            let after = i + op_len;
                            if after < chars.len() && (chars[after].is_ascii_alphabetic() || chars[after] == '_') {
                                let mut k = after + 1;
                                while k < chars.len() && (chars[k].is_ascii_alphanumeric() || chars[k] == '_') {
                                    k += 1;
                                }
                                let is_call = k < chars.len() && (chars[k] == '(' || chars[k] == '<');
                                if is_call {
                                    call_member_count += 1;
                                }
                                chain_splits.push(i);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        current_prefix.push(c);
        i += 1;
    }

    if paren_depth != 0 || bracket_depth != 0 || brace_depth != 0 || angle_depth != 0 {
        return None;
    }
    if call_member_count == 0 || chain_splits.len() < 2 {
        return None;
    }

    let mut segments = Vec::<String>::with_capacity(chain_splits.len() + 1);
    let head: String = chars[..chain_splits[0]].iter().collect();
    segments.push(head.trim_end().to_string());
    for idx in 0..chain_splits.len() {
        let start = chain_splits[idx];
        let end = if idx + 1 < chain_splits.len() {
            chain_splits[idx + 1]
        } else {
            chars.len()
        };
        let seg: String = chars[start..end].iter().collect();
        segments.push(seg.trim().to_string());
    }

    let mut out_lines = Vec::<String>::new();
    for (idx, seg) in segments.into_iter().enumerate() {
        let line_str = if idx == 0 {
            seg
        } else {
            format!("{}{}", cont_indent, seg)
        };
        if rec_depth < 4 && display_width(strip_trailing_comment(&line_str)) > target_len {
            out_lines.extend(wrap_single_long_line_depth(&line_str, target_len, rec_depth + 1));
        } else {
            out_lines.push(line_str);
        }
    }
    if !trailing_comment.is_empty() {
        if let Some(last) = out_lines.last_mut() {
            last.push_str(trailing_comment);
        }
    }
    Some(out_lines)
}

fn try_wrap_post_declarator_attribute(
    line: &str,
    target_len: usize,
    rec_depth: usize,
) -> Option<Vec<String>> {
    let code_only = strip_trailing_comment(line);
    if !code_only.contains("__attribute") || !code_only.contains('=') {
        return None;
    }
    let bytes = code_only.as_bytes();
    let n = bytes.len();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut depth = 0usize;
    let mut attr_pos: Option<usize> = None;
    let mut i = 0usize;

    while i < n {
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
        if !in_string && !in_char {
            if i + 1 < n && b == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < n {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            match b {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'=' if depth == 0 => break,
                b'_' if depth == 0 && code_only[i..].starts_with("__attribute") => {
                    let before = code_only[..i].trim();
                    let prev_ok = before
                        .as_bytes()
                        .last()
                        .map(|&p| p == b']' || p.is_ascii_alphanumeric() || p == b'_')
                        .unwrap_or(false)
                        && !matches!(
                            last_word(before),
                            "static" | "extern" | "inline" | "const" | "volatile" | "typedef"
                        );
                    if prev_ok {
                        attr_pos = Some(i);
                        break;
                    }
                },
                _ => {},
            }
        }
        i += 1;
    }

    let split_idx = attr_pos?;
    let base_tabs = line.bytes().take_while(|&b| b == b'\t').count();
    let base_indent = "\t".repeat(base_tabs);
    let head = format!("{}{}", base_indent, line[..split_idx].trim());
    let tail = format!("{}{}", base_indent, line[split_idx..].trim_start());
    let mut out = Vec::with_capacity(2);
    for part in [head, tail] {
        if rec_depth < 4 && display_width(strip_trailing_comment(&part)) > target_len {
            out.extend(wrap_single_long_line_depth(&part, target_len, rec_depth + 1));
        } else {
            out.push(part);
        }
    }
    Some(out)
}

fn wrap_single_long_line_style(
    line: &str,
    target_len: usize,
    rec_depth: usize,
    style: Style,
) -> Vec<String> {
    let trimmed = line_trimmed_for_comment_check(line);
    let code_only = strip_trailing_comment(line);
    if display_width(code_only) <= target_len
        || trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with('#')
        || line.contains("R\"")
    {
        return vec![line.to_string()];
    }

    if let Some(ctrl_lines) = try_expand_braceless_control_flow(line, target_len, rec_depth, style) {
        return ctrl_lines;
    }

    if trimmed.starts_with("for ") || trimmed.starts_with("for(") {
        return vec![line.to_string()];
    }

    let base_tabs = line.chars().take_while(|&c| c == '\t').count();

    if let Some(tmpl_lines) = try_wrap_template_declaration(line, target_len, rec_depth) {
        return tmpl_lines;
    }

    if let Some(attr_lines) = try_wrap_post_declarator_attribute(line, target_len, rec_depth) {
        return attr_lines;
    }

    if let Some(str_lines) = try_split_concatenated_strings(line, base_tabs) {
        return str_lines;
    }

    if let Some(brace_lines) = try_expand_brace_initializer(line, target_len, rec_depth) {
        return brace_lines;
    }

    if rec_depth < 4 && !has_top_level_logical_op(code_only) {
        if let Some(expanded) = try_expand_paren_call(line, target_len, rec_depth) {
            return expanded;
        }
    }

    if let Some(cond_lines) = try_wrap_conditional_groups(line, target_len, rec_depth) {
        return cond_lines;
    }

    if rec_depth < 4 && !has_top_level_logical_op(code_only) {
        if let Some(chain_lines) = try_wrap_member_call_chain(line, target_len, rec_depth) {
            return chain_lines;
        }
    }

    let base_indent = "\t".repeat(base_tabs);
    let cont_indent = "\t".repeat(base_tabs + 1);
    let mut output = Vec::<String>::new();
    let all_chars: Vec<char> = line.chars().collect();
    let mut start = 0usize;
    let mut prefix_indent = "";

    loop {
        let slice = &all_chars[start..];
        if slice.is_empty() {
            break;
        }
        let prefix_col = prefix_indent.len() * 4;
        // Fast check whether remaining slice (excluding trailing comment) fits within target_len
        let rem_str: String = slice.iter().collect();
        let rem_code = strip_trailing_comment(&rem_str);
        if prefix_col + display_width(rem_code) <= target_len {
            output.push(format!("{}{}", prefix_indent, rem_str));
            return output;
        }

        let mut col = prefix_col;
        let mut in_string = false;
        let mut in_char = false;
        let mut escaped = false;
        let mut best_comma: Option<(usize, usize)> = None; // (char_idx_after_comma_in_slice, depth)
        let mut fallback_comma: Option<(usize, usize)> = None;
        let mut best_logic: Option<(usize, usize)> = None; // (char_idx_after_op_in_slice, depth)
        let mut fallback_logic: Option<(usize, usize)> = None;
        let mut depth = 0usize;

        let mut i = 0usize;
        while i < slice.len() {
            let c = slice[i];
            col += if c == '\t' { 4 } else { 1 };
            if escaped {
                escaped = false;
                i += 1;
                continue;
            }
            if c == '\\' && (in_string || in_char) {
                escaped = true;
                i += 1;
                continue;
            }
            if c == '"' && !in_char {
                in_string = !in_string;
                i += 1;
                continue;
            }
            if c == '\'' && !in_string {
                in_char = !in_char;
                i += 1;
                continue;
            }
            if in_string || in_char {
                i += 1;
                continue;
            }
            if i + 1 < slice.len() && c == '/' && slice[i + 1] == '/' {
                break;
            }
            if i + 1 < slice.len() && c == '/' && slice[i + 1] == '*' {
                let mut k = i + 2;
                let mut add_col = 1usize;
                let mut found_end = false;
                while k + 1 < slice.len() {
                    if slice[k] == '*' && slice[k + 1] == '/' {
                        add_col += 2;
                        k += 2;
                        found_end = true;
                        break;
                    }
                    add_col += if slice[k] == '\t' { 4 } else { 1 };
                    k += 1;
                }
                if found_end && slice[k..].iter().any(|ch| !ch.is_whitespace()) {
                    col += add_col;
                    i = k;
                    continue;
                }
                break;
            }
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                ',' if i + 1 < slice.len() && slice[i + 1] == ' ' => {
                    if col <= target_len {
                        match best_comma {
                            None => best_comma = Some((i + 1, depth)),
                            Some((_, best_d)) if depth <= best_d => best_comma = Some((i + 1, depth)),
                            _ => {}
                        }
                        fallback_comma = Some((i + 1, depth));
                    } else if best_comma.is_none() && fallback_comma.is_none() {
                        fallback_comma = Some((i + 1, depth));
                    }
                }
                '|' | '&'
                    if i + 2 < slice.len()
                        && i > 0
                        && slice[i - 1] == ' '
                        && slice[i + 1] == c
                        && slice[i + 2] == ' '
                        && slice[..i].iter().any(|ch| !ch.is_whitespace()) =>
                {
                    if col + 2 <= target_len {
                        match best_logic {
                            None => best_logic = Some((i + 2, depth)),
                            Some((_, best_d)) if depth <= best_d => best_logic = Some((i + 2, depth)),
                            _ => {}
                        }
                    } else {
                        match fallback_logic {
                            None => fallback_logic = Some((i + 2, depth)),
                            Some((_, fb_d)) if depth < fb_d => fallback_logic = Some((i + 2, depth)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            // Early exit on multi-thousand-character initializer rows once we have a top-level comma candidate past target_len
            if col > target_len && depth == 0 && best_comma.map(|(_, d)| d == 0).unwrap_or(false) && best_logic.is_none() && fallback_logic.is_none() {
                break;
            }
            i += 1;
        }

        let comma_cand = best_comma.or(fallback_comma);
        let logic_cand = best_logic.or(fallback_logic);
        let split_at = match (comma_cand, logic_cand) {
            (Some((c_idx, c_d)), Some((l_idx, l_d))) => {
                if l_d < c_d {
                    Some(l_idx)
                } else {
                    Some(c_idx)
                }
            }
            (Some((c_idx, _)), None) => Some(c_idx),
            (None, Some((l_idx, _))) => Some(l_idx),
            (None, None) => None,
        };

        if let Some(idx) = split_at {
            if idx == 0 {
                output.push(format!("{}{}", prefix_indent, rem_str));
                return output;
            }
            let mut next_start = start + idx;
            while next_start < all_chars.len() && all_chars[next_start].is_whitespace() {
                next_start += 1;
            }
            if next_start >= all_chars.len() {
                output.push(format!("{}{}", prefix_indent, rem_str));
                return output;
            }
            let left: String = slice[..idx].iter().collect();
            output.push(format!("{}{}", prefix_indent, left.trim_end()));
            prefix_indent = if all_chars[next_start] == '}' {
                base_indent.as_str()
            } else {
                cont_indent.as_str()
            };
            start = next_start;

            let right_peek = &all_chars[start..];
            let looks_like_call_tail = !right_peek.ends_with(&['}', ';'])
                && !right_peek.ends_with(&['}', ','])
                && right_peek.contains(&'(');
            if rec_depth < 4 && looks_like_call_tail {
                let candidate = format!("{}{}", prefix_indent, right_peek.iter().collect::<String>());
                let cand_code = strip_trailing_comment(&candidate);
                if !has_top_level_logical_op(cand_code) && display_width(cand_code) > target_len {
                    if let Some(expanded) = try_expand_paren_call(&candidate, target_len, rec_depth + 1) {
                        output.extend(expanded);
                        return output;
                    }
                }
            }
        } else {
            output.push(format!("{}{}", prefix_indent, rem_str));
            return output;
        }
    }

    return output;
}

pub(crate) fn format_long_lines(file: &mut String, target_len: usize, style: Style) {
    let mut wrapped = Vec::<String>::new();
    let mut in_macro_cont = false;
    let mut in_macro_block_comment = false;
    for line in file.lines() {
        if in_macro_cont {
            wrapped.push(line.to_string());
            if in_macro_block_comment {
                if line.contains("*/") {
                    in_macro_block_comment = false;
                }
            } else if has_unclosed_block_comment(line) {
                in_macro_block_comment = true;
            }
            in_macro_cont = line.trim_end().ends_with('\\') || in_macro_block_comment;
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            wrapped.push(line.to_string());
            in_macro_block_comment = has_unclosed_block_comment(trimmed);
            in_macro_cont = line.trim_end().ends_with('\\') || in_macro_block_comment;
            continue;
        }
        let mut line_cow = Cow::Borrowed(line);
        if matches!(style, Style::KnR) {
            let first_trim = line.trim_start();
            if first_trim == "else" || first_trim.starts_with("else ") {
                let else_tabs = line.chars().take_while(|&c| c == '\t').count();
                let merge_with_prev = wrapped
                    .last()
                    .map(|prev| {
                        let prev_tabs = prev.chars().take_while(|&c| c == '\t').count();
                        prev_tabs == else_tabs && prev.trim() == "}"
                    })
                    .unwrap_or(false);
                if merge_with_prev {
                    let prev = wrapped.pop().unwrap();
                    line_cow = Cow::Owned(format!("{} {}", prev, first_trim));
                }
            }
        }
        let new_lines = wrap_single_long_line(&line_cow, target_len, style);
        wrapped.extend(new_lines);
    }
    *file = wrapped.join("\n").trim().to_string() + "\n";
}

//TODO: create functions/algorithms to format specific kinds of long lines.
//this kind of almost works for certain cases
fn format_long_string_line(line: &String, target_len: usize) -> String {
    let mut result = line.clone();
    if let Some(idx) = line.find("\"") {
        let indents = count_leading_chars(&line, '\t');
        let mut s = "\n".to_string();
        for _ in 0..indents+1 { s.push('\t'); }
        result.insert_str(idx-1, s.as_str());
        let r_idx = result.rfind("\"").unwrap();
        if r_idx != idx && line.chars().nth(r_idx) == Some(')') {
            s = s[..s.len()-1].to_string();
            result.insert_str(r_idx+1, s.as_str());
        }
    }
    return result;
}
// fn format_long_array_line(line: String, target_len: usize) -> String {
    
// }

// fn format_long_function_definition_line(line: String, target_len: usize) -> String {
    
// }

// This function works unless the code jumps by more lines than the following block contains.
