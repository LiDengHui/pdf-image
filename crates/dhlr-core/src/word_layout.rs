use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use roxmltree::{Document, Node};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::md2pdf::Md2PdfPageSize;
use crate::{AppError, Result};

pub(crate) const PAGE_BREAK_MARKER: &str = "__DHLR_WORD_PAGE_BREAK__";
const SECTION_MARKER_PREFIX: &str = "__DHLR_WORD_SECTION_BREAK_";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CssToken {
    Text(String),
    Page,
    Pages,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WordMarginBoxes {
    pub top_left: Vec<CssToken>,
    pub top_center: Vec<CssToken>,
    pub top_right: Vec<CssToken>,
    pub bottom_left: Vec<CssToken>,
    pub bottom_center: Vec<CssToken>,
    pub bottom_right: Vec<CssToken>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WordSectionLayout {
    pub width_twips: Option<u32>,
    pub height_twips: Option<u32>,
    pub landscape: bool,
    pub page_number_format: Option<String>,
    pub header: WordMarginBoxes,
    pub footer: WordMarginBoxes,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WordLayout {
    pub sections: Vec<WordSectionLayout>,
}

#[derive(Debug, Clone, Default)]
struct RawSection {
    width_twips: Option<u32>,
    height_twips: Option<u32>,
    orient_landscape: Option<bool>,
    page_number_format: Option<String>,
    header_id: Option<String>,
    footer_id: Option<String>,
}

#[derive(Debug, Clone)]
enum RawToken {
    Css(CssToken),
    Tab,
}

#[derive(Debug, Default)]
struct FieldState {
    instr: String,
    collecting: bool,
    skip_result: bool,
}

pub(crate) fn analyze_docx(path: &Path) -> Option<WordLayout> {
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let doc_bytes = read_entry(&mut archive, "word/document.xml")?;
    let doc_xml = String::from_utf8(doc_bytes).ok()?;
    let relations = read_entry(&mut archive, "word/_rels/document.xml.rels")
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|xml| parse_relationships(&xml))
        .unwrap_or_default();

    let document = Document::parse(&doc_xml).ok()?;
    let body = document
        .root_element()
        .children()
        .find(|node| node.is_element() && local_name(*node) == "body")?;

    let mut raw_sections = Vec::new();
    for child in body.children().filter(Node::is_element) {
        match local_name(child) {
            "p" => {
                if let Some(sect_pr) = paragraph_sect_pr(child) {
                    raw_sections.push(parse_raw_section(sect_pr));
                }
            }
            "sectPr" => raw_sections.push(parse_raw_section(child)),
            _ => {}
        }
    }
    if raw_sections.is_empty() {
        raw_sections.push(RawSection::default());
    }

    let mut inherited_header: Option<String> = None;
    let mut inherited_footer: Option<String> = None;
    let mut inherited_size: Option<(Option<u32>, Option<u32>, bool)> = None;
    let mut part_cache: HashMap<String, WordMarginBoxes> = HashMap::new();
    let mut sections = Vec::with_capacity(raw_sections.len());

    for raw in raw_sections {
        if let Some(id) = raw.header_id.as_deref()
            && let Some(part) = relations.get(id)
        {
            inherited_header = Some(part.clone());
        }
        if let Some(id) = raw.footer_id.as_deref()
            && let Some(part) = relations.get(id)
        {
            inherited_footer = Some(part.clone());
        }
        let header = inherited_header
            .as_deref()
            .map(|part| load_margin_part(&mut archive, part, true, &mut part_cache))
            .unwrap_or_default();
        let footer = inherited_footer
            .as_deref()
            .map(|part| load_margin_part(&mut archive, part, false, &mut part_cache))
            .unwrap_or_default();

        let size = match (raw.width_twips, raw.height_twips) {
            (Some(width), Some(height)) if width > 0 && height > 0 => {
                let size = normalize_page_size(&raw);
                inherited_size = Some(size);
                size
            }
            _ => inherited_size.unwrap_or_else(|| normalize_page_size(&raw)),
        };
        let (width_twips, height_twips, landscape) = size;
        sections.push(WordSectionLayout {
            width_twips,
            height_twips,
            landscape,
            page_number_format: raw.page_number_format,
            header,
            footer,
        });
    }

    Some(WordLayout { sections })
}

fn read_entry(archive: &mut ZipArchive<File>, name: &str) -> Option<Vec<u8>> {
    let mut entry = archive.by_name(name).ok()?;
    let mut buffer = Vec::new();
    entry.read_to_end(&mut buffer).ok()?;
    Some(buffer)
}

fn load_margin_part(
    archive: &mut ZipArchive<File>,
    part: &str,
    is_header: bool,
    cache: &mut HashMap<String, WordMarginBoxes>,
) -> WordMarginBoxes {
    let cache_key = format!("{is_header}:{part}");
    if let Some(boxes) = cache.get(&cache_key) {
        return boxes.clone();
    }
    let boxes = read_entry(archive, part)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|xml| parse_margin_part(&xml, is_header))
        .unwrap_or_default();
    cache.insert(cache_key, boxes.clone());
    boxes
}

fn local_name<'a>(node: Node<'a, 'a>) -> &'a str {
    node.tag_name().name()
}

fn attr_value(node: Node<'_, '_>, name: &str) -> Option<String> {
    node.attributes()
        .find(|attribute| attribute.name() == name)
        .map(|attribute| attribute.value().to_string())
}

fn attr_u32(node: Node<'_, '_>, name: &str) -> Option<u32> {
    attr_value(node, name)?.trim().parse::<u32>().ok()
}

fn paragraph_sect_pr<'a, 'input>(paragraph: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
    let p_pr = paragraph
        .children()
        .find(|child| child.is_element() && local_name(*child) == "pPr")?;
    p_pr.children()
        .find(|child| child.is_element() && local_name(*child) == "sectPr")
}

fn parse_raw_section(sect_pr: Node<'_, '_>) -> RawSection {
    let mut raw = RawSection::default();
    for child in sect_pr.children().filter(Node::is_element) {
        match local_name(child) {
            "pgSz" => {
                raw.width_twips = attr_u32(child, "w");
                raw.height_twips = attr_u32(child, "h");
                raw.orient_landscape = attr_value(child, "orient").map(|value| {
                    if value.eq_ignore_ascii_case("landscape") {
                        true
                    } else {
                        false
                    }
                });
            }
            "pgNumType" => {
                raw.page_number_format = attr_value(child, "fmt").and_then(counter_style);
            }
            "headerReference" => {
                if reference_kind(child) == "default" {
                    raw.header_id = attr_value(child, "id");
                }
            }
            "footerReference" => {
                if reference_kind(child) == "default" {
                    raw.footer_id = attr_value(child, "id");
                }
            }
            _ => {}
        }
    }
    raw
}

fn reference_kind(node: Node<'_, '_>) -> String {
    attr_value(node, "type")
        .unwrap_or_else(|| "default".to_string())
        .to_ascii_lowercase()
}

fn normalize_page_size(raw: &RawSection) -> (Option<u32>, Option<u32>, bool) {
    match (raw.width_twips, raw.height_twips) {
        (Some(width), Some(height)) if width > 0 && height > 0 => {
            let landscape = raw
                .orient_landscape
                .unwrap_or(width > height);
            if landscape {
                (Some(width.max(height)), Some(width.min(height)), true)
            } else {
                (Some(width.min(height)), Some(width.max(height)), false)
            }
        }
        _ => (
            raw.width_twips,
            raw.height_twips,
            raw.orient_landscape.unwrap_or(false),
        ),
    }
}

fn counter_style(value: String) -> Option<String> {
    let style = match value.as_str() {
        "upperRoman" => "upper-roman",
        "lowerRoman" => "lower-roman",
        "upperLetter" => "upper-alpha",
        "lowerLetter" => "lower-alpha",
        "decimal" | "decimalZero" | "decimalHalfWidth" => return None,
        "chineseCounting" | "chineseCountingThousand" => "cjk-decimal",
        _ => return None,
    };
    Some(style.to_string())
}

fn parse_relationships(xml: &str) -> HashMap<String, String> {
    let Ok(document) = Document::parse(xml) else {
        return HashMap::new();
    };
    let mut relations = HashMap::new();
    for node in document.descendants().filter(|node| node.is_element()) {
        if local_name(node) != "Relationship" {
            continue;
        }
        let Some(id) = attr_value(node, "Id").or_else(|| attr_value(node, "id")) else {
            continue;
        };
        let Some(target) = attr_value(node, "Target").or_else(|| attr_value(node, "target")) else {
            continue;
        };
        relations.insert(id, resolve_part_path("word", &target));
    }
    relations
}

fn resolve_part_path(base: &str, target: &str) -> String {
    let raw = if let Some(stripped) = target.strip_prefix('/') {
        stripped.to_string()
    } else {
        format!("{base}/{target}")
    };
    let mut parts = Vec::new();
    for segment in raw.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn parse_margin_part(xml: &str, is_header: bool) -> Option<WordMarginBoxes> {
    let document = Document::parse(xml).ok()?;
    let mut boxes = WordMarginBoxes::default();
    for node in document
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "p")
    {
        collect_paragraph(node, is_header, &mut boxes);
    }
    Some(boxes)
}

fn collect_paragraph(paragraph: Node<'_, '_>, is_header: bool, boxes: &mut WordMarginBoxes) {
    let mut tokens = Vec::new();
    let mut fields: Vec<FieldState> = Vec::new();
    collect_tokens(paragraph, &mut tokens, &mut fields);

    let alignment = paragraph
        .children()
        .find(|node| node.is_element() && local_name(*node) == "pPr")
        .and_then(|p_pr| {
            p_pr.children()
                .find(|node| node.is_element() && local_name(*node) == "jc")
        })
        .and_then(|jc| attr_value(jc, "val"))
        .unwrap_or_default()
        .to_ascii_lowercase();

    let mut segments: Vec<Vec<CssToken>> = vec![Vec::new()];
    for token in tokens {
        match token {
            RawToken::Tab => segments.push(Vec::new()),
            RawToken::Css(token) => {
                if let Some(segment) = segments.last_mut() {
                    segment.push(token);
                }
            }
        }
    }
    segments.retain(|segment| !segment.is_empty());
    if segments.is_empty() {
        return;
    }

    if segments.len() == 1 {
        let position = match alignment.as_str() {
            "center" => Position::Center,
            "right" | "end" => Position::Right,
            _ => Position::Left,
        };
        append_box(boxes, is_header, position, &segments[0]);
        return;
    }

    append_box(boxes, is_header, Position::Left, &segments[0]);
    if segments.len() == 2 {
        append_box(boxes, is_header, Position::Right, &segments[1]);
        return;
    }
    let mut center = Vec::new();
    for (index, segment) in segments.iter().enumerate().skip(1).take(segments.len() - 2) {
        if index > 1 {
            center.push(CssToken::Text(" ".to_string()));
        }
        center.extend(segment.iter().cloned());
    }
    append_box(boxes, is_header, Position::Center, &center);
    append_box(
        boxes,
        is_header,
        Position::Right,
        &segments[segments.len() - 1],
    );
}

#[derive(Clone, Copy)]
enum Position {
    Left,
    Center,
    Right,
}

fn append_box(boxes: &mut WordMarginBoxes, header: bool, position: Position, tokens: &[CssToken]) {
    if tokens.is_empty() {
        return;
    }
    let target = match (header, position) {
        (true, Position::Left) => &mut boxes.top_left,
        (true, Position::Center) => &mut boxes.top_center,
        (true, Position::Right) => &mut boxes.top_right,
        (false, Position::Left) => &mut boxes.bottom_left,
        (false, Position::Center) => &mut boxes.bottom_center,
        (false, Position::Right) => &mut boxes.bottom_right,
    };
    if !target.is_empty() {
        target.push(CssToken::Text("  ".to_string()));
    }
    target.extend(tokens.iter().cloned());
}

fn collect_tokens(
    node: Node<'_, '_>,
    tokens: &mut Vec<RawToken>,
    fields: &mut Vec<FieldState>,
) {
    for child in node.children().filter(Node::is_element) {
        match local_name(child) {
            "t" => {
                if !fields.iter().any(|field| field.skip_result)
                    && let Some(text) = child.text()
                    && !text.is_empty()
                {
                    tokens.push(RawToken::Css(CssToken::Text(text.to_string())));
                }
            }
            "tab" => tokens.push(RawToken::Tab),
            "br" => tokens.push(RawToken::Css(CssToken::Text(" ".to_string()))),
            "fldSimple" => {
                let instruction = attr_value(child, "instr").unwrap_or_default();
                if let Some(token) = field_token(&instruction) {
                    tokens.push(RawToken::Css(token));
                } else {
                    collect_tokens(child, tokens, fields);
                }
            }
            "fldChar" => {
                let kind = attr_value(child, "fldCharType").unwrap_or_default();
                match kind.as_str() {
                    "begin" => fields.push(FieldState {
                        collecting: true,
                        ..FieldState::default()
                    }),
                    "separate" => {
                        if let Some(field) = fields.last_mut() {
                            field.collecting = false;
                            if let Some(token) = field_token(&field.instr) {
                                field.skip_result = true;
                                tokens.push(RawToken::Css(token));
                            }
                        }
                    }
                    "end" => {
                        if let Some(field) = fields.pop()
                            && field.collecting
                            && let Some(token) = field_token(&field.instr)
                        {
                            tokens.push(RawToken::Css(token));
                        }
                    }
                    _ => {}
                }
            }
            "instrText" => {
                if let Some(field) = fields.last_mut()
                    && field.collecting
                    && let Some(text) = child.text()
                {
                    field.instr.push_str(text);
                }
            }
            "p" => {}
            _ => collect_tokens(child, tokens, fields),
        }
    }
}

fn field_token(instruction: &str) -> Option<CssToken> {
    let name = instruction
        .split_whitespace()
        .next()?
        .to_ascii_uppercase();
    match name.as_str() {
        "PAGE" => Some(CssToken::Page),
        "NUMPAGES" => Some(CssToken::Pages),
        _ => None,
    }
}

pub(crate) struct MarkedDocx {
    pub changed: bool,
    pub toc: Option<crate::word_toc::WordTocPlan>,
}

pub(crate) fn write_marked_docx(input: &Path, output: &Path) -> Result<MarkedDocx> {
    let file = File::open(input)
        .map_err(|error| AppError::HtmlBuildFailed(format!("{}: {error}", input.display())))?;
    let mut archive = ZipArchive::new(file).map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
    let document_name = "word/document.xml".to_string();
    let document_bytes = read_entry(&mut archive, &document_name)
        .ok_or_else(|| AppError::HtmlBuildFailed("docx is missing word/document.xml".to_string()))?;
    let document_xml = String::from_utf8(document_bytes)
        .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
    let styles_xml = read_entry(&mut archive, "word/styles.xml")
        .and_then(|bytes| String::from_utf8(bytes).ok());
    let (section_marked_xml, _) = inject_markers(&document_xml);
    let (marked_xml, toc) =
        crate::word_toc::mark_document_xml(&section_marked_xml, styles_xml.as_deref());
    if marked_xml == document_xml {
        return Ok(MarkedDocx { changed: false, toc });
    }

    let output_file = File::create(output)
        .map_err(|error| AppError::HtmlBuildFailed(format!("{}: {error}", output.display())))?;
    let mut writer = ZipWriter::new(output_file);
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
        let name = entry.name().to_string();
        let options = SimpleFileOptions::default().compression_method(entry.compression());
        if entry.is_dir() {
            writer
                .add_directory(name, options)
                .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
        } else if name == document_name {
            writer
                .start_file(name, options)
                .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
            writer
                .write_all(marked_xml.as_bytes())
                .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
        } else {
            writer
                .start_file(name, options)
                .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
            std::io::copy(&mut entry, &mut writer)
                .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
        }
    }
    writer
        .finish()
        .map_err(|error| AppError::HtmlBuildFailed(error.to_string()))?;
    Ok(MarkedDocx { changed: true, toc })
}

