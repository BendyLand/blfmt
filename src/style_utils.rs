use std::borrow::Cow;

use crate::comment_utils::{
    has_unclosed_block_comment, line_trimmed_for_comment_check, strip_trailing_comment,
};
use crate::indent_utils::{find_raw_string_end_delim, is_empty_function_body_header};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Allman,
    KnR,
    Stroustrup,
}


pub fn format_else_lines(file: &mut String, style: &Style) {
    match style {
        Style::KnR => format_to_knr(file),
        Style::Allman => format_to_allman(file),
        Style::Stroustrup => format_to_stroustrup(file),
    }
}

fn format_to_knr(file: &mut String) {
    if !file.contains("; else") {
        return;
    }
    let mut result_lines = Vec::<String>::new();
    let mut in_macro_cont = false;
    let mut raw_end: Option<String> = None;
    for line in file.lines() {
        if let Some(ref end_pat) = raw_end {
            result_lines.push(line.to_string());
            if line.contains(end_pat) {
                raw_end = None;
            }
            continue;
        }
        let trimmed = line.trim_start();
        if in_macro_cont {
            result_lines.push(line.to_string());
            in_macro_cont = line.trim_end().ends_with('\\');
            continue;
        }
        if trimmed.starts_with('#') {
            result_lines.push(line.to_string());
            in_macro_cont = line.trim_end().ends_with('\\');
            continue;
        }
        if let Some(end_pat) = find_raw_string_end_delim(line) {
            result_lines.push(line.to_string());
            raw_end = Some(end_pat);
            continue;
        }
        // In K&R, `} else` stays on one line, while braceless `; else` must split onto a new line
        let indents = line.chars().take_while(|&c| c == '\t').count();
        let indent_str = "\t".repeat(indents);
        if !trimmed.starts_with("//") && !trimmed.starts_with("/*") && !trimmed.starts_with('*') && line.contains("; else") {
            let replaced = line.replace("; else", &format!(";\n{}else", indent_str));
            for sub in replaced.split('\n') {
                result_lines.push(sub.to_string());
            }
        } else {
            result_lines.push(line.to_string());
        }
    }
    *file = result_lines.join("\n");
}

fn split_keyword_to_newlines<'a>(line: &'a str, keyword: &str) -> Cow<'a, str> {
    if !line.contains(keyword) {
        return Cow::Borrowed(line);
    }
    let trimmed = line_trimmed_for_comment_check(line);
    if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') || trimmed.starts_with('#') {
        return Cow::Borrowed(line);
    }
    let indents = line.bytes().take_while(|&b| b == b'\t').count();
    let indent_str: String = "\t".repeat(indents);
    let chars: Vec<char> = line.chars().collect();
    let kw_chars: Vec<char> = keyword.chars().collect();
    let kw_len = kw_chars.len();
    let mut out = String::with_capacity(line.len() + indent_str.len() + 2);
    let mut any_split = false;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '\\' && (in_string || in_char) {
            escaped = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '"' && !in_char {
            in_string = !in_string;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '\'' && !in_string {
            in_char = !in_char;
            out.push(c);
            i += 1;
            continue;
        }
        if !in_string && !in_char && i + 1 < chars.len() && c == '/' {
            if chars[i + 1] == '/' {
                for &rem in &chars[i..] {
                    out.push(rem);
                }
                break;
            }
            if chars[i + 1] == '*' {
                out.push('/');
                out.push('*');
                i += 2;
                while i < chars.len() {
                    if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '/' {
                        out.push('*');
                        out.push('/');
                        i += 2;
                        break;
                    }
                    out.push(chars[i]);
                    i += 1;
                }
                continue;
            }
        }
        if !in_string && !in_char && i + kw_len <= chars.len() && &chars[i..i + kw_len] == kw_chars.as_slice() {
            let prev_is_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_' || chars[i - 1] == '#');
            let next_is_word = i + kw_len < chars.len() && (chars[i + kw_len].is_alphanumeric() || chars[i + kw_len] == '_');
            let only_indent_before = out.lines().last().map(|l| l.trim().is_empty()).unwrap_or(true);
            if !prev_is_word && !next_is_word && !only_indent_before {
                while out.ends_with(' ') || out.ends_with('\t') {
                    out.pop();
                }
                out.push('\n');
                out.push_str(&indent_str);
                out.push_str(keyword);
                any_split = true;
                i += kw_len;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    if any_split {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(line)
    }
}

fn split_brace_continuation_keywords<'a>(line: &'a str) -> Cow<'a, str> {
    let mut current = split_keyword_to_newlines(line, "else");
    let keywords: &[&str] = if line.contains("__") {
        &["catch", "__except", "__finally"]
    } else {
        &["catch"]
    };
    for &kw in keywords {
        match current {
            Cow::Borrowed(b) => {
                current = split_keyword_to_newlines(b, kw);
            }
            Cow::Owned(o) => {
                let mut changed = false;
                let mut parts = Vec::new();
                for sub in o.split('\n') {
                    match split_keyword_to_newlines(sub, kw) {
                        Cow::Borrowed(sb) => parts.push(sb.to_string()),
                        Cow::Owned(so) => {
                            changed = true;
                            parts.push(so);
                        }
                    }
                }
                current = if changed {
                    Cow::Owned(parts.join("\n"))
                } else {
                    Cow::Owned(o)
                };
            }
        }
    }
    current
}

fn find_allman_open_brace(line: &str) -> Option<usize> {
    if !line.contains('{') {
        return None;
    }
    let bytes = line.as_bytes();
    let n = bytes.len();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut first_open: Option<usize> = None;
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
            if i + 1 < n && b == b'/' && bytes[i + 1] == b'/' {
                break;
            }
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
            if b == b'{' && first_open.is_none() {
                first_open = Some(i);
            } else if b == b'}' && first_open.is_some() {
                return None;
            }
        }
        i += 1;
    }

    let pos = first_open?;
    if line[..pos].trim().is_empty() {
        return None;
    }
    Some(pos)
}

