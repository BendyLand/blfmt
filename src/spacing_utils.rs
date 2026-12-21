use std::borrow::Cow;

use crate::comment_utils::{
    COMMENT_COL0_SENTINEL, COMMENT_OFFSET_SENTINEL, has_unclosed_block_comment,
    line_trimmed_for_comment_check,
};
use crate::indent_utils::{
    find_raw_string_end_delim, is_storage_container_header, skip_leading_extern_linkage,
    skip_leading_template_and_typedef,
};

fn ends_with_overloaded_operator_token(s: &str) -> bool {
    let Some(op_pos) = s.rfind("operator") else {
        return false;
    };
    if op_pos > 0 {
        let prev = s[..op_pos].chars().last().unwrap_or(' ');
        if prev.is_ascii_alphanumeric() || prev == '_' {
            return false;
        }
    }
    let after = &s[op_pos + "operator".len()..];
    !after.is_empty()
        && after.chars().all(|ch| {
            matches!(
                ch,
                '=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '%' | '^' | '&' | '|' | ','
            )
        })
}

fn may_need_space_after_ascii(line: &str, target: u8) -> bool {
    let bytes = line.as_bytes();
    if bytes.len() < 2 {
        return false;
    }
    for i in 0..bytes.len() - 1 {
        if bytes[i] == target {
            let next = bytes[i + 1];
            if next != b' ' && next != target && next != b'=' && !(target == b'=' && next == b']') {
                return true;
            }
        }
    }
    false
}

pub fn ensure_space_after_char_cow<'a>(line: &'a str, target: char) -> Cow<'a, str> {
    if target.is_ascii() && !may_need_space_after_ascii(line, target as u8) {
        return Cow::Borrowed(line);
    }
    let trimmed = line_trimmed_for_comment_check(line);
    if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') || trimmed.starts_with('#') {
        return Cow::Borrowed(line);
    }
    Cow::Owned(ensure_space_after_char_inner(line, target))
}

pub fn ensure_space_after_char_owned(line: String, target: char) -> String {
    if target.is_ascii() && !may_need_space_after_ascii(&line, target as u8) {
        return line;
    }
    let trimmed = line_trimmed_for_comment_check(&line);
    if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') || trimmed.starts_with('#') {
        return line;
    }
    ensure_space_after_char_inner(&line, target)
}

pub fn ensure_space_after_char(line: &str, target: char) -> String {
    ensure_space_after_char_cow(line, target).into_owned()
}

fn ensure_space_after_char_inner(line: &str, target: char) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len() + 4);
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            result.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char && i + 1 < chars.len() && c == '/' {
            if chars[i + 1] == '/' {
                for &rem in &chars[i..] {
                    result.push(rem);
                }
                break;
            }
            if chars[i + 1] == '*' {
                result.push('/');
                result.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        result.push('*');
                        result.push('/');
                        i += 2;
                        break;
                    }
                    result.push(chars[i]);
                    i += 1;
                }
                continue;
            }
        }
        result.push(c);
        if !in_string && !in_char && i + 1 < chars.len() {
            if c == target
                && chars[i + 1] != ' '
                && chars[i + 1] != target
                && chars[i + 1] != '='
                && !(target == '=' && chars[i + 1] == ']')
                && !ends_with_overloaded_operator_token(&result)
            {
                result.push(' ');
            }
        }
        i += 1;
    }
    return result;
}



pub(crate) fn spaces_to_tabs(line: &str) -> String {
    line.replace("    ", "\t")
}


pub fn add_all_leading_tabs(text: &str) -> String {
    let nl_count = text.bytes().filter(|&b| b == b'\n').count();
    let mut out = String::with_capacity(text.len() + nl_count + 1);
    let may_have_raw = text.contains("R\"");
    let mut raw_end: Option<String> = None;
    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        if let Some(ref end_pat) = raw_end {
            out.push_str(line);
            if line.contains(end_pat) {
                raw_end = None;
            }
            continue;
        }
        out.push('\t');
        out.push_str(line);
        if may_have_raw {
            if let Some(end_pat) = find_raw_string_end_delim(line) {
                raw_end = Some(end_pat);
            }
        }
    }
    out
}