pub(crate) fn inject_markers(xml: &str) -> (String, usize) {
    let mut output = String::with_capacity(xml.len() + 256);
    let mut stack: Vec<String> = Vec::new();
    let mut top_p_depth: Option<usize> = None;
    let mut top_p_has_sect = false;
    let mut top_p_page_break_before = false;
    let mut section_markers = 0usize;
    let mut index = 0usize;

    while index < xml.len() {
        let remaining = &xml[index..];
        if !remaining.starts_with('<') {
            let next = remaining.find('<').map(|offset| index + offset).unwrap_or(xml.len());
            output.push_str(&xml[index..next]);
            index = next;
            continue;
        }
        if remaining.starts_with("<!--") {
            let end = xml[index + 4..]
                .find("-->")
                .map(|offset| index + 4 + offset + 3)
                .unwrap_or(xml.len());
            output.push_str(&xml[index..end]);
            index = end;
            continue;
        }
        if remaining.starts_with("<![CDATA[") {
            let end = xml[index + 9..]
                .find("]]>")
                .map(|offset| index + 9 + offset + 3)
                .unwrap_or(xml.len());
            output.push_str(&xml[index..end]);
            index = end;
            continue;
        }
        if remaining.starts_with("<?") {
            let end = xml[index + 2..]
                .find("?>")
                .map(|offset| index + 2 + offset + 2)
                .unwrap_or(xml.len());
            output.push_str(&xml[index..end]);
            index = end;
            continue;
        }
        let Some(tag_end) = find_tag_end(xml, index) else {
            output.push_str(remaining);
            break;
        };
        let raw = &xml[index..=tag_end];
        if remaining.starts_with("</") {
            let name = tag_name(&xml[index + 2..tag_end]);
            let closing_top_p = top_p_depth.is_some()
                && name == "w:p"
                && stack.len() == top_p_depth.unwrap_or(0) + 1
                && stack.last().map(String::as_str) == Some("w:p");
            let closing_p_pr = top_p_depth.is_some()
                && name == "w:pPr"
                && stack.len() == top_p_depth.unwrap_or(0) + 2
                && stack.last().map(String::as_str) == Some("w:pPr");
            output.push_str(raw);
            if closing_p_pr && top_p_page_break_before {
                top_p_page_break_before = false;
                output.push_str(&format!("<w:r><w:t>{PAGE_BREAK_MARKER}</w:t></w:r>"));
            }
            if closing_top_p {
                if top_p_has_sect {
                    output.push_str(&format!(
                        "<w:p><w:r><w:t>{SECTION_MARKER_PREFIX}{section_markers}__</w:t></w:r></w:p>"
                    ));
                    section_markers += 1;
                }
                top_p_depth = None;
                top_p_has_sect = false;
                top_p_page_break_before = false;
            }
            if stack.last().map(String::as_str) == Some(name) {
                stack.pop();
            }
            index = tag_end + 1;
            continue;
        }

        let inner = &raw[1..raw.len() - 1];
        let name = tag_name(inner);
        let self_closing = inner.trim_end().ends_with('/');

        if name == "w:p" && stack.last().map(String::as_str) == Some("w:body") {
            top_p_depth = Some(stack.len());
            top_p_has_sect = false;
            top_p_page_break_before = false;
        }
        if top_p_depth.is_some()
            && name == "w:sectPr"
            && stack.len() == top_p_depth.unwrap_or(0) + 2
            && stack.last().map(String::as_str) == Some("w:pPr")
        {
            top_p_has_sect = true;
        }
        if top_p_depth.is_some()
            && name == "w:pageBreakBefore"
            && stack.len() == top_p_depth.unwrap_or(0) + 2
            && stack.last().map(String::as_str) == Some("w:pPr")
        {
            let value = raw_tag_attr(inner, "val").unwrap_or_default();
            if !matches!(value.to_ascii_lowercase().as_str(), "0" | "false" | "off") {
                top_p_page_break_before = true;
            }
        }

        let mut emitted_marker = false;
        if name == "w:br"
            && let Some(kind) = raw_tag_attr(inner, "type")
            && kind.eq_ignore_ascii_case("page")
        {
            if stack.last().map(String::as_str) == Some("w:r") {
                output.push_str(&format!("<w:t>{PAGE_BREAK_MARKER}</w:t>"));
            } else {
                output.push_str(&format!("<w:r><w:t>{PAGE_BREAK_MARKER}</w:t></w:r>"));
            }
            emitted_marker = true;
        }
        if !emitted_marker {
            output.push_str(raw);
        }
        if !self_closing {
            stack.push(name.to_string());
        }
        index = tag_end + 1;
    }

    (output, section_markers)
}