fn format_to_allman(file: &mut String) {
    let updated = {
        let mut any_changed = file.ends_with('\n') || file.contains('\r');
        let mut split_lines: Vec<Cow<'_, str>> = Vec::with_capacity(file.bytes().filter(|&b| b == b'\n').count() + 1);
        let mut in_macro_cont = false;
        let mut in_block_comment = false;
        let mut raw_end: Option<String> = None;
        for line in file.lines() {
            if let Some(ref end_pat) = raw_end {
                split_lines.push(Cow::Borrowed(line));
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if in_block_comment {
                split_lines.push(Cow::Borrowed(line));
                if line.contains("*/") {
                    in_block_comment = false;
                }
                continue;
            }
            let trimmed = line_trimmed_for_comment_check(line);
            if in_macro_cont {
                split_lines.push(Cow::Borrowed(line));
                in_macro_cont = line.trim_end().ends_with('\\');
                continue;
            }
            if trimmed.starts_with('#') {
                split_lines.push(Cow::Borrowed(line));
                in_macro_cont = line.trim_end().ends_with('\\');
                continue;
            }
            if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
                split_lines.push(Cow::Borrowed(line));
                if has_unclosed_block_comment(line) {
                    in_block_comment = true;
                }
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(line) {
                split_lines.push(Cow::Borrowed(line));
                raw_end = Some(end_pat);
                continue;
            }
            match split_brace_continuation_keywords(line) {
                Cow::Borrowed(b) => split_lines.push(Cow::Borrowed(b)),
                Cow::Owned(o) => {
                    any_changed = true;
                    for sub in o.split('\n') {
                        split_lines.push(Cow::Owned(sub.to_string()));
                    }
                }
            }
            if has_unclosed_block_comment(line) {
                in_block_comment = true;
            }
        }

        let mut out_lines: Vec<Cow<'_, str>> = Vec::with_capacity(split_lines.len() + 128);
        in_macro_cont = false;
        in_block_comment = false;
        raw_end = None;
        for cur in split_lines {
            if let Some(ref end_pat) = raw_end {
                if cur.contains(end_pat.as_str()) {
                    raw_end = None;
                }
                out_lines.push(cur);
                continue;
            }
            if in_block_comment {
                if cur.contains("*/") {
                    in_block_comment = false;
                }
                out_lines.push(cur);
                continue;
            }
            let trimmed = line_trimmed_for_comment_check(&cur);
            if in_macro_cont {
                in_macro_cont = cur.trim_end().ends_with('\\');
                out_lines.push(cur);
                continue;
            }
            if trimmed.starts_with('#') {
                in_macro_cont = cur.trim_end().ends_with('\\');
                out_lines.push(cur);
                continue;
            }
            if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
                if has_unclosed_block_comment(&cur) {
                    in_block_comment = true;
                }
                out_lines.push(cur);
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(&cur) {
                raw_end = Some(end_pat);
                out_lines.push(cur);
                continue;
            }
            if has_unclosed_block_comment(&cur) {
                in_block_comment = true;
            }
            if let Some(pos) = find_allman_open_brace(&cur) {
                any_changed = true;
                let indent_len = cur.bytes().take_while(|&b| b == b'\t').count();
                let indent = &cur[..indent_len];
                let before = cur[..pos].trim_end().to_string();
                let after = &cur[pos + 1..];
                let second = format!("{}{{{}", indent, after);
                out_lines.push(Cow::Owned(before));
                out_lines.push(Cow::Owned(second));
            } else {
                out_lines.push(cur);
            }
        }
        if any_changed {
            Some(out_lines.join("\n"))
        } else {
            None
        }
    };
    if let Some(s) = updated {
        *file = s;
    }
}

fn format_to_stroustrup(file: &mut String) {
    let updated = {
        let mut any_changed = file.ends_with('\n') || file.contains('\r');
        let mut result_lines: Vec<Cow<'_, str>> = Vec::with_capacity(file.bytes().filter(|&b| b == b'\n').count() + 1);
        let mut in_macro_cont = false;
        let mut raw_end: Option<String> = None;
        for line in file.lines() {
            if let Some(ref end_pat) = raw_end {
                result_lines.push(Cow::Borrowed(line));
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            let trimmed = line.trim_start();
            if in_macro_cont {
                result_lines.push(Cow::Borrowed(line));
                in_macro_cont = line.trim_end().ends_with('\\');
                continue;
            }
            if trimmed.starts_with('#') {
                result_lines.push(Cow::Borrowed(line));
                in_macro_cont = line.trim_end().ends_with('\\');
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(line) {
                result_lines.push(Cow::Borrowed(line));
                raw_end = Some(end_pat);
                continue;
            }
            match split_brace_continuation_keywords(line) {
                Cow::Borrowed(b) => result_lines.push(Cow::Borrowed(b)),
                Cow::Owned(o) => {
                    any_changed = true;
                    for sub in o.split('\n') {
                        result_lines.push(Cow::Owned(sub.to_string()));
                    }
                }
            }
        }
        if any_changed {
            Some(result_lines.join("\n"))
        } else {
            None
        }
    };
    if let Some(s) = updated {
        *file = s;
    }
}


pub(crate) fn join_single_line_constructs(file: &mut String, style: Style) {
    if !file.contains("switch") {
        return;
    }
    let allman = matches!(style, Style::Allman);
    let updated = {
        let lines: Vec<&str> = file.split('\n').collect();
        let mut parts: Vec<Cow<'_, str>> = Vec::with_capacity(lines.len());
        let mut temp = String::new();
        let mut end = true;
        let mut any_changed = false;
        let mut in_macro_cont = false;
        let mut in_macro_block_comment = false;
        let mut in_block_comment = false;
        let mut raw_end: Option<String> = None;
        for (i, &line) in lines.iter().enumerate() {
            if let Some(ref end_pat) = raw_end {
                if !end {
                    parts.push(Cow::Owned(std::mem::take(&mut temp)));
                    end = true;
                }
                parts.push(Cow::Borrowed(line));
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if in_block_comment {
                if !end {
                    parts.push(Cow::Owned(std::mem::take(&mut temp)));
                    end = true;
                }
                parts.push(Cow::Borrowed(line));
                if line.contains("*/") {
                    in_block_comment = false;
                }
                continue;
            }
            if in_macro_cont {
                parts.push(Cow::Borrowed(line));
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
            let t_start = line_trimmed_for_comment_check(line);
            if t_start.starts_with('#') {
                parts.push(Cow::Borrowed(line));
                in_macro_block_comment = has_unclosed_block_comment(t_start);
                in_macro_cont = line.trim_end().ends_with('\\') || in_macro_block_comment;
                continue;
            }
            if t_start.starts_with("//") || t_start.starts_with("/*") || t_start.starts_with('*') {
                if !end {
                    parts.push(Cow::Owned(std::mem::take(&mut temp)));
                    end = true;
                }
                parts.push(Cow::Borrowed(line));
                if has_unclosed_block_comment(line) {
                    in_block_comment = true;
                }
                continue;
            }
            let is_switch_kw = |s: &str| {
                s == "switch"
                    || s.starts_with("switch ")
                    || s.starts_with("switch(")
                    || s.starts_with("switch\t")
            };
            if allman && i + 1 < lines.len() {
                let check = line.trim();
                let check2 = lines[i + 1].trim();
                if is_switch_kw(check) && (!check2.ends_with('{') && !check.ends_with(';')) {
                    temp.push_str(line.trim_end());
                    temp.push(' ');
                    end = false;
                    any_changed = true;
                    continue;
                }
            } else {
                let check = line.trim();
                if is_switch_kw(check) && (!check.ends_with('{') && !check.ends_with(';')) {
                    temp.push_str(line.trim_end());
                    temp.push(' ');
                    end = false;
                    any_changed = true;
                    continue;
                }
            }
            if !end && line.trim_end().ends_with(';') {
                end = true;
                temp.push_str(line.trim());
                parts.push(Cow::Owned(std::mem::take(&mut temp)));
                continue;
            } else if !end {
                temp.push_str(line.trim());
                temp.push(' ');
                continue;
            }
            parts.push(Cow::Borrowed(line));
            if has_unclosed_block_comment(line) {
                in_block_comment = true;
            }
            if let Some(end_pat) = find_raw_string_end_delim(line) {
                raw_end = Some(end_pat);
            }
        }
        if any_changed {
            Some(parts.join("\n"))
        } else {
            None
        }
    };
    if let Some(s) = updated {
        *file = s;
    }
}


pub fn close_empty_curly_brace_blocks(file: &mut String) {
    let has_trailing_nl = file.ends_with('\n');
    let updated = {
        let lines: Vec<&str> = file.lines().collect();
        if lines.len() < 2 {
            return;
        }
        let mut out: Vec<Cow<'_, str>> = Vec::with_capacity(lines.len());
        let mut any_changed = file.contains('\r');
        let mut in_block_comment = false;
        let mut in_macro_cont = false;
        let mut raw_end: Option<String> = None;
        let mut i = 0usize;

        while i < lines.len() {
            let l = lines[i];
            let trimmed = line_trimmed_for_comment_check(l);

            if in_macro_cont {
                in_macro_cont = l.trim_end().ends_with('\\');
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }
            if trimmed.starts_with('#') && l.trim_end().ends_with('\\') {
                in_macro_cont = true;
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }

            if let Some(ref end_pat) = raw_end {
                if l.contains(end_pat.as_str()) {
                    raw_end = None;
                }
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }
            if in_block_comment {
                if trimmed.contains("*/") {
                    in_block_comment = false;
                }
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }
            if trimmed.starts_with("/*") {
                if !trimmed.contains("*/") {
                    in_block_comment = true;
                }
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }
            if has_unclosed_block_comment(l) {
                in_block_comment = true;
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(l) {
                raw_end = Some(end_pat);
                out.push(Cow::Borrowed(l));
                i += 1;
                continue;
            }

            // Collapse empty function/method bodies: `void example()\n{\n}` -> `void example() {}`
            if i + 2 < lines.len()
                && lines[i + 1].trim() == "{"
                && lines[i + 2].trim_start().starts_with('}')
                && !line_trimmed_for_comment_check(lines[i + 2]).starts_with("//")
                && !line_trimmed_for_comment_check(lines[i + 2]).starts_with("/*")
                && !has_unclosed_block_comment(lines[i + 2])
                && strip_trailing_comment(lines[i + 2]).trim() == "}"
                && is_empty_function_body_header(&lines, i)
            {
                let code_i = strip_trailing_comment(lines[i]).trim_end();
                let trail_i = &lines[i][code_i.len()..];
                let code_close = strip_trailing_comment(lines[i + 2]).trim_end();
                let trail_close = &lines[i + 2][code_close.len()..];
                if trail_i.is_empty() || trail_close.is_empty() {
                    let trailing = if !trail_i.is_empty() { trail_i } else { trail_close };
                    out.push(Cow::Owned(format!("{} {{}}{}", code_i, trailing)));
                    any_changed = true;
                    i += 3;
                    continue;
                }
            }

            // Collapse same-line `{` + next-line `}` (empty control flow and empty lambdas, excluding `case`/`default`)
            if i + 1 < lines.len()
                && l.trim_end().ends_with('{')
                && l.trim() != "{"
                && lines[i + 1].trim_start().starts_with('}')
            {
                let code_i = strip_trailing_comment(l);
                let code_i_start = code_i.trim_start();
                let is_case_or_default = code_i_start.starts_with("case ")
                    || code_i_start.starts_with("case(")
                    || code_i_start.starts_with("default:")
                    || code_i_start.starts_with("default :");
                if !is_case_or_default && code_i.trim_end().ends_with('{') {
                    let next_trim = lines[i + 1].trim();
                    let is_plain_close = next_trim == "}";
                    let is_lambda_close = next_trim.starts_with('}')
                        && !next_trim[1..].is_empty()
                        && next_trim[1..].chars().all(|c| matches!(c, ';' | ',' | ')'))
                        && l.contains(']');
                    if is_plain_close || is_lambda_close {
                        out.push(Cow::Owned(format!("{}{}", l.trim_end(), next_trim)));
                        any_changed = true;
                        i += 2;
                        continue;
                    }
                }
            }

            out.push(Cow::Borrowed(l));
            i += 1;
        }

        if any_changed {
            let mut joined = out.join("\n");
            if has_trailing_nl {
                joined.push('\n');
            }
            Some(joined)
        } else {
            None
        }
    };
    if let Some(s) = updated {
        *file = s;
    }
}

