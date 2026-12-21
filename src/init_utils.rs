use tree_sitter::Node;

use crate::{spacing_utils, wrap_utils};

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

pub(crate) fn declarator_is_array_or_pointer_or_fn(node: Node) -> bool {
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

pub(crate) fn extract_type_info_from_decl_or_literal<'a>(node: Node<'a>, src: &'a str) -> (bool, Option<&'a str>) {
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

pub fn should_split_struct_initializer_fields<'a>(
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
                    "subscript_designator" | "subscript_range_designator" => has_subscript_designator = true,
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
                            let (outer_splits, _) = should_split_struct_initializer_fields(outer_list, src);
                            if outer_splits {
                                return (true, t_name);
                            }
                        }
                    }
                    (false, None)
                }
                "initializer_list" => {
                    let (outer_splits, _) = should_split_struct_initializer_fields(gp, src);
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
                    "subscript_designator" | "subscript_range_designator" => return (false, None),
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
            let (outer_splits, outer_type) = should_split_struct_initializer_fields(outer_list, src);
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
            let (outer_splits, outer_type) = should_split_struct_initializer_fields(parent, src);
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

pub fn has_embedded_preproc_directive(raw: &str) -> bool {
    if !raw.contains('#') || !raw.contains('\n') {
        return false;
    }
    raw.lines().any(|l| l.trim_start().starts_with('#'))
}

pub fn find_matching_brace_and_semi(
    src: &str,
    open_brace_byte: usize,
    limit_byte: usize,
) -> Option<(usize, usize)> {
    let bytes = src.as_bytes();
    let limit = limit_byte.min(bytes.len());
    if open_brace_byte >= limit || bytes[open_brace_byte] != b'{' {
        return None;
    }
    let mut depth = 0usize;
    let mut i = open_brace_byte;
    while i < limit {
        let b = bytes[i];
        if b == b'/' && i + 1 < limit {
            if bytes[i + 1] == b'/' {
                i += 2;
                while i < limit && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < limit {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        if b == b'R' && i + 1 < limit && bytes[i + 1] == b'"' {
            let prev_is_ident = i > 0 && {
                let p = bytes[i - 1];
                (p.is_ascii_alphanumeric() || p == b'_') && !matches!(p, b'L' | b'u' | b'U')
            };
            if !prev_is_ident {
                let delim_start = i + 2;
                let mut d_end = delim_start;
                while d_end < limit
                    && d_end - delim_start <= 16
                    && !matches!(bytes[d_end], b'(' | b')' | b'\\' | b' ' | b'\t' | b'\n' | b'\r')
                {
                    d_end += 1;
                }
                if d_end < limit && bytes[d_end] == b'(' {
                    let delim = &bytes[delim_start..d_end];
                    let mut k = d_end + 1;
                    let mut closed = false;
                    while k + delim.len() < limit {
                        if bytes[k] == b')'
                            && &bytes[k + 1..k + 1 + delim.len()] == delim
                            && bytes.get(k + 1 + delim.len()) == Some(&b'"')
                        {
                            i = k + 2 + delim.len();
                            closed = true;
                            break;
                        }
                        k += 1;
                    }
                    if closed {
                        continue;
                    }
                }
            }
        }
        if b == b'"' {
            i += 1;
            while i < limit {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b'\'' {
            let is_digit_sep = i > 0 && bytes[i - 1].is_ascii_alphanumeric() && {
                let mut p = i - 1;
                while p > 0 && (bytes[p - 1].is_ascii_alphanumeric() || bytes[p - 1] == b'_') {
                    p -= 1;
                }
                let prefix = &bytes[p..i];
                !matches!(prefix, b"L" | b"u" | b"U" | b"u8")
            };
            if !is_digit_sep {
                i += 1;
                while i < limit {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'\'' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                let close_b = i;
                let mut j = i + 1;
                while j < limit {
                    if bytes[j].is_ascii_whitespace() {
                        j += 1;
                        continue;
                    }
                    if bytes[j] == b'/' && j + 1 < limit && bytes[j + 1] == b'/' {
                        j += 2;
                        while j < limit && bytes[j] != b'\n' {
                            j += 1;
                        }
                        continue;
                    }
                    if bytes[j] == b'/' && j + 1 < limit && bytes[j + 1] == b'*' {
                        j += 2;
                        while j + 1 < limit {
                            if bytes[j] == b'*' && bytes[j + 1] == b'/' {
                                j += 2;
                                break;
                            }
                            j += 1;
                        }
                        continue;
                    }
                    break;
                }
                if j < limit && bytes[j] == b';' {
                    return Some((close_b, j));
                }
                return None;
            }
        }
        i += 1;
    }
    None
}

fn has_code_after_open_brace_on_line(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'/' {
                return false;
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
        return true;
    }
    false
}

fn update_preproc_init_brace_stack(s: &str, stack: &mut Vec<bool>) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() {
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
        if b == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b'\'' {
            let is_digit_sep = i > 0 && bytes[i - 1].is_ascii_alphanumeric();
            if !is_digit_sep {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == b'\'' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        if b == b'{' {
            let is_block = !has_code_after_open_brace_on_line(&s[i + 1..]);
            stack.push(is_block);
        } else if b == b'}' {
            stack.pop();
        }
        i += 1;
    }
}

pub fn format_preproc_initializer_list(raw: &str) -> String {
    format_preproc_initializer_list_mode(raw, false)
}

fn push_preproc_init_segment(
    out: &mut Vec<String>,
    indent_tabs: usize,
    seg: &str,
    split_fields: bool,
) {
    let cleaned = spacing_utils::ensure_space_after_char_owned(
        spacing_utils::remove_unnecessary_spaces_owned(seg.to_string()),
        ',',
    );
    let trimmed_clean = cleaned.trim_end();
    if split_fields && indent_tabs >= 1 {
        let (o, c) = count_unquoted_braces(trimmed_clean);
        if o == 0 && c == 0 && trimmed_clean.contains(',') {
            let had_trailing_comma = trimmed_clean.ends_with(',');
            let slices = wrap_utils::split_top_level_args_slices(trimmed_clean);
            if slices.len() >= 2 {
                let indent = "\t".repeat(indent_tabs);
                for (k, item) in slices.iter().enumerate() {
                    let comma = if k + 1 < slices.len() || had_trailing_comma { "," } else { "" };
                    out.push(format!("{}{}{}", indent, item, comma));
                }
                return;
            }
        }
    }
    out.push(format!("{}{}", "\t".repeat(indent_tabs), trimmed_clean));
}

pub fn format_preproc_initializer_list_mode(raw: &str, split_fields: bool) -> String {
    let mut out = Vec::<String>::new();
    let mut brace_stack = Vec::<bool>::new();
    let mut in_block_comment = false;
    let mut in_macro_cont = false;
    let src_lines: Vec<&str> = raw.lines().collect();

    for (idx, &line) in src_lines.iter().enumerate() {
        if in_macro_cont {
            out.push(line.to_string());
            in_macro_cont = line.trim_end().ends_with('\\');
            continue;
        }
        if in_block_comment {
            out.push(line.to_string());
            if line.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('#') {
            out.push(trimmed.to_string());
            in_macro_cont = trimmed.ends_with('\\');
            continue;
        }
        if trimmed.starts_with("/*") && !trimmed.contains("*/") {
            in_block_comment = true;
            out.push(format!("{}{}", "\t".repeat(brace_stack.len()), trimmed));
            continue;
        }
        if idx == 0 && trimmed.starts_with('{') && trimmed.len() > 1 && !trimmed.ends_with('}') {
            out.push("{".to_string());
            brace_stack.push(true);
            let rest = trimmed[1..].trim();
            if !rest.is_empty() {
                push_preproc_init_segment(&mut out, brace_stack.len(), rest, split_fields);
                update_preproc_init_brace_stack(rest, &mut brace_stack);
            }
            continue;
        }
        let cur = trimmed;
        if idx + 1 == src_lines.len() && cur.ends_with('}') && cur.len() > 1 && !cur.starts_with('{') {
            let before = cur[..cur.len() - 1].trim();
            if !before.is_empty() {
                push_preproc_init_segment(&mut out, brace_stack.len(), before, split_fields);
                update_preproc_init_brace_stack(before, &mut brace_stack);
            }
            brace_stack.pop();
            out.push(format!("{}}}", "\t".repeat(brace_stack.len())));
            continue;
        }
        let mut leading_closes = 0usize;
        while leading_closes < cur.len() && cur.as_bytes()[leading_closes] == b'}' {
            brace_stack.pop();
            leading_closes += 1;
        }
        let indent_tabs = brace_stack.len();
        push_preproc_init_segment(&mut out, indent_tabs, cur, split_fields);
        update_preproc_init_brace_stack(&cur[leading_closes..], &mut brace_stack);
    }
    out.join("\n")
}

fn count_unquoted_braces(s: &str) -> (usize, usize) {
    let bytes = s.as_bytes();
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut in_str = false;
    let mut in_chr = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
        } else if in_chr {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'\'' {
                in_chr = false;
            }
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            break;
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i += 2;
            continue;
        } else if b == b'"' {
            in_str = true;
        } else if b == b'\'' {
            in_chr = true;
        } else if b == b'{' {
            opens += 1;
        } else if b == b'}' {
            closes += 1;
        }
        i += 1;
    }
    (opens, closes)
}