fn find_tag_end(xml: &str, start: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut index = start + 1;
    let mut quote: Option<u8> = None;
    while index < bytes.len() {
        let byte = bytes[index];
        match quote {
            Some(active) if byte == active => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return Some(index),
            None => {}
        }
        index += 1;
    }
    None
}

fn tag_name(inner: &str) -> &str {
    inner
        .trim_start()
        .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or("")
}

fn raw_tag_attr(inner: &str, local: &str) -> Option<String> {
    let bytes = inner.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] == b'/' {
            break;
        }
        let name_start = index;
        while index < bytes.len()
            && !bytes[index].is_ascii_whitespace()
            && bytes[index] != b'='
            && bytes[index] != b'/'
        {
            index += 1;
        }
        let name = &inner[name_start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let value_start;
        let value_end;
        if index < bytes.len() && (bytes[index] == b'"' || bytes[index] == b'\'') {
            let quote = bytes[index];
            index += 1;
            value_start = index;
            while index < bytes.len() && bytes[index] != quote {
                index += 1;
            }
            value_end = index;
            if index < bytes.len() {
                index += 1;
            }
        } else {
            value_start = index;
            while index < bytes.len() && !bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            value_end = index;
        }
        if name == local || name.ends_with(&format!(":{local}")) {
            return Some(inner[value_start..value_end].to_string());
        }
    }
    None
}

