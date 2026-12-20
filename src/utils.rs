use std::{borrow::Cow, fs::File, io::Error, io::Write};
use regex::Regex;

use crate::options::{self, TxtOpts};
use crate::{comment_utils, indent_utils, preproc_utils, spacing_utils, style_utils, wrap_utils};

pub use crate::style_utils::Style;

pub trait StringUtils {
    fn substring(&self, start: usize, len: usize) -> &str;
    fn at(&self, current: usize) -> Option<char>;
}

impl StringUtils for str {
    fn substring(&self, start: usize, len: usize) -> &str {
        let mut char_pos = 0;
        let mut byte_start = 0;
        let mut it = self.chars();
        loop {
            if char_pos == start {
                break;
            }
            if let Some(c) = it.next() {
                char_pos += 1;
                byte_start += c.len_utf8();
            } else {
                break;
            }
        }
        char_pos = 0;
        let mut byte_end = byte_start;
        loop {
            if char_pos == len {
                break;
            }
            if let Some(c) = it.next() {
                char_pos += 1;
                byte_end += c.len_utf8();
            } else {
                break;
            }
        }
        self.get(byte_start..byte_end).unwrap()
    }

    fn at(&self, current: usize) -> Option<char> {
        if current < self.len() {
            return self.chars().nth(current);
        }
        None
    }
}

pub fn post_process_formatted_code(
    result: String,
    style: Style,
    max_width: usize,
    trim_leading: bool,
) -> String {
    let mut out = preproc_utils::sort_include_groups(&result);
    style_utils::format_else_lines(&mut out, &style);
    style_utils::close_empty_curly_brace_blocks(&mut out);
    out = spacing_utils::fix_stars(&out);
    tidy_up_loose_ends_with_width(&mut out, style, max_width);
    if trim_leading {
        out = out.trim_start().to_string();
    }
    out
}

pub fn tidy_up_loose_ends(file: &mut String, style: Style) {
    tidy_up_loose_ends_with_width(file, style, options::DEFAULT_C_MAX_WIDTH);
}

pub fn tidy_up_loose_ends_with_width(file: &mut String, style: Style, max_width: usize) {
    let ensured: Option<String> = {
        let mut out = Vec::with_capacity(file.bytes().filter(|&b| b == b'\n').count() + 1);
        let mut any_changed = file.contains('\r');
        let mut raw_end: Option<String> = None;
        for line in file.lines() {
            if let Some(ref end_pat) = raw_end {
                out.push(Cow::Borrowed(line));
                if line.contains(end_pat) {
                    raw_end = None;
                }
                continue;
            }
            if let Some(end_pat) = indent_utils::find_raw_string_end_delim(line) {
                out.push(Cow::Borrowed(line));
                raw_end = Some(end_pat);
                continue;
            }
            if line.contains(',') && !line.contains("R\"") {
                let c = spacing_utils::ensure_space_after_char_cow(line, ',');
                if matches!(c, Cow::Owned(_)) {
                    any_changed = true;
                }
                out.push(c);
            } else {
                out.push(Cow::Borrowed(line));
            }
        }
        if any_changed {
            Some(out.join("\n"))
        } else {
            None
        }
    };
    if let Some(s) = ensured {
        *file = s;
    } else if file.ends_with('\n') {
        file.pop();
    }
    indent_utils::remove_blank_lines_from_blocks(file);
    indent_utils::ensure_no_consecutive_blank_lines(file);
    comment_utils::ensure_proper_doc_comment_spacing(file);
    indent_utils::fix_indentation_levels(file);
    file.retain(|c| {
        c != comment_utils::COMMENT_OFFSET_SENTINEL && c != comment_utils::COMMENT_COL0_SENTINEL
    });
    preproc_utils::shift_back_preproc_lines(file);
    style_utils::join_single_line_constructs(file, style);
    indent_utils::ensure_blank_line_between_self_contained_blocks(file);
    indent_utils::ensure_no_consecutive_blank_lines(file);
    wrap_utils::format_long_lines(file, max_width, style);
    preproc_utils::align_multiline_define_backslashes(file, max_width);
}

fn line_has_no_alphanumeric(line: &str) -> bool {
    !line.chars().any(|c| c.is_alphanumeric())
}

pub fn write_file(path: &str, contents: &[u8]) -> Result<(), Error> {
    let mut dest = File::create(path).unwrap();
    dest.write_all(contents)
}

