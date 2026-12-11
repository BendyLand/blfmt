use crate::{group, options, utils, c_format, cpp_format, txt_format, c_ast, cpp_ast};
use std::fs;

pub fn format_c_file(path: &str, style: utils::Style, max_width: usize, write_arg: bool, text: String) {
    let contents = if !text.is_empty() {
        text
    } else {
        std::fs::read_to_string(path).unwrap_or_default()
    };
    if contents.is_empty() {
        println!("'{}' not found.", path);
        return;
    }
    let ast = c_format::parse_existing_c_file(&contents);
    let result = c_ast::traverse_c_ast_with_width(&ast, &contents, style, max_width);
    if write_arg { utils::write_results(path, &result); }
    else { utils::print_results(&result); }
}

pub fn format_cpp_file(path: &str, style: utils::Style, max_width: usize, write_arg: bool, text: String) {
    let contents = if !text.is_empty() {
        text
    } else {
        std::fs::read_to_string(path).unwrap_or_default()
    };
    if contents.is_empty() {
        println!("'{}' not found.", path);
        return;
    }
    let ast = cpp_format::parse_existing_cpp_file(&contents);
    let result = cpp_ast::traverse_cpp_ast_with_width(&ast, &contents, style, max_width);
    if write_arg { utils::write_results(path, &result); }
    else { utils::print_results(&result); }
}

pub fn format_txt_file(path: &str, opts: options::TxtOpts, opt_titles: &[String], write_arg: bool, text: String) {
    let file_contents = if !text.is_empty() {
        text
    } else {
        fs::read_to_string(path).unwrap_or_default()
    };
    if file_contents.is_empty() {
        println!("'{}' not found.", path);
        return;
    }
    let (cols, spacing) = (opts.columns, opts.spacing);
    let paragraphs = group::group_paragraphs(&file_contents, opt_titles);
    let mut result = Vec::<String>::new();
    for paragraph in paragraphs {
        let temp_para = txt_format::format_paragraph(paragraph, opts);
        result.push(temp_para);
    }
    let mut sep = "\n".to_string();
    for _ in 0..opts.spacing {
        sep += "\n";
    }
    let paragraphs = result.join(sep.as_str());
    if write_arg { utils::write_results(path, &paragraphs); }
    else { utils::print_results(&paragraphs); }
}