pub(crate) fn split_sections(html: &str, section_count: usize) -> Option<Vec<String>> {
    if section_count <= 1 {
        return Some(vec![html.to_string()]);
    }
    let mut chunks = Vec::with_capacity(section_count);
    let mut rest = html;
    for index in 0..section_count - 1 {
        let marker = format!("{SECTION_MARKER_PREFIX}{index}__");
        let marker_position = rest.find(&marker)?;
        let before = &rest[..marker_position];
        let paragraph_start = before.rfind("<p")?;
        let open_end = before[paragraph_start..].find('>')? + paragraph_start;
        if !rest[open_end + 1..marker_position].trim().is_empty() {
            return None;
        }
        let after_marker = &rest[marker_position + marker.len()..];
        let close_position = after_marker.find("</p>")?;
        if !after_marker[..close_position].trim().is_empty() {
            return None;
        }
        chunks.push(rest[..paragraph_start].to_string());
        rest = &after_marker[close_position + 4..];
        rest = rest.strip_prefix('\n').unwrap_or(rest);
    }
    chunks.push(rest.to_string());
    Some(chunks)
}

pub(crate) fn replace_page_breaks(html: &str) -> String {
    let marker = PAGE_BREAK_MARKER;
    html.replace(
        &format!("<p>{marker}</p>"),
        "<div class=\"dhlr-word-page-break\"></div>",
    )
    .replace(
        marker,
        "<span class=\"dhlr-word-page-break\"></span>",
    )
}

