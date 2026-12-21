use std::cmp::Ordering;

use crate::comment_utils::{
    has_unclosed_block_comment, line_trimmed_for_comment_check, strip_trailing_comment,
};
use crate::indent_utils::find_raw_string_end_delim;
use crate::spacing_utils::remove_single_tab;
use crate::wrap_utils::find_braceless_ctrl_header_split;

pub fn sort_include_groups(file: &str) -> String {
    if !file.contains("#include") {
        return file.trim_end_matches('\n').to_string();
    }
    let mut result: Vec<&str> = Vec::with_capacity(file.bytes().filter(|&b| b == b'\n').count() + 1);
    let mut temp_group: Vec<&str> = Vec::new();
    for line in file.lines() {
        if line.trim_start().starts_with("#include") {
            temp_group.push(line);
        } else {
            if !temp_group.is_empty() {
                sort_includes(&mut temp_group);
                result.extend(temp_group.drain(..));
            }
            result.push(line);
        }
    }
    if !temp_group.is_empty() {
        sort_includes(&mut temp_group);
        result.extend(temp_group.drain(..));
    }
    result.join("\n")
}

fn strip_include_comment(line: &str) -> &str {
    match line.find("//") {
        Some(idx) => &line[..idx],
        None => line,
    }
}

fn sort_includes(includes: &mut [&str]) {
    includes.sort_by(|a, b| {
        let a2 = strip_include_comment(a);
        let b2 = strip_include_comment(b);
        let a_has_angle = a2.contains('<') && a2.contains('>');
        let b_has_angle = b2.contains('<') && b2.contains('>');
        match (a_has_angle, b_has_angle) {
            (true, false) => Ordering::Less,    // Angle brackets come first
            (false, true) => Ordering::Greater, // Double quotes come after
            _ => a.cmp(b), // If both are the same type, sort normally
        }
    });
}


