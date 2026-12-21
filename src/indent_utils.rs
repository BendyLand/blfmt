use std::borrow::Cow;

use crate::comment_utils::{
    COMMENT_COL0_SENTINEL, COMMENT_OFFSET_SENTINEL, has_unclosed_block_comment,
    line_trimmed_for_comment_check, strip_trailing_comment,
};
use crate::spacing_utils::{last_word, remove_single_tab, spaces_to_tabs};
use crate::utils::check_line_is_blank;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    StorageContainer,
    ExecutionOrValue,
}

pub(crate) fn skip_leading_template_and_typedef(hdr: &str) -> &str {
    let mut s = hdr.trim_start();
    loop {
        if let Some(after_kw) = s.strip_prefix("template") {
            if after_kw.starts_with(' ') || after_kw.starts_with('\t') || after_kw.starts_with('<') {
                let bytes = after_kw.as_bytes();
                let mut idx = 0usize;
                while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                if idx < bytes.len() && bytes[idx] == b'<' {
                    let mut depth = 0usize;
                    while idx < bytes.len() {
                        if bytes[idx] == b'<' {
                            depth += 1;
                        } else if bytes[idx] == b'>' {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                idx += 1;
                                break;
                            }
                        }
                        idx += 1;
                    }
                    s = after_kw[idx..].trim_start();
                    continue;
                }
            }
        }
        if let Some(rest) = s.strip_prefix("typedef ") {
            s = rest.trim_start();
            continue;
        }
        if let Some(rest) = s.strip_prefix("inline ") {
            s = rest.trim_start();
            continue;
        }
        break;
    }
    s
}

fn has_function_paren_outside_angles(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    let mut angle_depth = 0usize;
    let mut word = String::new();
    for i in 0..chars.len() {
        let c = chars[i];
        if c == '<' {
            angle_depth += 1;
            word.clear();
        } else if c == '>' {
            angle_depth = angle_depth.saturating_sub(1);
            word.clear();
        } else if angle_depth == 0 {
            if c.is_ascii_alphanumeric() || c == '_' {
                word.push(c);
            } else if c == '(' {
                if !matches!(
                    word.as_str(),
                    "alignas" | "__attribute__" | "__declspec" | "typeof" | "decltype"
                ) {
                    return true;
                }
                word.clear();
            } else if !c.is_whitespace() {
                word.clear();
            }
        }
    }
    false
}

pub(crate) fn skip_leading_extern_linkage(hdr: &str) -> &str {
    let s = hdr.trim_start();
    if let Some(after_ext) = s.strip_prefix("extern") {
        let after_ws = after_ext.trim_start();
        if let Some(after_open_q) = after_ws.strip_prefix('"') {
            if let Some(close_q) = after_open_q.find('"') {
                return after_open_q[close_q + 1..].trim_start();
            }
        }
    }
    s
}

fn has_top_level_assignment_eq(s: &str) -> bool {
    let rest = skip_leading_template_and_typedef(skip_leading_extern_linkage(s));
    let chars: Vec<char> = rest.chars().collect();
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut angle_depth = 0usize;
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
                    // Allow `operator=`, `operator==`, `operator!=`, `operator+=`, `operator<<=`, `operator<=>`, etc.
                    let is_op_overload = if let Some(op_pos) = current_prefix.rfind("operator") {
                        let before_ok = op_pos == 0 || {
                            let prev = current_prefix[..op_pos].chars().last().unwrap_or(' ');
                            !prev.is_ascii_alphanumeric() && prev != '_'
                        };
                        let after_op = &current_prefix[op_pos + "operator".len()..];
                        before_ok && after_op.chars().all(|ch| ch.is_whitespace() || matches!(ch, '=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '%' | '^' | '&' | '|'))
                    } else {
                        false
                    };
                    if !is_op_overload {
                        return true;
                    }
                }
                _ => {}
            }
        }
        current_prefix.push(c);
        i += 1;
    }
    false
}

pub(crate) fn is_storage_container_header(hdr: &str) -> bool {
    let trimmed = hdr.trim();
    if trimmed == "namespace"
        || trimmed.starts_with("namespace ")
        || trimmed.starts_with("inline namespace ")
    {
        return true;
    }
    if trimmed.starts_with("extern \"") {
        let after_ext = skip_leading_extern_linkage(trimmed);
        return after_ext.is_empty();
    }
    let rest = skip_leading_template_and_typedef(trimmed);
    let after_kw = if rest == "class" || rest == "struct" || rest == "union" {
        return true;
    } else if let Some(r) = rest.strip_prefix("class ") {
        Some(r.trim())
    } else if let Some(r) = rest.strip_prefix("struct ") {
        Some(r.trim())
    } else if let Some(r) = rest.strip_prefix("union ") {
        Some(r.trim())
    } else {
        None
    };
    let Some(tail) = after_kw else {
        return false;
    };
    if has_function_paren_outside_angles(rest) {
        return false;
    }
    // Distinguish `struct Point` / `struct Point : Base` / `struct Point final` from variable direct-init `struct Point p`
    if !tail.contains(':') && !tail.contains('<') {
        let words: Vec<&str> = tail.split_whitespace().collect();
        if words.len() >= 2 && !matches!(*words.last().unwrap(), "final") && !words[0].starts_with("__attribute__") && !words[0].starts_with("alignas") && !words[0].starts_with("__declspec") {
            return false;
        }
    }
    true
}