pub(crate) fn wrap_sections(chunks: &[String]) -> String {
    let mut html = String::new();
    for (index, chunk) in chunks.iter().enumerate() {
        html.push_str(&format!(
            "<section class=\"dhlr-word-section dhlr-word-section-{index}\">\n{}\n</section>\n",
            replace_page_breaks(chunk)
        ));
    }
    html
}

pub(crate) fn cleanup_markers(html: &str) -> String {
    let replaced = replace_page_breaks(html);
    let mut output = String::with_capacity(replaced.len());
    let mut rest = replaced.as_str();
    const START: &str = "__DHLR_WORD_SECTION_BREAK_";
    while let Some(position) = rest.find(START) {
        output.push_str(&rest[..position]);
        let marker = &rest[position..];
        let Some(end_offset) = marker[START.len()..].find("__") else {
            rest = marker;
            break;
        };
        rest = &marker[START.len() + end_offset + 2..];
    }
    output.push_str(rest);
    output
}

pub(crate) fn build_word_extra_css(
    layout: &WordLayout,
    page_size: Md2PdfPageSize,
    margin_mm: f32,
) -> String {
    let fallback = match page_size {
        Md2PdfPageSize::A4 => "A4",
        Md2PdfPageSize::Letter => "letter",
    };
    let mut css = String::new();
    css.push_str(".dhlr-word-section + .dhlr-word-section { break-before: page; }\n");
    css.push_str(".dhlr-word-page-break { display: block; break-after: page; page-break-after: always; height: 0; margin: 0; padding: 0; }\n");
    for (index, section) in layout.sections.iter().enumerate() {
        let page_name = format!("dhlr-word-{index}");
        let size = match (section.width_twips, section.height_twips) {
            (Some(width), Some(height)) if width > 0 && height > 0 => {
                let (width, height) = if section.landscape {
                    (width.max(height), width.min(height))
                } else {
                    (width.min(height), width.max(height))
                };
                format!("{:.2}pt {:.2}pt", width as f64 / 20.0, height as f64 / 20.0)
            }
            _ => fallback.to_string(),
        };
        css.push_str(&format!("@page {page_name} {{\n  size: {size};\n  margin: {margin_mm}mm;\n"));
        push_margin_box(&mut css, "top-left", &section.header.top_left, section.page_number_format.as_deref());
        push_margin_box(&mut css, "top-center", &section.header.top_center, section.page_number_format.as_deref());
        push_margin_box(&mut css, "top-right", &section.header.top_right, section.page_number_format.as_deref());
        push_margin_box(&mut css, "bottom-left", &section.footer.bottom_left, section.page_number_format.as_deref());
        push_margin_box(&mut css, "bottom-center", &section.footer.bottom_center, section.page_number_format.as_deref());
        push_margin_box(&mut css, "bottom-right", &section.footer.bottom_right, section.page_number_format.as_deref());
        css.push_str("}\n");
        css.push_str(&format!(
            ".dhlr-word-section-{index} {{ page: {page_name}; }}\n"
        ));
    }
    css
}