pub fn extract_txt_opts(args: Vec<&str>) -> options::TxtOpts {
    let start = args.iter().position(|x| x == &"-o" || x == &"--opts").unwrap() + 1;
    let remainder = args[start..].iter().copied().collect::<Vec<&str>>();
    let pattern = Regex::new(r"\s-\w").unwrap();
    let remainder_string = remainder.join(" ");
    let matches = pattern
        .find_iter(&remainder_string)
        .map(|x| x.as_str())
        .collect::<Vec<&str>>();
    let end: usize = if !matches.is_empty() {
        let flag = remainder
            .iter()
            .filter(|x| x.contains('-'))
            .copied()
            .next()
            .unwrap();
        args[start..].iter().position(|x| x == &flag).unwrap() + start
    } else {
        args.len()
    };
    let opts = args[start..end]
        .iter()
        .map(|s| s.parse::<usize>().expect("Error parsing number."))
        .collect::<Vec<usize>>();
    TxtOpts {
        columns: opts[0],
        spacing: opts[1],
    }
}

pub fn intersperse<T: Clone>(vec: Vec<T>, value: T) -> Vec<T> {
    if vec.is_empty() {
        return vec;
    }
    let mut result = Vec::<T>::new();
    for item in vec {
        result.push(item);
        result.push(value.clone());
    }
    result.pop();
    result
}

pub fn median(lengths: &Vec<usize>) -> usize {
    let mut sorted_list = lengths.clone();
    sorted_list.sort();
    let idx = sorted_list.len() / 2;
    sorted_list[idx]
}

pub fn check_for_even_line_length(lines: &Vec<&str>) -> bool {
    let line_lens = lines.iter().map(|x| x.len()).collect::<Vec<usize>>();
    let med = median(&line_lens);
    let check_val = (med as f32 * 0.8).ceil();
    let mut count = 0;
    for (i, &len) in line_lens.iter().enumerate() {
        if (len as f32) < check_val && i != 0 {
            count += 1;
        }
    }
    count == 0
}

pub const FILE_EXTENSIONS: &[&str] = &[
    ".cpp", ".cc", ".C", ".c", ".hpp", ".hh", ".H", ".h", ".txt",
];

pub fn ends_with_brace(line: &str) -> bool {
    line.trim_end().ends_with('{')
}

pub(crate) fn check_line_is_blank(line: &str) -> bool {
    line.is_empty() || line.chars().all(|x| x.is_whitespace() || x == '\t')
}

pub fn infer_file_type(filepath: &str) -> &'static str {
    for &item in FILE_EXTENSIONS {
        if filepath.ends_with(item) {
            return item;
        }
    }
    for &item in FILE_EXTENSIONS {
        if filepath.contains(item) {
            return item;
        }
    }
    "unknown"
}

pub fn get_file_extensions_list() -> &'static [&'static str] {
    // .cpp has to stay before .c, otherwise it breaks
    FILE_EXTENSIONS
}

pub fn display_file_extensions() {
    for &line in get_file_extensions_list() {
        println!("{}", line);
    }
}

pub fn check_valid_file_ext(path: &str) -> bool {
    get_file_extensions_list().iter().any(|&ext| path.contains(ext))
}

pub fn print_usage() {
    println!(
        "
USAGE:\nblfmt [flags + opts] <file-path>

FLAGS:
    -h or --help
    -w or --write
    -  or --stdin <file-ext> (or --stdin=<file-ext>)
(C/C++ only):
    -s or --style allman|knr|stroustrup(default) (or -s=..., --style=...)
    -m or --max-width <columns> (default: 100; or -m=..., --max-width=..., --width=...)
(Txt only):
    -o, --opts, or --options <columns> <spacing> (or --opts=<columns>,<spacing>)
    -t or --titles \"Places\" \"where\" \"you\" \"want\" \"paragraphs\" ...
    (Flags and options may be placed in any order)
"
    );
}

pub fn write_results(path: &str, results: &str) {
    let ok = write_file(path, results.as_bytes());
    match ok {
        Ok(_) => println!("Successfully wrote: '{}'", path),
        Err(e) => println!("Error during `format_txt_file()`: {}", e),
    };
}

pub fn print_results(results: &str) {
    println!("{}", results);
}