fn is_non_type_keyword(word: &str) -> bool {
    matches!(
        word,
        "return" | "case" | "sizeof" | "else" | "throw" | "delete" | "new" | "co_return" | "co_yield" | "co_await" | "goto" | "if" | "while" | "for" | "switch" | "do"
    )
}

pub(crate) fn last_word(s: &str) -> &str {
    let trimmed = s.trim_end();
    let bytes = trimmed.as_bytes();
    let mut idx = bytes.len();
    while idx > 0 && (bytes[idx - 1].is_ascii_alphanumeric() || bytes[idx - 1] == b'_') {
        idx -= 1;
    }
    return &trimmed[idx..];
}

pub fn fix_stars(file: &str) -> String {
    if !file.contains('*') {
        return file.to_string();
    }
    let has_trailing_newline = file.ends_with('\n');
    let mut parts: Vec<Cow<'_, str>> = Vec::with_capacity(file.bytes().filter(|&b| b == b'\n').count() + 1);
    let mut in_block_comment = false;
    let mut raw_end: Option<String> = None;

    for line in file.lines() {
        if let Some(ref end_pat) = raw_end {
            parts.push(Cow::Borrowed(line));
            if line.contains(end_pat) {
                raw_end = None;
            }
            continue;
        }
        if let Some(end_pat) = find_raw_string_end_delim(line) {
            raw_end = Some(end_pat);
        }
        let trimmed = line_trimmed_for_comment_check(line);
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            parts.push(Cow::Borrowed(line));
            continue;
        }
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            parts.push(Cow::Borrowed(line));
            continue;
        }
        if trimmed.starts_with("//") || trimmed.starts_with('#') || line.contains("R\"") || !line.contains('*') {
            if has_unclosed_block_comment(line) {
                in_block_comment = true;
            }
            parts.push(Cow::Borrowed(line));
            continue;
        }

        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut temp_line = String::with_capacity(line.len() + 4);
        let mut in_string = false;
        let mut in_char = false;
        let mut escaped = false;
        let mut i = 0;

        while i < len {
            let c = chars[i];
            if escaped {
                escaped = false;
                temp_line.push(c);
                i += 1;
                continue;
            }
            if c == '\\' && (in_string || in_char) {
                escaped = true;
                temp_line.push(c);
                i += 1;
                continue;
            }
            if c == '"' && !in_char {
                in_string = !in_string;
                temp_line.push(c);
                i += 1;
                continue;
            }
            if c == '\'' && !in_string {
                in_char = !in_char;
                temp_line.push(c);
                i += 1;
                continue;
            }
            if !in_string && !in_char && i + 1 < len && c == '/' {
                if chars[i + 1] == '/' {
                    for &rem in &chars[i..] {
                        temp_line.push(rem);
                    }
                    break;
                }
                if chars[i + 1] == '*' {
                    temp_line.push('/');
                    temp_line.push('*');
                    i += 2;
                    let mut closed = false;
                    while i < len {
                        if i + 1 < len && chars[i] == '*' && chars[i + 1] == '/' {
                            temp_line.push('*');
                            temp_line.push('/');
                            i += 2;
                            closed = true;
                            break;
                        }
                        temp_line.push(chars[i]);
                        i += 1;
                    }
                    if !closed {
                        in_block_comment = true;
                        break;
                    }
                    continue;
                }
            }
            if !in_string && !in_char && len > 1 && i <= len.saturating_sub(2) && i >= 1 {
                // Remove space after dereference `*` at start of expression / inside parens: `(* p)` -> `(*p)`
                if c == ' '
                    && chars[i - 1] == '*'
                    && (chars[i + 1].is_alphanumeric() || chars[i + 1] == '_' || chars[i + 1] == '(')
                    && i >= 2
                    && matches!(chars[i - 2], '(' | '\t' | '=' | ',' | ';' | '!' | '[' | '?' | ':')
                {
                    i += 1;
                    continue;
                }
                // Keep binary multiplication `a * b`
                if c == '*' && chars[i - 1] == ' ' && chars[i + 1] == ' ' {
                    temp_line.push(c);
                    i += 1;
                    continue;
                }
                // Collapse ` **` after a type name into `**` (e.g., `Task ** tasks` -> `Task** tasks`)
                if c == '*' && chars[i - 1] == ' ' && chars[i + 1] == '*' {
                    let trimmed_prev = temp_line.trim_end();
                    let prev_non_space = trimmed_prev.chars().last();
                    let prev_w = last_word(&temp_line);
                    if let Some(p) = prev_non_space {
                        let is_tmpl_gt = p == '>' && !trimmed_prev.ends_with("->");
                        if (p.is_alphanumeric() || p == '_' || is_tmpl_gt) && !is_non_type_keyword(prev_w) {
                            while temp_line.ends_with(' ') {
                                temp_line.pop();
                            }
                            temp_line.push('*');
                            i += 1;
                            continue;
                        }
                    }
                }
                // `Type*name` -> `Type* name` (unless `operator*`, `->*` pointer-to-member, or multi-dereference `**p`)
                if c == '*'
                    && (chars[i + 1].is_alphanumeric() || chars[i + 1] == '_')
                    && (chars[i - 1].is_alphanumeric()
                        || chars[i - 1] == '_'
                        || chars[i - 1] == '*'
                        || (chars[i - 1] == '>' && !(i >= 2 && chars[i - 2] == '-')))
                    && last_word(&temp_line) != "operator"
                {
                    let is_type_star = if chars[i - 1] == '*' {
                        let before_stars = temp_line.trim_end_matches('*');
                        before_stars
                            .chars()
                            .last()
                            .map(|ch| ch.is_alphanumeric() || ch == '_' || (ch == '>' && !before_stars.ends_with("->")))
                            .unwrap_or(false)
                            && !is_non_type_keyword(last_word(before_stars))
                    } else {
                        !is_non_type_keyword(last_word(&temp_line))
                    };
                    if is_type_star {
                        temp_line.push('*');
                        temp_line.push(' ');
                        i += 1;
                        continue;
                    }
                }
                // `Type *name` -> `Type* name`, only when preceded by a type name (not `return *p` or `= *p`!)
                if c == '*'
                    && chars[i - 1] == ' '
                    && (chars[i + 1].is_alphanumeric() || chars[i + 1] == '_')
                {
                    let trimmed_prev = temp_line.trim_end();
                    let prev_non_space = trimmed_prev.chars().last();
                    let prev_w = last_word(&temp_line);
                    if let Some(p) = prev_non_space {
                        let is_template_close = p == '>'
                            && !trimmed_prev.ends_with("->")
                            && trimmed_prev.len() >= 2
                            && !trimmed_prev[..trimmed_prev.len() - 1].ends_with(' ');
                        if (p.is_alphanumeric() || p == '_' || p == '*' || is_template_close) && !is_non_type_keyword(prev_w) {
                            temp_line.pop();
                            temp_line.push('*');
                            temp_line.push(' ');
                            i += 1;
                            continue;
                        }
                    }
                }
                // `(int *)` -> `(int*)`
                if c == '*' && chars[i - 1] == ' ' && chars[i + 1] == ')' {
                    let prev_non_space = temp_line.trim_end().chars().last();
                    if let Some(p) = prev_non_space {
                        if p.is_alphanumeric() || p == '_' || p == '*' || p == '>' {
                            temp_line.pop();
                            temp_line.push('*');
                            i += 1;
                            continue;
                        }
                    }
                }
            }
            temp_line.push(c);
            i += 1;
        }
        parts.push(Cow::Owned(temp_line));
    }
    let mut joined = parts.join("\n");
    if has_trailing_newline {
        joined.push('\n');
    }
    return joined;
}