fn is_function_signature_header(line: &str) -> bool {
    let trimmed = line_trimmed_for_comment_check(line);
    if trimmed.is_empty()
        || trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with('#')
        || has_unclosed_block_comment(line)
    {
        return false;
    }
    let code = strip_trailing_comment(line).trim();
    if code.is_empty()
        || code.ends_with(';')
        || code.ends_with('{')
        || code.ends_with('}')
        || code.ends_with(':')
        || code.ends_with(',')
        || code.ends_with('=')
        || has_top_level_assignment_eq(code)
    {
        return false;
    }
    if is_storage_container_header(code) {
        return false;
    }
    let rest = skip_leading_template_and_typedef(skip_leading_extern_linkage(code));
    if rest.is_empty()
        || rest == "namespace"
        || rest.starts_with("namespace ")
        || ((rest == "enum" || rest.starts_with("enum ")) && !has_function_paren_outside_angles(rest))
    {
        return false;
    }
    let first_w = rest
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()
        .unwrap_or("");
    if matches!(
        first_w,
        "if" | "else" | "for" | "while" | "do" | "switch" | "try" | "catch" | "__try" | "__except" | "__finally"
    ) {
        return false;
    }
    has_function_paren_outside_angles(rest) && rest.contains(')')
}

pub(crate) fn is_empty_function_body_header(lines: &[&str], idx: usize) -> bool {
    if is_function_signature_header(lines[idx]) {
        return true;
    }
    let trimmed = line_trimmed_for_comment_check(lines[idx]);
    if trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
        || trimmed.starts_with('#')
        || has_unclosed_block_comment(lines[idx])
    {
        return false;
    }
    let code = strip_trailing_comment(lines[idx]).trim();
    if code.starts_with(": ") && idx > 0 && is_function_signature_header(lines[idx - 1]) {
        return true;
    }
    false
}

fn is_single_line_self_contained_block(code: &str) -> bool {
    if code.starts_with(": ") && code.ends_with("{}") {
        return true;
    }
    let brace_pos = if code.ends_with("{}") {
        code.len() - 2
    } else if let Some(pos) = code.find('{') {
        pos
    } else {
        return false;
    };
    if !(code.ends_with('}') || code.ends_with("};")) {
        return false;
    }
    let before = code[..brace_pos].trim();
    if before.is_empty() || has_top_level_assignment_eq(before) {
        return false;
    }
    let rest = skip_leading_template_and_typedef(skip_leading_extern_linkage(before));
    if rest == "enum"
        || rest.starts_with("enum ")
        || rest == "struct"
        || rest.starts_with("struct ")
        || rest == "union"
        || rest.starts_with("union ")
        || rest == "class"
        || rest.starts_with("class ")
        || rest == "namespace"
        || rest.starts_with("namespace ")
        || before.starts_with("extern \"") && rest.is_empty()
    {
        return true;
    }
    if before.contains('(') && before.contains(')') {
        let first_w = rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("");
        if !matches!(first_w, "if" | "while" | "for" | "switch" | "catch" | "__except") {
            return true;
        }
    }
    false
}

fn count_braces_outside_literals(code: &str) -> (usize, usize) {
    if !code.contains('{') && !code.contains('}') {
        return (0, 0);
    }
    let bytes = code.as_bytes();
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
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
            if i + 1 < bytes.len() && b == b'/' {
                if bytes[i + 1] == b'/' {
                    break;
                }
                if bytes[i + 1] == b'*' {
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
            }
            if b == b'{' {
                opens += 1;
            } else if b == b'}' {
                closes += 1;
            }
        }
        i += 1;
    }
    (opens, closes)
}