fn push_margin_box(
    css: &mut String,
    name: &str,
    tokens: &[CssToken],
    page_number_format: Option<&str>,
) {
    let Some(content) = css_content(tokens, page_number_format) else {
        return;
    };
    css.push_str(&format!(
        "  @{name} {{ content: {content}; font-size: 9pt; }}\n"
    ));
}

fn css_content(tokens: &[CssToken], page_number_format: Option<&str>) -> Option<String> {
    let mut parts = Vec::new();
    for token in tokens {
        match token {
            CssToken::Text(text) => {
                let escaped = escape_css_string(text);
                if !escaped.is_empty() {
                    parts.push(format!("\"{escaped}\""));
                }
            }
            CssToken::Page => parts.push(match page_number_format {
                Some(format) => format!("counter(page, {format})"),
                None => "counter(page)".to_string(),
            }),
            CssToken::Pages => parts.push(match page_number_format {
                Some(format) => format!("counter(pages, {format})"),
                None => "counter(pages)".to_string(),
            }),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn escape_css_string(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' | '\r' => escaped.push_str("\\A "),
            '\t' => escaped.push(' '),
            other if other.is_control() => escaped.push(' '),
            other => escaped.push(other),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCUMENT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<w:body>
<w:p><w:r><w:t>Portrait first</w:t></w:r></w:p>
<w:p><w:pPr><w:sectPr><w:headerReference w:type="default" r:id="rId3"/><w:footerReference w:type="default" r:id="rId2"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:pPr></w:p>
<w:p><w:r><w:t>Landscape</w:t><w:br w:type="page"/><w:t>after break</w:t></w:r></w:p>
<w:p><w:pPr><w:sectPr><w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/></w:sectPr></w:pPr></w:p>
<w:p><w:r><w:t>Portrait last</w:t></w:r></w:p>
<w:sectPr><w:footerReference w:type="default" r:id="rId2"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>
</w:body>
</w:document>"#;

    const FOOTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:ftr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">第 </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t xml:space="preserve"> 页</w:t></w:r></w:p>
</w:ftr>"#;

    const HEADER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:hdr xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>Header Title</w:t></w:r></w:p>
</w:hdr>"#;

const DOCUMENT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/>
<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/>
</Relationships>"#;

    fn write_fixture(path: &Path) {
        let file = File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        writer.start_file("word/document.xml", options).unwrap();
        writer.write_all(DOCUMENT_XML.as_bytes()).unwrap();
        writer
            .start_file("word/_rels/document.xml.rels", options)
            .unwrap();
        writer.write_all(DOCUMENT_RELS.as_bytes()).unwrap();
        writer.start_file("word/footer1.xml", options).unwrap();
        writer.write_all(FOOTER_XML.as_bytes()).unwrap();
        writer.start_file("word/header1.xml", options).unwrap();
        writer.write_all(HEADER_XML.as_bytes()).unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn analyzes_mixed_orientation_sections_and_footer_fields() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mixed.docx");
        write_fixture(&path);

        let layout = analyze_docx(&path).unwrap();
        assert_eq!(layout.sections.len(), 3);
        assert!(!layout.sections[0].landscape);
        assert_eq!(layout.sections[0].width_twips, Some(11906));
        assert_eq!(layout.sections[0].height_twips, Some(16838));
        assert!(layout.sections[1].landscape);
        assert_eq!(layout.sections[1].width_twips, Some(16838));
        assert_eq!(layout.sections[1].height_twips, Some(11906));
        assert!(!layout.sections[2].landscape);
        for section in &layout.sections {
            assert_eq!(
                section.footer.bottom_center,
                vec![
                    CssToken::Text("第 ".to_string()),
                    CssToken::Page,
                    CssToken::Text(" 页".to_string())
                ]
            );
            assert_eq!(
                section.header.top_right,
                vec![CssToken::Text("Header Title".to_string())]
            );
            assert!(section.header.top_center.is_empty());
        }
    }

    #[test]
    fn builds_named_pages_and_page_number_footer_css() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("mixed.docx");
        write_fixture(&path);
        let layout = analyze_docx(&path).unwrap();

        let css = build_word_extra_css(&layout, Md2PdfPageSize::A4, 18.0);

        assert!(css.contains("@page dhlr-word-0 {\n  size: 595.30pt 841.90pt;"));
        assert!(css.contains("@page dhlr-word-1 {\n  size: 841.90pt 595.30pt;"));
        assert!(css.contains("@page dhlr-word-2 {\n  size: 595.30pt 841.90pt;"));
        assert!(css.contains("@bottom-center { content: \"第 \" counter(page) \" 页\";"));
        assert!(css.contains("@top-right { content: \"Header Title\";"));
        assert!(css.contains(".dhlr-word-section-1 { page: dhlr-word-1; }"));
        assert!(css.contains(".dhlr-word-section + .dhlr-word-section { break-before: page; }"));
    }

    #[test]
    fn injects_section_and_page_break_markers() {
        let (marked, sections) = inject_markers(DOCUMENT_XML);

        assert_eq!(sections, 2);
        assert!(marked.contains("__DHLR_WORD_SECTION_BREAK_0__"));
        assert!(marked.contains("__DHLR_WORD_SECTION_BREAK_1__"));
        assert!(marked.contains(PAGE_BREAK_MARKER));
        assert!(!marked.contains("w:br w:type=\"page\""));
    }

    #[test]
    fn splits_html_at_section_markers_and_replaces_page_breaks() {
        let html = "<p>one</p>\n<p>__DHLR_WORD_SECTION_BREAK_0__</p>\n<p>two __DHLR_WORD_PAGE_BREAK__ three</p>\n<p>__DHLR_WORD_SECTION_BREAK_1__</p>\n<p>four</p>";
        let chunks = split_sections(html, 3).unwrap();

        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0], "<p>one</p>\n");
        assert_eq!(chunks[1], "<p>two __DHLR_WORD_PAGE_BREAK__ three</p>\n");
        assert_eq!(chunks[2], "<p>four</p>");

        let wrapped = wrap_sections(&chunks);
        assert!(wrapped.contains("class=\"dhlr-word-section dhlr-word-section-1\""));
        assert!(wrapped.contains("<span class=\"dhlr-word-page-break\"></span>"));
        assert!(!wrapped.contains(PAGE_BREAK_MARKER));
    }

    #[test]
    fn writes_marked_docx_preserving_other_parts() {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("mixed.docx");
        write_fixture(&input);
        let output = temp.path().join("marked.docx");

        let marked = write_marked_docx(&input, &output).unwrap();
        assert!(marked.changed);
        let mut archive = ZipArchive::new(File::open(&output).unwrap()).unwrap();
        let document = String::from_utf8(read_entry(&mut archive, "word/document.xml").unwrap()).unwrap();
        assert!(document.contains("__DHLR_WORD_SECTION_BREAK_0__"));
        assert!(read_entry(&mut archive, "word/footer1.xml").is_some());
    }
}