pub fn remove_dereference_spaces(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len());
    let mut skip = false;
    for i in 0..chars.len() {
        if skip {
            skip = false;
            continue;
        }
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == ' ' {
            skip = true;
        }
        result.push(chars[i]);
    }
    return result;
}

pub fn remove_pointer_spaces_owned(line: String) -> String {
    if !line.contains(" *") {
        return line;
    }
    remove_pointer_spaces(&line)
}

fn is_direct_brace_init_prefix(prefix: &str) -> bool {
    let t = prefix.trim();
    if t.is_empty() || t.ends_with(';') || t.ends_with('}') || t.ends_with('{') || t.ends_with(':') {
        return false;
    }
    if is_storage_container_header(t) {
        return false;
    }
    let r = skip_leading_template_and_typedef(skip_leading_extern_linkage(t));
    if r == "enum" || r.starts_with("enum ") {
        return false;
    }
    true
}

pub fn remove_pointer_spaces(line: &str) -> String {
    if !line.contains(" *") {
        return line.to_string();
    }
    if line.contains('\n') {
        let mut seen_eq = false;
        let mut out = Vec::<Cow<'_, str>>::new();
        let mut raw_end: Option<String> = None;
        for l in line.split('\n') {
            if let Some(ref end_pat) = raw_end {
                out.push(Cow::Borrowed(l));
                if l.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(l) {
                out.push(Cow::Borrowed(l));
                raw_end = Some(end_pat);
                continue;
            }
            let t = line_trimmed_for_comment_check(l);
            if t.starts_with("//") || t.starts_with("/*") || t.starts_with('*') {
                out.push(Cow::Borrowed(l));
            } else {
                let (formatted, next_eq) = remove_pointer_spaces_single(l, seen_eq);
                seen_eq = next_eq;
                out.push(Cow::Owned(formatted));
            }
        }
        return out.join("\n");
    }
    remove_pointer_spaces_single(line, false).0
}

fn remove_pointer_spaces_single(line: &str, initial_after_eq: bool) -> (String, bool) {
    let chars: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len());
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut seen_eq = initial_after_eq;
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            result.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char && i + 1 < chars.len() && c == '/' {
            if chars[i + 1] == '/' {
                for &rem in &chars[i..] {
                    result.push(rem);
                }
                break;
            }
            if chars[i + 1] == '*' {
                result.push('/');
                result.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        result.push('*');
                        result.push('/');
                        i += 2;
                        break;
                    }
                    result.push(chars[i]);
                    i += 1;
                }
                continue;
            }
        }
        if !in_string && !in_char {
            if c == '=' {
                let prev = if i > 0 { Some(chars[i - 1]) } else { None };
                let next = chars.get(i + 1).copied();
                if !matches!(prev, Some('=' | '!' | '<' | '>')) && next != Some('=') {
                    seen_eq = true;
                }
            } else if c == '{' && !seen_eq && is_direct_brace_init_prefix(&result) {
                seen_eq = true;
            } else if c == ';' {
                seen_eq = false;
            }
            if i + 1 < chars.len() && i > 0 {
                // Do not turn binary multiplication `a * b` into `a* b`!
                // Only attach `*` to left if followed by `*`, `)`, `,`, `>`, `[`, or an identifier when before `=` / inside params.
                let next_after_star = if i + 2 < chars.len() { Some(chars[i + 2]) } else { None };
                let is_binary_mult = chars[i + 1] == '*' && next_after_star == Some(' ') && seen_eq;
                let prev_w = last_word(&result);
                let skip = c == ' '
                    && chars[i + 1] == '*'
                    && !is_binary_mult
                    && !is_non_type_keyword(prev_w)
                    && (chars[i - 1].is_alphanumeric()
                        || chars[i - 1] == '_'
                        || chars[i - 1] == '*'
                        || chars[i - 1] == '>');
                if skip {
                    i += 1;
                    continue;
                }
            }
        }
        result.push(c);
        i += 1;
    }
    (result, seen_eq)
}