pub(crate) fn find_raw_string_end_delim(line: &str) -> Option<String> {
    if !line.contains("R\"") {
        return None;
    }
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i] == b'R' && bytes[i + 1] == b'"' {
            let prev_ok = i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_');
            if prev_ok {
                if let Some(rel_open) = line[i + 2..].find('(') {
                    let delim = &line[i + 2..i + 2 + rel_open];
                    if !delim.contains(' ') && !delim.contains('\\') && !delim.contains('"') {
                        let end_pat = format!("){}\"", delim);
                        let after_open = &line[i + 2 + rel_open + 1..];
                        if !after_open.contains(&end_pat) {
                            return Some(end_pat);
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn mark_blank_before_block_header(
    lines: &[&str],
    in_macro: &[bool],
    in_comment: &[bool],
    in_raw_str: &[bool],
    brace_line_idx: usize,
    brace_is_standalone: bool,
    insert_before: &mut [bool],
) -> String {
    let brace_tabs = lines[brace_line_idx].bytes().take_while(|&b| b == b'\t').count();
    let mut hdr_end = brace_line_idx;
    let mut h = brace_line_idx;

    if brace_is_standalone && h > 0 {
        h -= 1;
        hdr_end = h + 1;
        while h > 0 && !in_macro[h - 1] && !in_raw_str[h - 1] {
            let ht = lines[h].bytes().take_while(|&b| b == b'\t').count();
            let hs = lines[h].trim_start();
            if ht > brace_tabs || hs.starts_with(':') || hs.starts_with(')') {
                h -= 1;
            } else {
                break;
            }
        }
    } else if !brace_is_standalone {
        while h > 0 && !in_macro[h - 1] && !in_raw_str[h - 1] {
            let hs = lines[h].trim_start();
            if hs.starts_with(':') || hs.starts_with(')') {
                h -= 1;
            } else {
                break;
            }
        }
    }

    while h > 0 && !in_macro[h - 1] && !in_comment[h - 1] {
        let prev_hs = lines[h - 1].trim_start();
        if (prev_hs.starts_with("template ") || prev_hs.starts_with("template<"))
            && !prev_hs.trim_end().ends_with(';')
        {
            h -= 1;
        } else {
            break;
        }
    }

    let hdr_text = if brace_is_standalone && h < hdr_end {
        lines[h..hdr_end]
            .iter()
            .map(|s| strip_trailing_comment(s).trim())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        let code = strip_trailing_comment(lines[brace_line_idx]).trim();
        code.strip_suffix('{').unwrap_or(code).trim().to_string()
    };

    // Step above any attached doc/line comments immediately preceding this block
    let mut top = h;
    while top > 0 {
        let prev_t = lines[top - 1].trim();
        if in_comment[top - 1]
            || prev_t.starts_with("//")
            || prev_t.starts_with("/*")
            || prev_t.starts_with('*')
        {
            top -= 1;
        } else {
            break;
        }
    }

    if top > 0 {
        let above = lines[top - 1];
        let above_trim = above.trim();
        let above_code = strip_trailing_comment(above).trim();
        let is_container_or_section_open = above_trim.is_empty()
            || in_macro[top - 1]
            || above.trim_end().ends_with('\\')
            || above_code == "{"
            || above_code.ends_with('{')
            || matches!(above_code, "public:" | "private:" | "protected:")
            || above_trim.starts_with("#ifdef")
            || above_trim.starts_with("#ifndef")
            || above_trim.starts_with("#if ")
            || above_trim.starts_with("#if(")
            || above_trim.starts_with("#elif")
            || above_trim.starts_with("#else");
        if !is_container_or_section_open {
            insert_before[top] = true;
        }
    }

    hdr_text
}

fn mark_blank_after_block_close(lines: &[&str], close_line_idx: usize, insert_before: &mut [bool]) {
    let n = lines.len();
    if close_line_idx + 1 >= n {
        return;
    }
    let nxt_trim = lines[close_line_idx + 1].trim();
    let nxt_code = strip_trailing_comment(lines[close_line_idx + 1]).trim();
    if !nxt_trim.is_empty()
        && !nxt_code.starts_with('}')
        && !nxt_trim.starts_with("#endif")
        && !nxt_trim.starts_with("#else")
        && !nxt_trim.starts_with("#elif")
    {
        insert_before[close_line_idx + 1] = true;
    }
}

pub(crate) fn ensure_blank_line_between_self_contained_blocks(file: &mut String) {
    let updated = {
        let lines: Vec<&str> = file.lines().collect();
        if lines.is_empty() {
            return;
        }

        let n = lines.len();
        let mut in_macro = vec![false; n];
        let mut in_comment = vec![false; n];
        let mut in_raw_str = vec![false; n];

        let mut macro_cont = false;
        let mut block_comment = false;
        let mut raw_end: Option<String> = None;

        for i in 0..n {
            let l = lines[i];
            let t = l.trim();

            if let Some(ref end_pat) = raw_end {
                in_raw_str[i] = true;
                if l.contains(end_pat.as_str()) {
                    raw_end = None;
                }
                continue;
            }

            if block_comment {
                in_comment[i] = true;
                if t.contains("*/") {
                    block_comment = false;
                }
                continue;
            }

            if macro_cont {
                in_macro[i] = true;
                macro_cont = l.trim_end().ends_with('\\');
                continue;
            }

            if t.starts_with('#') && l.trim_end().ends_with('\\') {
                in_macro[i] = true;
                macro_cont = true;
                continue;
            }

            if t.starts_with("/*") {
                in_comment[i] = true;
                if !t.contains("*/") {
                    block_comment = true;
                }
                continue;
            }

            if has_unclosed_block_comment(l) {
                block_comment = true;
            }

            if let Some(end_pat) = find_raw_string_end_delim(l) {
                raw_end = Some(end_pat);
            }
        }

        let mut insert_before = vec![false; n];

        // Separate #include groups from #define groups, and ensure blank lines around multiline #define blocks.
        for i in 0..n {
            if !in_comment[i] && !in_raw_str[i] {
                let t = lines[i].trim_start();
                if t.starts_with("#define") && i > 0 && lines[i - 1].trim_start().starts_with("#include") {
                    insert_before[i] = true;
                } else if t.starts_with("#include")
                    && i > 0
                    && (lines[i - 1].trim_start().starts_with("#define") || in_macro[i - 1])
                {
                    insert_before[i] = true;
                }
            }
        }

        let mut m_idx = 0usize;
        while m_idx < n {
            let t = lines[m_idx].trim_start();
            if t.starts_with("#define") && lines[m_idx].trim_end().ends_with('\\') {
                let start_m = m_idx;
                let mut end_m = m_idx;
                let mut in_mc_comment = has_unclosed_block_comment(lines[m_idx]);
                while end_m + 1 < n && (lines[end_m].trim_end().ends_with('\\') || in_mc_comment) {
                    end_m += 1;
                    if in_mc_comment {
                        if lines[end_m].contains("*/") {
                            in_mc_comment = false;
                        }
                    } else if has_unclosed_block_comment(lines[end_m]) {
                        in_mc_comment = true;
                    }
                }
                if end_m > start_m {
                    let mut top = start_m;
                    while top > 0 {
                        let pt = lines[top - 1].trim();
                        if pt.starts_with("//") || pt.starts_with("/*") || pt.starts_with('*') || pt.ends_with("*/") {
                            top -= 1;
                        } else {
                            break;
                        }
                    }
                    if top > 0 {
                        let prev = lines[top - 1].trim();
                        if !prev.is_empty()
                            && prev != "{"
                            && !prev.starts_with("#ifdef")
                            && !prev.starts_with("#ifndef")
                            && !prev.starts_with("#if ")
                            && !prev.starts_with("#if(")
                        {
                            insert_before[top] = true;
                        }
                    }
                    if end_m + 1 < n {
                        let next = lines[end_m + 1].trim();
                        if !next.is_empty()
                            && next != "}"
                            && next != "};"
                            && !next.starts_with("#endif")
                            && !next.starts_with("#else")
                            && !next.starts_with("#elif")
                        {
                            insert_before[end_m + 1] = true;
                        }
                    }
                }
                m_idx = end_m + 1;
            } else {
                m_idx += 1;
            }
        }

        // Stack of (ScopeKind, is_self_contained_block). Index 0 is the root file scope.
        let mut stack: Vec<(ScopeKind, bool)> = vec![(ScopeKind::StorageContainer, false)];
        let mut preproc_saved_stacks: Vec<Vec<(ScopeKind, bool)>> = Vec::new();

        for i in 0..n {
            if in_macro[i] || in_comment[i] || in_raw_str[i] {
                continue;
            }
            let l = lines[i];
            let trimmed = line_trimmed_for_comment_check(l);
            if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
                continue;
            }

            if trimmed.starts_with('#') {
                if trimmed.starts_with("#ifdef")
                    || trimmed.starts_with("#ifndef")
                    || trimmed.starts_with("#if ")
                    || trimmed.starts_with("#if(")
                {
                    preproc_saved_stacks.push(stack.clone());
                } else if trimmed.starts_with("#elif") || trimmed.starts_with("#else") {
                    if let Some(saved) = preproc_saved_stacks.last() {
                        stack = saved.clone();
                    }
                } else if trimmed.starts_with("#endif") {
                    preproc_saved_stacks.pop();
                }
                continue;
            }

            if !l.contains('{') && !l.contains('}') {
                continue;
            }

            let code = strip_trailing_comment(l).trim();
            if code.is_empty() {
                continue;
            }

            let (opens, closes) = count_braces_outside_literals(code);
            if opens == 0 && closes == 0 {
                continue;
            }

            let in_storage = stack.last().map(|(k, _)| *k == ScopeKind::StorageContainer).unwrap_or(true);

            // Single-line balanced braces on the same line (e.g. `enum Foo { A, B };`, `Payload p{};`, `if (x) { return; }`)
            if opens == closes {
                // Handle `} else {` / `} catch (...) {` where closes == 1 and opens == 1, starting with `}`
                if code.starts_with('}') && code.ends_with('{') {
                    if stack.len() > 1 {
                        stack.pop();
                    }
                    stack.push((ScopeKind::ExecutionOrValue, false));
                    continue;
                }
                if in_storage && is_single_line_self_contained_block(code) {
                    let _ = mark_blank_before_block_header(
                        &lines,
                        &in_macro,
                        &in_comment,
                        &in_raw_str,
                        i,
                        false,
                        &mut insert_before,
                    );
                    mark_blank_after_block_close(&lines, i, &mut insert_before);
                }
                continue;
            }

            // Net closing braces on this line (`}`, `};`, `} as;`, `} while (...);`, etc.)
            if closes > opens {
                let diff = closes - opens;
                let mut closed_self_contained = false;
                for _ in 0..diff {
                    if stack.len() > 1 {
                        if let Some((_, was_sc)) = stack.pop() {
                            if was_sc {
                                closed_self_contained = true;
                            }
                        }
                    }
                }
                if closed_self_contained
                    && !code.starts_with("} else")
                    && !code.starts_with("} while")
                    && !code.starts_with("} catch")
                {
                    mark_blank_after_block_close(&lines, i, &mut insert_before);
                }
                continue;
            }

            // Net opening braces on this line (`opens > closes`)
            let diff = opens - closes;
            if in_storage && diff == 1 {
                let brace_is_standalone = code == "{";
                let prev_is_var_init = brace_is_standalone && i > 0 && {
                    let prev_code = strip_trailing_comment(lines[i - 1]).trim();
                    prev_code.ends_with('=')
                        || (!prev_code.is_empty()
                            && !prev_code.contains('(')
                            && !is_storage_container_header(prev_code)
                            && {
                                let r = skip_leading_template_and_typedef(skip_leading_extern_linkage(prev_code));
                                r != "enum" && !r.starts_with("enum ")
                            })
                };
                let is_var_brace_init = (!brace_is_standalone && code.contains('=')) || prev_is_var_init;
                if !is_var_brace_init && (brace_is_standalone || is_storage_container_header(code.strip_suffix('{').unwrap_or(code))) {
                    let hdr = mark_blank_before_block_header(
                        &lines,
                        &in_macro,
                        &in_comment,
                        &in_raw_str,
                        i,
                        brace_is_standalone,
                        &mut insert_before,
                    );
                    let child_kind = if is_storage_container_header(&hdr) {
                        ScopeKind::StorageContainer
                    } else {
                        ScopeKind::ExecutionOrValue
                    };
                    stack.push((child_kind, true));
                    continue;
                }
            }

            for _ in 0..diff {
                stack.push((ScopeKind::ExecutionOrValue, false));
            }
        }

        let mut any_inserted = false;
        let mut out = Vec::<&str>::with_capacity(n + 64);
        for i in 0..n {
            if insert_before[i] && !out.last().map(|s| s.trim().is_empty()).unwrap_or(true) && !lines[i].trim().is_empty() {
                out.push("");
                any_inserted = true;
            }
            out.push(lines[i]);
        }
        if any_inserted || !file.ends_with('\n') || file.contains('\r') {
            let mut s = out.join("\n");
            s.push('\n');
            Some(s)
        } else {
            None
        }
    };
    if let Some(s) = updated {
        *file = s;
    }
}

pub fn detect_indentation(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b'\t').count()
}

fn fix_indentation<'a>(line: &'a str, current: usize, target: usize) -> Cow<'a, str> {
    if current == target {
        return Cow::Borrowed(line);
    }
    if current < target {
        let mut out = String::with_capacity((target - current) + line.len());
        for _ in current..target {
            out.push('\t');
        }
        out.push_str(line);
        Cow::Owned(out)
    } else {
        let mut rest = line;
        for _ in target..current {
            rest = remove_single_tab(rest);
        }
        Cow::Borrowed(rest)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IndentBraceKind {
    Normal,
    NoIndent,
    CaseBlock,
    ChainOpen,
}

fn scan_line_brace_balance(code: &str) -> (usize, usize, usize) {
    if !code.contains('{') && !code.contains('}') {
        return (0, 0, 0);
    }
    let bytes = code.as_bytes();
    let mut leading_closes = 0usize;
    let mut trailing_closes = 0usize;
    let mut unmatched_opens = 0usize;
    let mut seen_non_close_code = false;
    let mut in_string = false;
    let mut in_char = false;
    let mut escaped = false;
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
            seen_non_close_code = true;
            in_string = !in_string;
            i += 1;
            continue;
        }
        if b == b'\'' && !in_string {
            seen_non_close_code = true;
            in_char = !in_char;
            i += 1;
            continue;
        }
        if !in_string && !in_char {
            if i + 1 < bytes.len() && b == b'/' {
                if bytes[i + 1] == b'/' {
                    break;
                }
                if bytes[i + 1] == b'*' {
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
            }
            if b == b'{' {
                seen_non_close_code = true;
                unmatched_opens += 1;
            } else if b == b'}' {
                if unmatched_opens > 0 {
                    unmatched_opens -= 1;
                } else if !seen_non_close_code {
                    leading_closes += 1;
                } else {
                    trailing_closes += 1;
                }
            } else if b.is_ascii() {
                if !b.is_ascii_whitespace() {
                    seen_non_close_code = true;
                }
            } else {
                let ch = code[i..].chars().next().unwrap_or(' ');
                if !ch.is_whitespace() {
                    seen_non_close_code = true;
                }
                i += ch.len_utf8();
                continue;
            }
        }
        i += 1;
    }
    (leading_closes, trailing_closes, unmatched_opens)
}

fn ends_with_expr_continuation_op(code_part: &str) -> bool {
    let t = code_part.trim_end();
    if t.is_empty() || t.ends_with(';') || t.ends_with('{') || t.ends_with('}') || t.ends_with(':') {
        return false;
    }
    t.ends_with(|c: char| matches!(c, '|' | '&' | '^' | '+' | '-' | '*' | '/' | '%' | '=' | '?'))
        || t.ends_with("<<")
        || t.ends_with(">>")
}

fn is_leading_member_chain_call(code_part: &str) -> bool {
    let t = code_part.trim_start();
    let member_rest = if let Some(r) = t.strip_prefix("->") {
        if r.starts_with('*') {
            None
        } else {
            Some(r)
        }
    } else if let Some(r) = t.strip_prefix('.') {
        if r.starts_with('.') || r.starts_with('*') {
            None
        } else {
            Some(r)
        }
    } else {
        None
    };
    if let Some(rest) = member_rest {
        let mut chars = rest.chars();
        if let Some(first) = chars.next() {
            if first.is_ascii_alphabetic() || first == '_' {
                for ch in chars {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        continue;
                    }
                    return ch == '(' || ch == '<';
                }
            }
        }
    }
    false
}

fn starts_with_expr_continuation_token(code_part: &str) -> bool {
    let t = code_part.trim_start();
    if t == "&&" || t.starts_with("&& ") || t == "||" || t.starts_with("|| ") {
        return true;
    }
    is_leading_member_chain_call(t)
}

pub(crate) fn fix_indentation_levels(file: &mut String) {
    let updated = {
        let lines: Vec<&str> = file.lines().collect();
        let mut result: Vec<Cow<'_, str>> = Vec::with_capacity(lines.len());
        let mut indent_level: usize = 0;
        let mut brace_stack = Vec::<IndentBraceKind>::new();
        let mut pending_no_indent_brace = false;
        let mut in_block_comment = false;
        let mut in_macro_cont = false;
        let mut in_macro_block_comment = false;
        let mut expr_cont_active = false;
        let mut raw_end: Option<String> = None;

        for line in lines {
            if let Some(ref end_pat) = raw_end {
                result.push(Cow::Borrowed(line));
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if in_macro_cont {
                result.push(Cow::Borrowed(line));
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

            let trimmed = line.trim();
            if trimmed.is_empty() {
                result.push(Cow::Borrowed(""));
                continue;
            }

            if let Some(pos) = line.find(COMMENT_COL0_SENTINEL) {
                let payload = &line[pos + COMMENT_COL0_SENTINEL.len_utf8()..];
                let payload_trim = payload.trim();
                if in_block_comment {
                    if payload_trim.contains("*/") {
                        in_block_comment = false;
                    }
                } else if payload_trim.starts_with("/*") && !payload_trim.contains("*/") {
                    in_block_comment = true;
                }
                result.push(Cow::Borrowed(payload));
                continue;
            }

            if let Some(pos) = line.find(COMMENT_OFFSET_SENTINEL) {
                let payload = &line[pos + COMMENT_OFFSET_SENTINEL.len_utf8()..];
                let payload_trim = payload.trim();
                if in_block_comment {
                    if payload_trim.contains("*/") {
                        in_block_comment = false;
                    }
                } else if payload_trim.starts_with("/*") && !payload_trim.contains("*/") {
                    in_block_comment = true;
                }
                if indent_level == 0 {
                    result.push(Cow::Borrowed(payload));
                } else {
                    result.push(Cow::Owned(format!("{}{}", "\t".repeat(indent_level), payload)));
                }
                continue;
            }

            if in_block_comment {
                if indent_level == 0 {
                    result.push(Cow::Borrowed(line));
                } else {
                    let current_level = detect_indentation(line);
                    result.push(fix_indentation(line, current_level, indent_level));
                }
                if trimmed.contains("*/") {
                    in_block_comment = false;
                }
                continue;
            }

            if trimmed.starts_with("/*") {
                if !trimmed.contains("*/") {
                    in_block_comment = true;
                }
                if indent_level == 0 {
                    result.push(Cow::Borrowed(line));
                } else {
                    let current_level = detect_indentation(line);
                    result.push(fix_indentation(line, current_level, indent_level));
                }
                continue;
            }

            if trimmed.starts_with("//") {
                let current_level = detect_indentation(line);
                result.push(fix_indentation(line, current_level, indent_level));
                continue;
            }

            if trimmed.starts_with('#') {
                result.push(Cow::Borrowed(trimmed));
                in_macro_block_comment = has_unclosed_block_comment(trimmed);
                in_macro_cont = trimmed.ends_with('\\') || in_macro_block_comment;
                continue;
            }

            let code_part = strip_trailing_comment(trimmed).trim_end();
            let has_trailing_comment = code_part.len() < trimmed.len();

            if (code_part.starts_with("namespace ") || code_part == "namespace" || code_part.starts_with("inline namespace "))
                && !code_part.contains(';')
                && !code_part.contains('=')
            {
                expr_cont_active = false;
                if code_part.ends_with('{') {
                    let current_level = detect_indentation(line);
                    result.push(fix_indentation(line, current_level, indent_level));
                    brace_stack.push(IndentBraceKind::NoIndent);
                    if has_unclosed_block_comment(line) {
                        in_block_comment = true;
                    }
                    continue;
                } else {
                    pending_no_indent_brace = true;
                }
            } else if code_part.starts_with("extern \"") && skip_leading_extern_linkage(code_part).trim() == "{" {
                expr_cont_active = false;
                let current_level = detect_indentation(line);
                result.push(fix_indentation(line, current_level, indent_level));
                brace_stack.push(IndentBraceKind::NoIndent);
                if has_unclosed_block_comment(line) {
                    in_block_comment = true;
                }
                continue;
            } else if code_part.starts_with("extern \"") && skip_leading_extern_linkage(code_part).is_empty() {
                pending_no_indent_brace = true;
            }

            let (leading_closes, trailing_closes, unmatched_opens) = scan_line_brace_balance(code_part);
            if leading_closes > 0 {
                expr_cont_active = false;
            }

            let mut closed_case_block = false;
            let mut closed_chain_block = false;
            for _ in 0..leading_closes {
                match brace_stack.pop().unwrap_or(IndentBraceKind::Normal) {
                    IndentBraceKind::Normal => {
                        if indent_level > 0 {
                            indent_level -= 1;
                        }
                    }
                    IndentBraceKind::NoIndent => {}
                    IndentBraceKind::CaseBlock => {
                        closed_case_block = true;
                    }
                    IndentBraceKind::ChainOpen => {
                        indent_level = indent_level.saturating_sub(2);
                        closed_chain_block = true;
                    }
                }
            }

            let is_case_block_open = unmatched_opens == 1
                && leading_closes == 0
                && (code_part.starts_with("case ")
                    || code_part.starts_with("case(")
                    || code_part.starts_with("default:")
                    || code_part.starts_with("default :"))
                && code_part.contains(':')
                && code_part.ends_with('{')
                && !code_part.ends_with("{}");
            let is_leading_cont = leading_closes == 0 && starts_with_expr_continuation_token(code_part);
            let is_member_chain_cont = leading_closes == 0 && is_leading_member_chain_call(code_part);

            let target_indent = if code_part.starts_with(": ") {
                indent_level + 1
            } else if closed_case_block || is_case_block_open {
                indent_level.saturating_sub(1)
            } else if closed_chain_block || expr_cont_active || (is_leading_cont && unmatched_opens <= 1) {
                indent_level + 1
            } else {
                indent_level
            };
            let current_level = detect_indentation(line);
            result.push(fix_indentation(line, current_level, target_indent));

            for _ in 0..trailing_closes {
                expr_cont_active = false;
                match brace_stack.pop().unwrap_or(IndentBraceKind::Normal) {
                    IndentBraceKind::Normal => {
                        if indent_level > 0 {
                            indent_level -= 1;
                        }
                    }
                    IndentBraceKind::NoIndent | IndentBraceKind::CaseBlock => {}
                    IndentBraceKind::ChainOpen => {
                        indent_level = indent_level.saturating_sub(2);
                    }
                }
            }

            if unmatched_opens > 0 {
                expr_cont_active = false;
                for idx_open in 0..unmatched_opens {
                    if idx_open == 0 && pending_no_indent_brace {
                        brace_stack.push(IndentBraceKind::NoIndent);
                        pending_no_indent_brace = false;
                    } else if idx_open == 0 && is_case_block_open {
                        brace_stack.push(IndentBraceKind::CaseBlock);
                    } else if idx_open == 0 && (is_member_chain_cont || closed_chain_block) && unmatched_opens == 1 {
                        brace_stack.push(IndentBraceKind::ChainOpen);
                        indent_level += 2;
                    } else {
                        brace_stack.push(IndentBraceKind::Normal);
                        indent_level += 1;
                    }
                }
            } else {
                if code_part != "{"
                    && !code_part.starts_with("namespace")
                    && !code_part.starts_with("inline namespace")
                    && !(code_part.starts_with("extern \"") && skip_leading_extern_linkage(code_part).is_empty())
                {
                    pending_no_indent_brace = false;
                }
                if ends_with_expr_continuation_op(code_part) && (has_trailing_comment || expr_cont_active) {
                    expr_cont_active = true;
                } else {
                    expr_cont_active = false;
                }
            }

            if has_unclosed_block_comment(line) {
                in_block_comment = true;
            }
            if let Some(end_pat) = find_raw_string_end_delim(line) {
                raw_end = Some(end_pat);
            }
        }
        let mut out = result.join("\n");
        out.push('\n');
        out
    };
    *file = updated;
}


pub(crate) fn remove_blank_lines_from_blocks(file: &mut String) {
    let updated = {
        let lines: Vec<&str> = file.trim().lines().collect();
        let mut result: Vec<&str> = Vec::with_capacity(lines.len());
        let mut in_block = false;
        let mut prev_non_empty: &str = "";
        let mut raw_end: Option<String> = None;
        for line in lines {
            if let Some(ref end_pat) = raw_end {
                result.push(line);
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if let Some(end_pat) = find_raw_string_end_delim(line) {
                raw_end = Some(end_pat);
                result.push(line);
                continue;
            }
            let trimmed = line.trim();
            let is_ns_or_extern = prev_non_empty.starts_with("namespace ")
                || prev_non_empty == "namespace"
                || prev_non_empty.starts_with("inline namespace ")
                || (prev_non_empty.starts_with("extern \"") && skip_leading_extern_linkage(prev_non_empty).is_empty());
            let is_type_def = prev_non_empty.starts_with("class ")
                || prev_non_empty.starts_with("struct ")
                || prev_non_empty.starts_with("typedef struct")
                || prev_non_empty.starts_with("union ")
                || prev_non_empty.starts_with("typedef union")
                || prev_non_empty.starts_with("enum ")
                || prev_non_empty.starts_with("typedef enum");
            let is_init_eq = prev_non_empty.ends_with('=');
            let at_block_end = in_block && (line.starts_with('}') || line == "}" || line == "};");
            if !in_block && line == "{" && !is_ns_or_extern && !is_type_def && !is_init_eq {
                in_block = true;
            } else if at_block_end {
                in_block = false;
            }
            if !trimmed.is_empty() {
                prev_non_empty = trimmed;
            }
            if in_block && !check_line_is_blank(line) {
                result.push(line);
            } else if !in_block {
                result.push(line);
            }
        }
        let joined = result.join("\n");
        let mut out = joined.trim_end().to_string();
        out.push('\n');
        out
    };
    *file = updated;
}

pub(crate) fn ensure_no_consecutive_blank_lines(file: &mut String) {
    let updated = {
        let lines: Vec<&str> = file.trim().lines().collect();
        let mut result: Vec<&str> = Vec::with_capacity(lines.len());
        for (i, &line) in lines.iter().enumerate() {
            if i + 1 < lines.len() && check_line_is_blank(line) {
                if let Some(&prev) = result.last() {
                    if !check_line_is_blank(prev) {
                        result.push(line);
                    }
                }
                continue;
            }
            result.push(line);
        }
        let joined = result.join("\n");
        let mut out = joined.trim_end().to_string();
        out.push('\n');
        out
    };
    *file = updated;
}

//TODO: make a function that scans for the specific constructs that get aggressively formatted (e.g., maps)
pub fn scan_for_lines_before_blank_lines(file: &str) -> Vec<(usize, String)> {
    let mut result = Vec::<(usize, String)>::new();
    let lines: Vec<&str> = file.lines().collect();
    let mut open_braces = 0;
    for (i, &line) in lines.iter().enumerate() {
        // only add lines that are inside of blocks
        if line.contains('{') { open_braces += 1; }
        if line.contains('}') { open_braces -= 1; }
        if open_braces > 0 && i + 1 < lines.len() {
            let has_no_visible_chars = lines[i + 1]
                .chars()
                .all(|x| x.is_whitespace() || x == '\t');
            if lines[i + 1].is_empty() || has_no_visible_chars {
                result.push((i + 1, line.to_string()));
            }
        }
    }
    result
}


pub fn add_blank_lines_back(file: &mut String, target_lines: Vec<(usize, String)>) {
    let mut lines: Vec<String> = file.lines().map(|x| x.to_string()).collect();
    // prinln!("{:#?}", &target_lines);
    for mut entry in target_lines.clone() {
        if lines.len() > entry.0+1 {
            let line = spaces_to_tabs(&entry.1);
            if lines[entry.0] == line {
                lines.insert(entry.0+1, "".to_string());
            }
            else {
                let mut idx = entry.0;
                'Inner: for i in (0..entry.0).rev() {
                    if &i < &lines.len() {
                        if &lines[i] == &line {
                            idx = i+1;
                            break 'Inner;
                        }
                    }
                }
                lines.insert(idx, "".to_string());
            }
        }
        else {
            let line = spaces_to_tabs(&entry.1);
            let mut idx = entry.0;
            'Inner: for i in (0..entry.0).rev() {
                if &i < &lines.len() {
                    if &lines[i] == &line {
                        idx = i+1;
                        break 'Inner;
                    }
                }
            }
            lines.insert(idx, "".to_string());
        }
    }
    *file = lines.join("\n");
}