pub(crate) fn shift_back_preproc_lines(file: &mut String) {
    let updated = {
        let mut parts: Vec<&str> = Vec::with_capacity(file.bytes().filter(|&b| b == b'\n').count() + 1);
        let mut any_changed = false;
        let mut in_macro_cont = false;
        let mut in_macro_block_comment = false;
        let mut in_block_comment = false;
        let mut raw_end: Option<String> = None;
        for line in file.split('\n') {
            if let Some(ref end_pat) = raw_end {
                parts.push(line);
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if in_block_comment {
                parts.push(line);
                if line.contains("*/") {
                    in_block_comment = false;
                }
                continue;
            }
            if in_macro_cont {
                parts.push(line);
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
            let trimmed = line_trimmed_for_comment_check(line);
            if trimmed.starts_with('#') {
                let shifted = line.trim_start();
                if shifted.len() != line.len() {
                    any_changed = true;
                }
                parts.push(shifted);
                in_macro_block_comment = has_unclosed_block_comment(trimmed);
                in_macro_cont = line.trim_end().ends_with('\\') || in_macro_block_comment;
                continue;
            } else if line.contains(':')
                && !trimmed.starts_with("//")
                && !trimmed.starts_with("/*")
                && !trimmed.starts_with('*')
            {
                let code_trimmed = strip_trailing_comment(line).trim_end();
                if code_trimmed.ends_with(':') && !code_trimmed.ends_with("::") {
                    let shifted = remove_single_tab(line);
                    if shifted.len() != line.len() {
                        any_changed = true;
                    }
                    parts.push(shifted);
                } else {
                    parts.push(line);
                }
            } else {
                parts.push(line);
            }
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


pub fn find_define_end_byte(start_byte: usize, src: &str) -> usize {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = start_byte;
    let mut in_string = false;
    let mut in_char = false;
    let mut in_block_comment = false;
    let mut in_line_comment = false;

    while i < n {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' {
                return i;
            }
            i += 1;
            continue;
        }
        if in_block_comment {
            if i + 1 < n && b == b'*' && bytes[i + 1] == b'/' {
                in_block_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        if in_string {
            if b == b'\\' && i + 1 < n && bytes[i + 1] != b'\n' && bytes[i + 1] != b'\r' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
                i += 1;
                continue;
            }
            if b == b'\n' {
                let mut k = i;
                while k > start_byte && (bytes[k - 1] == b'\r' || bytes[k - 1] == b' ' || bytes[k - 1] == b'\t') {
                    k -= 1;
                }
                if k > start_byte && bytes[k - 1] == b'\\' {
                    i += 1;
                    continue;
                }
                return i;
            }
            i += 1;
            continue;
        }
        if in_char {
            if b == b'\\' && i + 1 < n && bytes[i + 1] != b'\n' && bytes[i + 1] != b'\r' {
                i += 2;
                continue;
            }
            if b == b'\'' {
                in_char = false;
                i += 1;
                continue;
            }
            if b == b'\n' {
                return i;
            }
            i += 1;
            continue;
        }

        if i + 1 < n && b == b'/' && bytes[i + 1] == b'*' {
            in_block_comment = true;
            i += 2;
            continue;
        }
        if i + 1 < n && b == b'/' && bytes[i + 1] == b'/' {
            in_line_comment = true;
            i += 2;
            continue;
        }
        if b == b'"' {
            in_string = true;
            i += 1;
            continue;
        }
        if b == b'\'' {
            in_char = true;
            i += 1;
            continue;
        }
        if b == b'\n' {
            let mut k = i;
            while k > start_byte && (bytes[k - 1] == b'\r' || bytes[k - 1] == b' ' || bytes[k - 1] == b'\t') {
                k -= 1;
            }
            if k > start_byte && bytes[k - 1] == b'\\' {
                i += 1;
                continue;
            }
            return i;
        }
        i += 1;
    }
    n
}

pub fn consume_define_node(node: tree_sitter::Node, src: &str) -> (String, usize) {
    let start = node.start_byte();
    let full_end = find_define_end_byte(start, src).max(node.end_byte());
    let mut effective_end = node.end_byte();
    if full_end > node.end_byte() {
        let mut safe_to_extend = true;
        let mut sib_opt = node.next_sibling();
        while let Some(sib) = sib_opt {
            if sib.start_byte() >= full_end {
                break;
            }
            if sib.end_byte() > full_end + 1 {
                safe_to_extend = false;
                break;
            }
            sib_opt = sib.next_sibling();
        }
        if safe_to_extend {
            effective_end = full_end;
        }
    }
    let formatted = format_define_directive(&src[start..effective_end]);
    (formatted, effective_end)
}

fn strip_line_continuation(line: &str) -> (&str, bool) {
    let rtrimmed = line.trim_end_matches(|c| c == ' ' || c == '\t' || c == '\r');
    if let Some(without_slash) = rtrimmed.strip_suffix('\\') {
        (without_slash.trim_end_matches(|c| c == ' ' || c == '\t'), true)
    } else {
        (rtrimmed, false)
    }
}

fn visual_column_width(line: &str, tab_width: usize) -> usize {
    let mut col = 0usize;
    for c in line.chars() {
        if c == '\t' {
            col = (col / tab_width + 1) * tab_width;
        } else {
            col += 1;
        }
    }
    col
}

fn format_macro_param_list(params_inner: &str) -> String {
    if params_inner.trim().is_empty() {
        return "()".to_string();
    }
    let formatted: Vec<&str> = params_inner.split(',').map(|p| p.trim()).collect();
    format!("({})", formatted.join(", "))
}

fn parse_define_signature(line0_core: &str) -> Option<(String, &str, bool)> {
    let s = line0_core.trim_start();
    let after_hash = s.strip_prefix('#')?.trim_start();
    let after_kw = after_hash.strip_prefix("define")?;
    if !after_kw.is_empty() && !after_kw.starts_with(|c: char| c.is_ascii_whitespace()) {
        return None;
    }
    let rest = after_kw.trim_start();
    let name_len = rest
        .bytes()
        .take_while(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$')
        .count();
    if name_len == 0 {
        return None;
    }
    let name = &rest[..name_len];
    let after_name = &rest[name_len..];
    if after_name.starts_with('(') {
        // Function-like macro: '(' immediately follows NAME with no whitespace
        let bytes = after_name.as_bytes();
        let mut depth = 0usize;
        let mut close_idx = None;
        for (idx, &b) in bytes.iter().enumerate() {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close_idx = Some(idx);
                    break;
                }
            }
        }
        if let Some(cidx) = close_idx {
            let params_fmt = format_macro_param_list(&after_name[1..cidx]);
            let sig = format!("#define {}{}", name, params_fmt);
            return Some((sig, &after_name[cidx + 1..], false));
        } else {
            // Parameter list itself spans multiple lines
            let sig = format!("#define {}{}", name, after_name.trim_end());
            return Some((sig, "", true));
        }
    }
    Some((format!("#define {}", name), after_name, false))
}

fn pop_matching_delim(stack: &mut Vec<char>, closer: char) {
    let target = match closer {
        '}' => '{',
        ')' => '(',
        ']' => '[',
        _ => return,
    };
    if target == '{' {
        if let Some(pos) = stack.iter().rposition(|&c| c == '{') {
            stack.truncate(pos);
        }
    } else if let Some(pos) = stack.iter().rposition(|&c| c == target || c == '{') {
        if stack[pos] == target {
            stack.remove(pos);
        }
    }
}

fn update_define_delim_stack(s: &str, stack: &mut Vec<char>, in_block_comment: &mut bool) {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;

    while i < n {
        let c = chars[i];
        if *in_block_comment {
            if i + 1 < n && c == '*' && chars[i + 1] == '/' {
                *in_block_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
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
            if i + 1 < n && c == '/' && chars[i + 1] == '/' {
                break;
            }
            if i + 1 < n && c == '/' && chars[i + 1] == '*' {
                *in_block_comment = true;
                i += 2;
                continue;
            }
            match c {
                '{' | '(' | '[' => stack.push(c),
                '}' | ')' | ']' => pop_matching_delim(stack, c),
                _ => {}
            }
        }
        i += 1;
    }
}

pub fn format_define_directive(raw_define: &str) -> String {
    let raw_define = raw_define.trim_end_matches(|c| c == '\n' || c == '\r');
    let raw_lines: Vec<&str> = raw_define.split('\n').collect();
    if raw_lines.len() <= 1 {
        let line = raw_lines.first().copied().unwrap_or("").trim();
        if let Some((sig, rem, _)) = parse_define_signature(line) {
            let body = rem.trim();
            if body.is_empty() {
                return sig;
            } else {
                return format!("{} {}", sig, body);
            }
        }
        return line.to_string();
    }

    let (line0_core, line0_has_slash) = strip_line_continuation(raw_lines[0]);
    let Some((sig, rem0, unclosed_params_on_line0)) = parse_define_signature(line0_core) else {
        return raw_define.trim_end().to_string();
    };

    let mut out_lines: Vec<(String, bool)> = Vec::with_capacity(raw_lines.len() + 1);
    let mut body_items: Vec<(&str, bool)> = Vec::with_capacity(raw_lines.len());

    let rem0_trim = rem0.trim();
    let rem0_is_only_comment = !rem0_trim.is_empty()
        && (rem0_trim.starts_with("//")
            || (rem0_trim.starts_with("/*") && rem0_trim.ends_with("*/") && !rem0_trim[2..rem0_trim.len() - 2].contains("*/")));

    if unclosed_params_on_line0 || rem0_trim.is_empty() {
        out_lines.push((sig, line0_has_slash));
    } else if rem0_is_only_comment {
        out_lines.push((format!("{} {}", sig, rem0_trim), line0_has_slash));
    } else {
        out_lines.push((sig, true));
        body_items.push((rem0_trim, line0_has_slash));
    }

    for &rl in &raw_lines[1..] {
        body_items.push(strip_line_continuation(rl));
    }

    let mut delim_stack: Vec<char> = Vec::new();
    let mut in_block_comment = false;
    let mut prev_incomplete_expr = false;
    if unclosed_params_on_line0 {
        delim_stack.push('(');
    }

    for (raw_core, has_slash) in body_items {
        let trimmed = raw_core.trim();
        if trimmed.is_empty() {
            out_lines.push((String::new(), has_slash));
            continue;
        }

        if in_block_comment {
            let brace_count = delim_stack.iter().filter(|&&c| c == '{').count();
            let in_open_paren = delim_stack.last().map(|&c| c == '(' || c == '[').unwrap_or(false);
            let tabs = 1 + brace_count + usize::from(in_open_paren);
            out_lines.push((format!("{}{}", "\t".repeat(tabs), trimmed), has_slash));
            update_define_delim_stack(trimmed, &mut delim_stack, &mut in_block_comment);
            continue;
        }

        // Pop leading closing delimiters at the start of this line before computing its indentation
        let mut lead_bytes = 0usize;
        for ch in trimmed.chars() {
            if matches!(ch, '}' | ')' | ']') {
                pop_matching_delim(&mut delim_stack, ch);
                lead_bytes += ch.len_utf8();
            } else if ch == ' ' || ch == '\t' {
                lead_bytes += ch.len_utf8();
            } else {
                break;
            }
        }

        let brace_count = delim_stack.iter().filter(|&&c| c == '{').count();
        let in_open_paren = delim_stack.last().map(|&c| c == '(' || c == '[').unwrap_or(false);
        let is_case_or_default = brace_count > 0
            && (trimmed.starts_with("case ")
                || trimmed.starts_with("case(")
                || trimmed.starts_with("default:")
                || trimmed.starts_with("default :"));
        let effective_brace = if is_case_or_default {
            brace_count - 1
        } else {
            brace_count
        };
        let extra_expr = if !in_open_paren
            && prev_incomplete_expr
            && !trimmed.starts_with('{')
            && !trimmed.starts_with('}')
            && !trimmed.starts_with("else")
            && !trimmed.starts_with("while")
        {
            1
        } else {
            0
        };
        let tabs = if trimmed.starts_with('#') && !trimmed.starts_with("##") && trimmed.len() > 1 && trimmed[1..].trim_start().starts_with(|c: char| c.starts_with_preproc_kw(trimmed)) {
            0
        } else {
            1 + effective_brace + usize::from(in_open_paren) + extra_expr
        };

        out_lines.push((format!("{}{}", "\t".repeat(tabs), trimmed), has_slash));

        update_define_delim_stack(&trimmed[lead_bytes..], &mut delim_stack, &mut in_block_comment);

        let code_no_comment = strip_trailing_comment(trimmed).trim_end();
        if !code_no_comment.is_empty() && !trimmed.starts_with("/*") {
            let in_paren_after = delim_stack.last().map(|&c| c == '(' || c == '[').unwrap_or(false);
            let is_colon_label = code_no_comment.ends_with(':')
                && !code_no_comment.ends_with("::")
                && (is_case_or_default || !code_no_comment.contains('?'));
            let code_chars: Vec<char> = code_no_comment.chars().collect();
            let is_braceless_ctrl = !trimmed.starts_with('}')
                && (code_no_comment == "else"
                    || find_braceless_ctrl_header_split(&code_chars) == Some(code_chars.len()));
            prev_incomplete_expr = !in_paren_after
                && !is_colon_label
                && (is_braceless_ctrl
                    || code_no_comment.ends_with(|c: char| {
                        matches!(c, '=' | '+' | '-' | '*' | '/' | '%' | '|' | '&' | '^' | '<' | '>' | '?' | ':')
                    }));
        }
    }

    let mut rendered = Vec::<String>::with_capacity(out_lines.len());
    for (content, has_slash) in out_lines {
        if has_slash {
            if content.is_empty() {
                rendered.push("\\".to_string());
            } else {
                rendered.push(format!("{} \\", content));
            }
        } else {
            rendered.push(content);
        }
    }
    rendered.join("\n")
}

trait PreprocKwHelper {
    fn starts_with_preproc_kw(self, full_trimmed: &str) -> bool;
}

impl PreprocKwHelper for char {
    fn starts_with_preproc_kw(self, full_trimmed: &str) -> bool {
        let after = full_trimmed.strip_prefix('#').unwrap_or("").trim_start();
        after.starts_with("if ")
            || after.starts_with("if(")
            || after.starts_with("ifdef ")
            || after.starts_with("ifndef ")
            || after.starts_with("elif ")
            || after.starts_with("elif(")
            || after.starts_with("elifdef ")
            || after.starts_with("elifndef ")
            || after == "else"
            || after.starts_with("else ")
            || after == "endif"
            || after.starts_with("endif ")
            || after.starts_with("endif/")
    }
}

pub fn align_multiline_define_backslashes(file: &mut String, target_col_limit: usize) {
    let has_trailing_nl = file.ends_with('\n');
    let mut lines: Vec<String> = file.lines().map(|s| s.to_string()).collect();
    let n = lines.len();
    let mut i = 0usize;

    while i < n {
        let t = lines[i].trim_start();
        if t.starts_with("#define") && lines[i].trim_end().ends_with('\\') {
            let start = i;
            let mut end = i;
            let mut in_comment = has_unclosed_block_comment(&lines[i]);
            while end + 1 < n && (lines[end].trim_end().ends_with('\\') || in_comment) {
                end += 1;
                if in_comment {
                    if lines[end].contains("*/") {
                        in_comment = false;
                    }
                } else if has_unclosed_block_comment(&lines[end]) {
                    in_comment = true;
                }
            }

            let mut max_w = 0usize;
            let mut stripped: Vec<(String, bool, usize)> = Vec::with_capacity(end - start + 1);
            for line in &lines[start..=end] {
                let (core, has_slash) = strip_line_continuation(line);
                let w = if has_slash { visual_column_width(core, 4) } else { 0 };
                if has_slash && w > max_w {
                    max_w = w;
                }
                stripped.push((core.to_string(), has_slash, w));
            }

            let slash_col = target_col_limit.saturating_sub(1).max(max_w + 1);
            for (offset, (core, has_slash, w)) in stripped.into_iter().enumerate() {
                if has_slash {
                    let pad = slash_col.saturating_sub(w).max(usize::from(!core.is_empty()));
                    lines[start + offset] = format!("{}{}\\", core, " ".repeat(pad));
                }
            }

            i = end + 1;
        } else {
            i += 1;
        }
    }

    let mut out = lines.join("\n");
    if has_trailing_nl && !out.ends_with('\n') {
        out.push('\n');
    }
    *file = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_single_line_defines_on_one_line() {
        assert_eq!(
            format_define_directive("#define PATH_BUFFER_MAX 1024\n"),
            "#define PATH_BUFFER_MAX 1024"
        );
        assert_eq!(
            format_define_directive("#define CLAMP(val,lo,hi) ((val) < (lo) ? (lo) : (val))\n"),
            "#define CLAMP(val, lo, hi) ((val) < (lo) ? (lo) : (val))"
        );
        assert_eq!(
            format_define_directive("#define GLAD_GLX\n"),
            "#define GLAD_GLX"
        );
    }

    #[test]
    fn formats_and_aligns_multiline_define_backslashes() {
        let raw = "#define P(a,b,c) \\\ndo { \\\n  if (a) { \\\n    b = c; \\\n  } \\\n} while (0)\n";
        let mut formatted = format_define_directive(raw);
        align_multiline_define_backslashes(&mut formatted, 100);
        let lines: Vec<&str> = formatted.lines().collect();
        assert_eq!(lines.len(), 6);
        for line in &lines[..5] {
            assert!(line.ends_with('\\'));
            assert_eq!(visual_column_width(line, 4), 100);
        }
        assert!(lines[1].starts_with("\tdo {"));
        assert!(lines[2].starts_with("\t\tif (a) {"));
        assert!(lines[3].starts_with("\t\t\tb = c;"));
        assert!(lines[4].starts_with("\t\t}"));
        assert_eq!(lines[5], "\t} while (0)");
    }
}