pub fn switch_pointer_spaces(line: &str) -> String {
    return remove_pointer_spaces(line);
}

pub fn remove_reference_spaces_owned(line: String) -> String {
    if !line.contains(" &") {
        return line;
    }
    remove_reference_spaces(&line)
}

pub fn remove_reference_spaces(line: &str) -> String {
    if !line.contains(" &") {
        return line.to_string();
    }
    if line.contains('\n') {
        let mut seen_eq = false;
        let mut raw_end: Option<String> = None;
        let mut out = Vec::<Cow<'_, str>>::new();
        for l in line.split('\n') {
            if let Some(ref end_pat) = raw_end {
                out.push(Cow::Borrowed(l));
                if l.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(l) {
                out.push(Cow::Borrowed(l));
                raw_end = Some(end_pat);
                continue;
            }
            let t = line_trimmed_for_comment_check(l);
            if t.starts_with("//") || t.starts_with("/*") || t.starts_with('*') {
                out.push(Cow::Borrowed(l));
            } else {
                let (formatted, next_eq) = remove_reference_spaces_single(l, seen_eq);
                seen_eq = next_eq;
                out.push(Cow::Owned(formatted));
            }
        }
        return out.join("\n");
    }
    remove_reference_spaces_single(line, false).0
}

fn remove_reference_spaces_single(line: &str, initial_after_eq: bool) -> (String, bool) {
    let chars: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len());
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut seen_eq = initial_after_eq;
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            result.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char && i + 1 < chars.len() && c == '/' {
            if chars[i + 1] == '/' {
                for &rem in &chars[i..] {
                    result.push(rem);
                }
                break;
            }
            if chars[i + 1] == '*' {
                result.push('/');
                result.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        result.push('*');
                        result.push('/');
                        i += 2;
                        break;
                    }
                    result.push(chars[i]);
                    i += 1;
                }
                continue;
            }
        }
        if !in_string && !in_char {
            if c == '=' {
                let prev = if i > 0 { Some(chars[i - 1]) } else { None };
                let next = chars.get(i + 1).copied();
                if !matches!(prev, Some('=' | '!' | '<' | '>')) && next != Some('=') {
                    seen_eq = true;
                }
            } else if c == '{' && !seen_eq && is_direct_brace_init_prefix(&result) {
                seen_eq = true;
            } else if c == ';' {
                seen_eq = false;
            }
            if i + 1 < chars.len() && i > 0 {
                let after_eq = seen_eq;
                let inside_angles = result.matches('<').count() > result.matches('>').count();
                let next_after_amp = chars.get(i + 2).copied();
                let is_single_ref = chars[i + 1] == '&'
                    && next_after_amp != Some('&')
                    && (!after_eq || inside_angles || next_after_amp != Some(' '));
                let is_rvalue_ref = !after_eq
                    && chars[i + 1] == '&'
                    && next_after_amp == Some('&')
                    && !result.contains("!(")
                    && (!inside_angles || i + 3 >= chars.len() || chars[i + 3] != ' ');
                let prev_w = last_word(&result);
                let is_fn_cv_qual = matches!(prev_w, "const" | "volatile") && {
                    let before_cv = result.trim_end().strip_suffix(prev_w).unwrap_or("").trim_end();
                    before_cv.ends_with(')')
                };
                let skip = c == ' '
                    && (is_single_ref || is_rvalue_ref)
                    && !is_non_type_keyword(prev_w)
                    && !is_fn_cv_qual
                    && (chars[i - 1].is_alphanumeric()
                        || chars[i - 1] == '_'
                        || chars[i - 1] == '>'
                        || chars[i - 1] == '*');
                if skip {
                    i += 1;
                    continue;
                }
            }
        }
        result.push(c);
        i += 1;
    }
    (result, seen_eq)
}

pub(crate) fn remove_single_tab(line: &str) -> &str {
    line.strip_prefix('\t').unwrap_or(line)
}

pub fn remove_all_spaces(line: &str) -> String {
    line.chars().filter(|&c| c != ' ').collect()
}

pub fn remove_object_constructor_space(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    if let Some(pos) = chars.iter().position(|&c| c == '(') {
        if pos >= 2 && chars[pos - 1] == ' ' {
            let prev = chars[pos - 2];
            let before_space: String = chars[..pos - 1].iter().collect();
            let prev_w = last_word(&before_space);
            if (prev.is_alphanumeric() || matches!(prev, '_' | '>' | ']'))
                && !is_non_type_keyword(prev_w)
                && prev_w != "typename"
            {
                let mut out = String::with_capacity(line.len());
                for (idx, &ch) in chars.iter().enumerate() {
                    if idx != pos - 1 {
                        out.push(ch);
                    }
                }
                return out;
            }
        }
    }
    line.to_string()
}

fn may_have_unnecessary_spaces_single(line: &str) -> bool {
    let bytes = line.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    if bytes[0].is_ascii_whitespace() || bytes[bytes.len() - 1].is_ascii_whitespace() {
        return true;
    }
    for w in bytes.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a == b' ' && matches!(b, b')' | b']' | b' ' | b',' | b';' | b'[') {
            return true;
        }
        if b == b' ' && matches!(a, b'(' | b'[' | b'!') {
            return true;
        }
    }
    false
}

pub fn remove_unnecessary_spaces_owned(line: String) -> String {
    if !line.contains('\n') && !may_have_unnecessary_spaces_single(&line) {
        return line;
    }
    remove_unnecessary_spaces(&line)
}

pub fn remove_unnecessary_spaces(line: &str) -> String {
    if !line.contains('\n') && !may_have_unnecessary_spaces_single(line) {
        return line.to_string();
    }
    if line.contains('\n') {
        let mut out = Vec::<String>::new();
        let mut raw_end: Option<String> = None;
        for (idx, sub) in line.split('\n').enumerate() {
            if let Some(end_pat) = raw_end.clone() {
                if let Some(pos) = sub.find(&end_pat) {
                    let end_idx = pos + end_pat.len();
                    let raw_part = &sub[..end_idx];
                    let suffix = remove_unnecessary_spaces_single(&sub[end_idx..]);
                    out.push(format!("{}{}", raw_part, suffix));
                    raw_end = None;
                } else {
                    out.push(sub.to_string());
                }
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(sub) {
                let r_pos = sub.find("R\"").unwrap_or(sub.len());
                let prefix = remove_unnecessary_spaces_single(&sub[..r_pos]);
                let raw_open = &sub[r_pos..];
                let sep = if prefix.is_empty() || prefix.ends_with('(') || prefix.ends_with('[') {
                    ""
                } else {
                    " "
                };
                if idx > 0 {
                    let tabs = sub.chars().filter(|&c| c == '\t').count().max(1);
                    out.push(format!("{}{}{}{}", "\t".repeat(tabs), prefix, sep, raw_open));
                } else {
                    out.push(format!("{}{}{}", prefix, sep, raw_open));
                }
                raw_end = Some(end_pat);
                continue;
            }
            let check = line_trimmed_for_comment_check(sub);
            if check.starts_with("//") || check.starts_with("/*") || check.starts_with('*') {
                if let Some(pos) = sub.find(COMMENT_OFFSET_SENTINEL).or_else(|| sub.find(COMMENT_COL0_SENTINEL)) {
                    out.push(sub[pos..].to_string());
                } else {
                    let tabs = sub.chars().take_while(|&c| c == '\t').count();
                    let trimmed_sub = sub.trim_start();
                    let had_star_align_space = check.starts_with('*') && {
                        let ws_len = sub.len() - trimmed_sub.len();
                        ws_len > 0 && sub.as_bytes()[ws_len - 1] == b' '
                    };
                    if had_star_align_space {
                        out.push(format!("{} {}", "\t".repeat(tabs), trimmed_sub));
                    } else {
                        out.push(format!("{}{}", "\t".repeat(tabs), trimmed_sub));
                    }
                }
            } else if idx > 0 {
                let tabs = sub.bytes().take_while(|&b| b == b'\t').count().max(1);
                let cleaned = remove_unnecessary_spaces_single(sub.trim_start());
                if cleaned.is_empty() {
                    continue;
                }
                out.push(format!("{}{}", "\t".repeat(tabs), cleaned));
            } else {
                out.push(remove_unnecessary_spaces_single(sub));
            }
        }
        return out.join("\n");
    }
    remove_unnecessary_spaces_single(line)
}

fn remove_unnecessary_spaces_single(line: &str) -> String {
    if !may_have_unnecessary_spaces_single(line) {
        return line.to_string();
    }
    let leading_tokens = ['(', '[', ' ', '!'];
    let ending_tokens = [')', ']', ' ', ',', ';'];
    let chars: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len());
    let mut skip = false;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if skip {
            skip = false;
            i += 1;
            continue;
        }
        if escaped {
            escaped = false;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            result.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            result.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char && i + 1 < chars.len() && c == '/' {
            if chars[i + 1] == '/' {
                for &rem in &chars[i..] {
                    result.push(rem);
                }
                break;
            }
            if chars[i + 1] == '*' {
                result.push('/');
                result.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        result.push('*');
                        result.push('/');
                        i += 2;
                        break;
                    }
                    result.push(chars[i]);
                    i += 1;
                }
                continue;
            }
        }
        if !in_string && !in_char && i + 1 < chars.len() {
            let next = chars[i + 1];
            // Do not collapse intentional spacing immediately before a trailing comment (`foo();  // comment`)
            let next_starts_comment = next == ' ' && {
                let mut k = i + 1;
                while k < chars.len() && chars[k] == ' ' {
                    k += 1;
                }
                k + 1 < chars.len() && chars[k] == '/' && (chars[k + 1] == '/' || chars[k + 1] == '*')
            };
            if ending_tokens.contains(&next) && c == ' ' && !next_starts_comment {
                i += 1;
                continue;
            }
            // Remove space before `[` only when attached to an identifier/type/subscript (`arr [0]` -> `arr[0]`),
            // NOT before a C++ lambda capture or structured binding (`= [x]`, `, [x]`, `return [x]`, `auto [x, y]`)!
            if next == '[' && c == ' ' && chars.get(i + 2) != Some(&'[') {
                let prev_non_space = result.trim_end().chars().last();
                let prev_w = last_word(&result);
                if let Some(p) = prev_non_space {
                    if (p.is_alphanumeric() || p == '_' || p == ']' || p == ')')
                        && prev_w != "return"
                        && prev_w != "delete"
                        && prev_w != "auto"
                        && prev_w != "co_return"
                        && prev_w != "co_yield"
                    {
                        i += 1;
                        continue;
                    }
                }
            }
            if leading_tokens.contains(&c) && next == ' ' && !next_starts_comment {
                skip = true;
            }
        }
        result.push(c);
        i += 1;
    }
    if result.starts_with(' ') || result.starts_with('\t') {
        return result.trim().to_string();
    }
    result.truncate(result.trim_end().len());
    result
}

pub fn remove_double_spaces(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ' ' && chars.peek() == Some(&' ') {
            continue;
        }
        result.push(c);
    }
    result
}

pub fn remove_whitespace_before_commas(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ' ' && chars.peek() == Some(&',') {
            continue;
        }
        result.push(c);
    }
    result
}

pub fn add_leading_whitespace(src: &str, amount: usize) -> String {
    let mut out = String::with_capacity(amount + src.len());
    for _ in 0..amount {
        out.push(' ');
    }
    out.push_str(src);
    out
}

pub fn count_leading_chars(src: &str, target: char) -> usize {
    src.chars().take_while(|&c| c == target).count()
}


pub fn remove_blank_lines(lines: Vec<&str>) -> String {
    let result: Vec<&str> = lines.into_iter().filter(|line| !line.trim().is_empty()).collect();
    return result.join("\n");
}

