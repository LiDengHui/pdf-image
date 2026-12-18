use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use roxmltree::{Document, Node};

pub(crate) const TOC_MARKER: &str = "__DHLR_WORD_TOC__";
const HEADING_TOKEN_PREFIX: &str = "DHLRANCHOR";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TocHeading {
    pub id: usize,
    pub level: u8,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WordTocPlan {
    pub headings: Vec<TocHeading>,
    pub style_css: String,
    pub toc_title: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct RunProps {
    font_family: Option<String>,
    font_size_pt: Option<f64>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    color: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct ParaProps {
    margin_before_pt: Option<f64>,
    margin_after_pt: Option<f64>,
    indent_left_pt: Option<f64>,
    text_indent_pt: Option<f64>,
    align: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct StyleDef {
    name: String,
    based_on: Option<String>,
    outline_level: Option<u8>,
    run: RunProps,
    para: ParaProps,
}

#[derive(Default)]
struct StyleSheet {
    styles: HashMap<String, StyleDef>,
}

#[derive(Debug, Clone)]
struct TocRegion {
    start: usize,
    end: usize,
    instruction: Option<String>,
    toc_title: Option<String>,
}

struct Edit {
    start: usize,
    end: usize,
    replacement: String,
}

#[derive(Debug, Clone, Default)]
struct FieldScan {
    instruction: String,
    collecting: bool,
    start_child: usize,
}

impl WordTocPlan {
    pub(crate) fn has_entries(&self) -> bool {
        !self.headings.is_empty()
    }

    pub(crate) fn marker_css() -> &'static str {
        ".dhlr-page-anchor { font-size: 0.5pt; color: #fff; line-height: 0; letter-spacing: 0; }\n"
    }

    fn heading_token(id: usize, level: u8) -> String {
        format!("{HEADING_TOKEN_PREFIX}{id:04}L{level}X")
    }

    fn heading_tokens(&self) -> Vec<(usize, String)> {
        self.headings
            .iter()
            .map(|heading| {
                (
                    heading.id,
                    Self::heading_token(heading.id, heading.level),
                )
            })
            .collect()
    }

    fn render_toc_html(&self) -> String {
        let mut html = String::new();
        if let Some(title) = &self.toc_title {
            html.push_str(&format!(
                "<p class=\"dhlr-toc-title\">{}</p>\n",
                escape_html(title)
            ));
        }
        html.push_str("<nav class=\"dhlr-toc\">\n");
        for heading in &self.headings {
            html.push_str(&format!(
                "<p class=\"dhlr-toc-entry dhlr-toc-level-{}\">\
<a class=\"dhlr-toc-link\" href=\"#dhlr-h-{}\"><span class=\"dhlr-toc-text\">{}</span></a>\
<span class=\"dhlr-toc-leader\"></span>\
<span class=\"dhlr-toc-page\" data-dhlr-toc-page=\"{}\">0</span></p>\n",
                heading.level,
                heading.id,
                escape_html(&heading.text),
                heading.id
            ));
        }
        html.push_str("</nav>");
        html
    }

    pub(crate) fn apply_to_html(&self, html: &str) -> String {
        let mut output = html.to_string();
        for (id, token) in self.heading_tokens() {
            let level = self
                .headings
                .iter()
                .find(|heading| heading.id == id)
                .map(|heading| heading.level)
                .unwrap_or(1);
            let anchor = format!(
                "<span id=\"dhlr-h-{id}\" class=\"dhlr-page-anchor\">{}</span>",
                Self::heading_token(id, level)
            );
            output = output.replace(&token, &anchor);
        }
        let toc_html = self.render_toc_html();
        replace_block_marker(&output, TOC_MARKER, &toc_html)
    }

    pub(crate) fn finalize_html(
        &self,
        html: &str,
        page_numbers: &HashMap<usize, u32>,
    ) -> String {
        let mut output = html.to_string();
        for heading in &self.headings {
            let placeholder = format!(
                "<span class=\"dhlr-toc-page\" data-dhlr-toc-page=\"{}\">0</span>",
                heading.id
            );
            let page = page_numbers.get(&heading.id).copied().unwrap_or(1);
            output = output.replace(
                &placeholder,
                &format!(
                    "<span class=\"dhlr-toc-page\" data-dhlr-toc-page=\"{}\">{page}</span>",
                    heading.id
                ),
            );
            let token = Self::heading_token(heading.id, heading.level);
            let anchor = format!(
                "<span id=\"dhlr-h-{}\" class=\"dhlr-page-anchor\">{token}</span>",
                heading.id
            );
            output = output.replace(
                &anchor,
                &format!("<span id=\"dhlr-h-{}\"></span>", heading.id),
            );
        }
        output
    }
}

fn replace_block_marker(html: &str, marker: &str, replacement: &str) -> String {
    let mut output = html.to_string();
    while let Some(position) = output.find(marker) {
        let before = &output[..position];
        let mut replace_start = position;
        let mut replace_end = position + marker.len();
        if let Some(paragraph_start) = before.rfind("<p") {
            if let Some(open_end_offset) = before[paragraph_start..].find('>') {
                let open_end = paragraph_start + open_end_offset + 1;
                if output[open_end..position].trim().is_empty() {
                    let after = &output[replace_end..];
                    if let Some(close_offset) = after.find("</p>") {
                        if after[..close_offset].trim().is_empty() {
                            replace_start = paragraph_start;
                            replace_end += close_offset + 4;
                        }
                    }
                }
            }
        }
        output.replace_range(replace_start..replace_end, replacement);
        // Prevent re-matching a marker that could appear inside generated content.
        if replacement.contains(marker) {
            break;
        }
    }
    output
}

pub(crate) fn mark_document_xml(
    xml: &str,
    styles_xml: Option<&str>,
) -> (String, Option<WordTocPlan>) {
    let styles = styles_xml.map(StyleSheet::parse).unwrap_or_default();
    let Ok(document) = Document::parse(xml) else {
        return (xml.to_string(), None);
    };
    let Some(body) = document
        .root_element()
        .children()
        .find(|node| node.is_element() && local_name(*node) == "body")
    else {
        return (xml.to_string(), None);
    };
    let children: Vec<Node<'_, '_>> = body.children().filter(Node::is_element).collect();
    let regions = collect_toc_regions(&children, &styles);
    if regions.is_empty() {
        return (xml.to_string(), None);
    }

    let mut instructions: Vec<&str> = Vec::new();
    let mut toc_title = None;
    for region in &regions {
        if let Some(instruction) = region.instruction.as_deref() {
            instructions.push(instruction);
        }
        if toc_title.is_none() {
            toc_title = region.toc_title.clone();
        }
    }
    let allowed_levels = instructions
        .first()
        .map(|instruction| parse_toc_levels(instruction))
        .unwrap_or_else(|| (1..=3).collect());

    let mut headings = Vec::new();
    let mut edits: Vec<Edit> = Vec::new();
    for region in &regions {
        edits.push(Edit {
            start: region.start,
            end: region.end,
            replacement: marker_paragraph(TOC_MARKER),
        });
    }

    for node in body
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "p")
    {
        let range = node.range();
        if regions
            .iter()
            .any(|region| range.start >= region.start && range.end <= region.end)
        {
            continue;
        }
        let Some(level) = paragraph_heading_level(node, &styles) else {
            continue;
        };
        if !allowed_levels.contains(&level) {
            continue;
        }
        let text = paragraph_text(node);
        if text.is_empty() {
            continue;
        }
        let Some(insert_at) = heading_marker_insert_position(node) else {
            continue;
        };
        let id = headings.len() + 1;
        let token = WordTocPlan::heading_token(id, level);
        headings.push(TocHeading { id, level, text });
        edits.push(Edit {
            start: insert_at,
            end: insert_at,
            replacement: format!("<w:r><w:t xml:space=\"preserve\">{token}</w:t></w:r>"),
        });
    }

    edits.sort_by_key(|edit| (edit.start, edit.end));
    let mut marked = String::with_capacity(xml.len() + 512);
    let mut cursor = 0usize;
    for edit in edits {
        if edit.start < cursor || edit.end > xml.len() {
            continue;
        }
        marked.push_str(&xml[cursor..edit.start]);
        marked.push_str(&edit.replacement);
        cursor = edit.end;
    }
    marked.push_str(&xml[cursor..]);

    let style_css = build_toc_css(&styles, toc_title.is_some());
    (
        marked,
        Some(WordTocPlan {
            headings,
            style_css,
            toc_title,
        }),
    )
}

fn marker_paragraph(marker: &str) -> String {
    format!("<w:p><w:r><w:t>{marker}</w:t></w:r></w:p>")
}

fn collect_toc_regions(children: &[Node<'_, '_>], styles: &StyleSheet) -> Vec<TocRegion> {
    let mut regions: Vec<TocRegion> = Vec::new();

    for (index, child) in children.iter().enumerate() {
        if local_name(*child) != "sdt" || !is_toc_sdt(*child) {
            continue;
        }
        let range = child.range();
        let instruction = find_toc_instruction(*child);
        let mut toc_title = find_toc_heading_paragraph(*child, styles);
        let mut start = range.start;
        if toc_title.is_none()
            && let Some((previous_start, title)) =
                preceding_toc_heading(children, index, styles)
        {
            start = previous_start;
            toc_title = Some(title);
        }
        regions.push(TocRegion {
            start,
            end: range.end,
            instruction,
            toc_title,
        });
    }

    let mut fields: Vec<FieldScan> = Vec::new();
    for (index, child) in children.iter().enumerate() {
        for node in child.descendants().filter(Node::is_element) {
            match local_name(node) {
                "fldChar" => {
                    let kind = attr_value(node, "fldCharType").unwrap_or_default();
                    match kind.as_str() {
                        "begin" => fields.push(FieldScan {
                            instruction: String::new(),
                            collecting: true,
                            start_child: index,
                        }),
                        "separate" => {
                            if let Some(field) = fields.last_mut() {
                                field.collecting = false;
                            }
                        }
                        "end" => {
                            if let Some(field) = fields.pop()
                                && is_toc_instruction(&field.instruction)
                            {
                                let start = children[field.start_child].range().start;
                                let end = children[index].range().end;
                                let overlaps = regions
                                    .iter()
                                    .any(|region| start < region.end && end > region.start);
                                if !overlaps {
                                    let mut toc_title = toc_heading_from_children(
                                        &children[field.start_child..=index],
                                        styles,
                                    );
                                    let mut start = start;
                                    if toc_title.is_none()
                                        && let Some((previous_start, title)) =
                                            preceding_toc_heading(
                                                children,
                                                field.start_child,
                                                styles,
                                            )
                                    {
                                        start = previous_start;
                                        toc_title = Some(title);
                                    }
                                    regions.push(TocRegion {
                                        start,
                                        end,
                                        instruction: Some(field.instruction),
                                        toc_title,
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                }
                "instrText" => {
                    if let Some(field) = fields.last_mut()
                        && field.collecting
                        && let Some(text) = node.text()
                    {
                        field.instruction.push_str(text);
                    }
                }
                "fldSimple" => {
                    let instruction = attr_value(node, "instr").unwrap_or_default();
                    if !is_toc_instruction(&instruction) {
                        continue;
                    }
                    let start = children[index].range().start;
                    let end = children[index].range().end;
                    let overlaps = regions
                        .iter()
                        .any(|region| start < region.end && end > region.start);
                    if !overlaps {
                        let mut start = start;
                        let mut toc_title = None;
                        if let Some((previous_start, title)) =
                            preceding_toc_heading(children, index, styles)
                        {
                            start = previous_start;
                            toc_title = Some(title);
                        }
                        regions.push(TocRegion {
                            start,
                            end,
                            instruction: Some(instruction),
                            toc_title,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    regions.sort_by_key(|region| region.start);
    let mut merged: Vec<TocRegion> = Vec::new();
    for region in regions {
        if merged
            .iter()
            .any(|existing| region.start < existing.end && region.end > existing.start)
        {
            continue;
        }
        merged.push(region);
    }
    merged
}

fn preceding_toc_heading(
    children: &[Node<'_, '_>],
    index: usize,
    styles: &StyleSheet,
) -> Option<(usize, String)> {
    if index == 0 {
        return None;
    }
    let previous = children[index - 1];
    if local_name(previous) != "p" {
        return None;
    }
    if !is_toc_heading_style(paragraph_style_id(previous).as_deref(), styles) {
        return None;
    }
    let text = paragraph_text(previous);
    if text.is_empty() {
        return None;
    }
    Some((previous.range().start, text))
}

fn find_toc_instruction(node: Node<'_, '_>) -> Option<String> {
    for descendant in node.descendants().filter(Node::is_element) {
        match local_name(descendant) {
            "instrText" => {
                if let Some(text) = descendant.text()
                    && is_toc_instruction(text)
                {
                    return Some(text.to_string());
                }
            }
            "fldSimple" => {
                if let Some(instr) = attr_value(descendant, "instr")
                    && is_toc_instruction(&instr)
                {
                    return Some(instr);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_toc_heading_paragraph(node: Node<'_, '_>, styles: &StyleSheet) -> Option<String> {
    for descendant in node
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "p")
    {
        if !is_toc_heading_style(paragraph_style_id(descendant).as_deref(), styles) {
            continue;
        }
        let text = paragraph_text(descendant);
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

fn toc_heading_from_children(
    children: &[Node<'_, '_>],
    styles: &StyleSheet,
) -> Option<String> {
    for child in children {
        for descendant in child
            .descendants()
            .filter(|node| node.is_element() && local_name(*node) == "p")
        {
            if !is_toc_heading_style(paragraph_style_id(descendant).as_deref(), styles) {
                continue;
            }
            let text = paragraph_text(descendant);
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn is_toc_sdt(node: Node<'_, '_>) -> bool {
    node.descendants()
        .filter(|node| node.is_element() && local_name(*node) == "docPartGallery")
        .filter_map(|node| attr_value(node, "val"))
        .any(|value| value.trim().eq_ignore_ascii_case("Table of Contents"))
}

fn is_toc_instruction(instruction: &str) -> bool {
    instruction
        .split_whitespace()
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("TOC"))
}

fn parse_toc_levels(instruction: &str) -> BTreeSet<u8> {
    let tokens = tokenize_instruction(instruction);
    let mut levels = BTreeSet::new();
    let mut has_o = false;
    let mut has_u = false;
    let mut index = 0usize;
    while index < tokens.len() {
        let token = &tokens[index];
        if token.eq_ignore_ascii_case("\\o") && index + 1 < tokens.len() {
            has_o = true;
            if let Some((start, end)) = parse_level_range(&tokens[index + 1]) {
                for level in start..=end {
                    levels.insert(level);
                }
            }
            index += 2;
            continue;
        }
        if token.eq_ignore_ascii_case("\\u") {
            has_u = true;
        }
        index += 1;
    }
    if !has_o {
        if has_u {
            for level in 1..=9 {
                levels.insert(level);
            }
        } else {
            for level in 1..=3 {
                levels.insert(level);
            }
        }
    }
    levels
}

fn tokenize_instruction(instruction: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for character in instruction.chars() {
        match character {
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn parse_level_range(value: &str) -> Option<(u8, u8)> {
    let trimmed = value.trim();
    if let Some((left, right)) = trimmed.split_once('-') {
        let start = parse_level(left)?;
        let end = parse_level(right)?;
        if start <= end {
            Some((start, end))
        } else {
            Some((end, start))
        }
    } else {
        let level = parse_level(trimmed)?;
        Some((level, level))
    }
}

fn parse_level(value: &str) -> Option<u8> {
    let level = value.trim().parse::<u8>().ok()?;
    (1..=9).contains(&level).then_some(level)
}

fn paragraph_heading_level(paragraph: Node<'_, '_>, styles: &StyleSheet) -> Option<u8> {
    let style_id = paragraph_style_id(paragraph);
    if is_toc_style(style_id.as_deref(), styles) {
        return None;
    }
    if let Some(p_pr) = paragraph.children().find(|node| {
        node.is_element() && local_name(*node) == "pPr"
    }) {
        if let Some(outline) = p_pr.children().find(|node| {
            node.is_element() && local_name(*node) == "outlineLvl"
        })
            && let Some(value) = attr_u8(outline, "val")
        {
            return Some(value.saturating_add(1).min(9));
        }
    }
    let style_id = style_id?;
    styles.heading_level(&style_id)
}

fn paragraph_style_id(paragraph: Node<'_, '_>) -> Option<String> {
    let p_pr = paragraph
        .children()
        .find(|node| node.is_element() && local_name(*node) == "pPr")?;
    let p_style = p_pr
        .children()
        .find(|node| node.is_element() && local_name(*node) == "pStyle")?;
    attr_value(p_style, "val")
}

fn heading_marker_insert_position(paragraph: Node<'_, '_>) -> Option<usize> {
    let mut children = paragraph.children().filter(Node::is_element);
    let first = children.next()?;
    if local_name(first) == "pPr" {
        Some(first.range().end)
    } else {
        Some(first.range().start)
    }
}

fn paragraph_text(paragraph: Node<'_, '_>) -> String {
    let mut text = String::new();
    for node in paragraph
        .descendants()
        .filter(|node| node.is_element() && local_name(*node) == "t")
    {
        if let Some(value) = node.text() {
            if value.contains("DHLR_WORD_") {
                continue;
            }
            text.push_str(value);
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl StyleSheet {
    fn parse(xml: &str) -> Self {
        let mut styles = HashMap::new();
        let Ok(document) = Document::parse(xml) else {
            return Self { styles };
        };
        for node in document
            .descendants()
            .filter(|node| node.is_element() && local_name(*node) == "style")
        {
            let Some(style_id) = attr_value(node, "styleId") else {
                continue;
            };
            let name = node
                .children()
                .find(|child| child.is_element() && local_name(*child) == "name")
                .and_then(|child| attr_value(child, "val"))
                .unwrap_or_default();
            let based_on = node
                .children()
                .find(|child| child.is_element() && local_name(*child) == "basedOn")
                .and_then(|child| attr_value(child, "val"));
            let mut definition = StyleDef {
                name,
                based_on,
                ..StyleDef::default()
            };
            if let Some(p_pr) = node
                .children()
                .find(|child| child.is_element() && local_name(*child) == "pPr")
            {
                let (para, outline) = parse_p_pr(p_pr);
                definition.para = para;
                definition.outline_level = outline;
            }
            if let Some(r_pr) = node
                .children()
                .find(|child| child.is_element() && local_name(*child) == "rPr")
            {
                definition.run = parse_r_pr(r_pr);
            }
            styles.insert(style_id, definition);
        }
        Self { styles }
    }

    fn heading_level(&self, style_id: &str) -> Option<u8> {
        let mut current = Some(style_id.to_string());
        let mut depth = 0usize;
        while let Some(id) = current {
            if depth > 16 {
                break;
            }
            depth += 1;
            if let Some(definition) = self.styles.get(&id) {
                if let Some(level) = definition.outline_level {
                    return Some(level.saturating_add(1).min(9));
                }
                if let Some(level) = parse_heading_label(&definition.name) {
                    return Some(level);
                }
                current = definition.based_on.clone();
            } else {
                return parse_heading_label(&id);
            }
        }
        parse_heading_label(style_id)
    }

    fn resolve(&self, style_id: &str) -> (RunProps, ParaProps) {
        let mut chain = Vec::new();
        let mut current = Some(style_id.to_string());
        let mut depth = 0usize;
        while let Some(id) = current {
            if depth > 16 {
                break;
            }
            depth += 1;
            let Some(definition) = self.styles.get(&id) else {
                break;
            };
            chain.push(definition);
            current = definition.based_on.clone();
        }
        let mut run = RunProps::default();
        let mut para = ParaProps::default();
        for definition in chain.into_iter().rev() {
            merge_run(&mut run, &definition.run);
            merge_para(&mut para, &definition.para);
        }
        (run, para)
    }

    fn find_toc_style(&self, level: u8) -> Option<String> {
        let name_needle = format!("toc {level}");
        let id_needle = format!("toc{level}");
        self.styles
            .iter()
            .find(|(id, definition)| {
                definition.name.trim().eq_ignore_ascii_case(&name_needle)
                    || id.eq_ignore_ascii_case(&id_needle)
                    || definition.name.trim().eq_ignore_ascii_case(&id_needle)
            })
            .map(|(id, _)| id.clone())
    }

    fn find_toc_heading_style(&self) -> Option<String> {
        self.styles
            .iter()
            .find(|(id, definition)| {
                definition.name.trim().eq_ignore_ascii_case("toc heading")
                    || id.eq_ignore_ascii_case("tocheading")
                    || id.eq_ignore_ascii_case("toc heading")
            })
            .map(|(id, _)| id.clone())
    }
}

fn merge_run(target: &mut RunProps, source: &RunProps) {
    if source.font_family.is_some() {
        target.font_family = source.font_family.clone();
    }
    if source.font_size_pt.is_some() {
        target.font_size_pt = source.font_size_pt;
    }
    if source.bold.is_some() {
        target.bold = source.bold;
    }
    if source.italic.is_some() {
        target.italic = source.italic;
    }
    if source.underline.is_some() {
        target.underline = source.underline;
    }
    if source.color.is_some() {
        target.color = source.color.clone();
    }
}

fn merge_para(target: &mut ParaProps, source: &ParaProps) {
    if source.margin_before_pt.is_some() {
        target.margin_before_pt = source.margin_before_pt;
    }
    if source.margin_after_pt.is_some() {
        target.margin_after_pt = source.margin_after_pt;
    }
    if source.indent_left_pt.is_some() {
        target.indent_left_pt = source.indent_left_pt;
    }
    if source.text_indent_pt.is_some() {
        target.text_indent_pt = source.text_indent_pt;
    }
    if source.align.is_some() {
        target.align = source.align.clone();
    }
}

fn parse_p_pr(p_pr: Node<'_, '_>) -> (ParaProps, Option<u8>) {
    let mut para = ParaProps::default();
    let mut outline = None;
    for child in p_pr.children().filter(Node::is_element) {
        match local_name(child) {
            "outlineLvl" => {
                outline = attr_u8(child, "val").map(|value| value.min(8));
            }
            "spacing" => {
                para.margin_before_pt = attr_u32(child, "before").map(|value| value as f64 / 20.0);
                para.margin_after_pt = attr_u32(child, "after").map(|value| value as f64 / 20.0);
            }
            "ind" => {
                if let Some(value) = attr_u32(child, "left").or_else(|| attr_u32(child, "start")) {
                    para.indent_left_pt = Some(value as f64 / 20.0);
                }
                if let Some(value) = attr_u32(child, "firstLine") {
                    para.text_indent_pt = Some(value as f64 / 20.0);
                } else if let Some(value) = attr_u32(child, "hanging") {
                    para.text_indent_pt = Some(-(value as f64 / 20.0));
                }
            }
            "jc" => {
                if let Some(value) = attr_value(child, "val") {
                    let align = match value.to_ascii_lowercase().as_str() {
                        "center" => Some("center"),
                        "right" | "end" => Some("right"),
                        "both" | "distribute" => Some("justify"),
                        "left" | "start" => Some("left"),
                        _ => None,
                    };
                    if let Some(align) = align {
                        para.align = Some(align.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    (para, outline)
}

fn parse_r_pr(r_pr: Node<'_, '_>) -> RunProps {
    let mut run = RunProps::default();
    for child in r_pr.children().filter(Node::is_element) {
        match local_name(child) {
            "rFonts" => {
                if let Some(font) = attr_value(child, "eastAsia")
                    .or_else(|| attr_value(child, "ascii"))
                    .or_else(|| attr_value(child, "hAnsi"))
                {
                    run.font_family = Some(font);
                }
            }
            "sz" => {
                if let Some(value) = attr_u32(child, "val") {
                    run.font_size_pt = Some(value as f64 / 2.0);
                }
            }
            "b" => run.bold = Some(on_off(child)),
            "i" => run.italic = Some(on_off(child)),
            "u" => {
                let enabled = attr_value(child, "val")
                    .map(|value| !value.eq_ignore_ascii_case("none"))
                    .unwrap_or(true);
                run.underline = Some(enabled);
            }
            "color" => {
                if let Some(value) = attr_value(child, "val") {
                    let trimmed = value.trim();
                    if !trimmed.eq_ignore_ascii_case("auto")
                        && trimmed.chars().all(|c| c.is_ascii_hexdigit())
                        && (trimmed.len() == 6 || trimmed.len() == 3)
                    {
                        run.color = Some(format!("#{trimmed}"));
                    }
                }
            }
            _ => {}
        }
    }
    run
}

fn on_off(node: Node<'_, '_>) -> bool {
    match attr_value(node, "val") {
        Some(value) => !matches!(
            value.to_ascii_lowercase().as_str(),
            "0" | "false" | "off"
        ),
        None => true,
    }
}

fn parse_heading_label(text: &str) -> Option<u8> {
    let trimmed = text.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("heading") {
        return parse_level(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("标题") {
        return parse_level(rest);
    }
    None
}

fn is_toc_style(style_id: Option<&str>, styles: &StyleSheet) -> bool {
    let Some(style_id) = style_id else {
        return false;
    };
    if style_id.eq_ignore_ascii_case("TOCHeading")
        || style_id.to_ascii_lowercase().starts_with("toc")
    {
        return true;
    }
    styles
        .styles
        .get(style_id)
        .is_some_and(|definition| definition.name.trim().to_ascii_lowercase().starts_with("toc"))
}

fn is_toc_heading_style(style_id: Option<&str>, styles: &StyleSheet) -> bool {
    let Some(style_id) = style_id else {
        return false;
    };
    if style_id.eq_ignore_ascii_case("tocheading")
        || style_id.eq_ignore_ascii_case("toc heading")
    {
        return true;
    }
    styles.styles.get(style_id).is_some_and(|definition| {
        definition.name.trim().eq_ignore_ascii_case("toc heading")
    })
}

fn build_toc_css(styles: &StyleSheet, has_title: bool) -> String {
    let mut css = String::new();
    css.push_str(WordTocPlan::marker_css());
    css.push_str(".dhlr-toc { margin: 0 0 1.5em; }\n");
    if has_title {
        let title_css = styles
            .find_toc_heading_style()
            .map(|id| style_css_for(&styles.resolve(&id)))
            .unwrap_or_default();
        css.push_str(".dhlr-toc-title {");
        if title_css.is_empty() {
            css.push_str(" font-weight: bold; margin: 0 0 0.8em;");
        } else {
            css.push_str(&title_css);
        }
        css.push_str(" }\n");
    }
    css.push_str(
        ".dhlr-toc-entry { display: flex; align-items: baseline; margin: 0; padding: 0; }\n",
    );
    css.push_str(".dhlr-toc-link { color: inherit; text-decoration: none; flex: 0 1 auto; }\n");
    css.push_str(
        ".dhlr-toc-leader { flex: 1 1 auto; border-bottom: 1px dotted currentColor; margin: 0 0.35em; min-width: 1em; transform: translateY(-0.25em); }\n",
    );
    css.push_str(
        ".dhlr-toc-page { flex: 0 0 auto; min-width: 4ch; text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }\n",
    );
    for level in 1..=9u8 {
        let mut declaration = String::new();
        let mut has_declaration = false;
        if let Some(style_id) = styles.find_toc_style(level) {
            let (run, para) = styles.resolve(&style_id);
            declaration = style_css_for(&(run, para));
            has_declaration = !declaration.is_empty();
        }
        if !has_declaration {
            let indent = (level as f64 - 1.0) * 18.0;
            if indent > 0.0 {
                declaration.push_str(&format!(" padding-left: {indent:.0}pt;"));
            }
        }
        if !declaration.is_empty() {
            css.push_str(&format!(".dhlr-toc-level-{level} {{{declaration} }}\n"));
        }
    }
    css
}

fn style_css_for((run, para): &(RunProps, ParaProps)) -> String {
    let mut declarations = String::new();
    if let Some(font) = &run.font_family {
        declarations.push_str(&format!(" font-family: \"{}\", sans-serif;", escape_css(font)));
    }
    if let Some(size) = run.font_size_pt {
        declarations.push_str(&format!(" font-size: {size:.1}pt;"));
    }
    if run.bold == Some(true) {
        declarations.push_str(" font-weight: bold;");
    }
    if run.italic == Some(true) {
        declarations.push_str(" font-style: italic;");
    }
    if run.underline == Some(true) {
        declarations.push_str(" text-decoration: underline;");
    }
    if let Some(color) = &run.color {
        declarations.push_str(&format!(" color: {color};"));
    }
    if let Some(before) = para.margin_before_pt {
        declarations.push_str(&format!(" margin-top: {before:.1}pt;"));
    }
    if let Some(after) = para.margin_after_pt {
        declarations.push_str(&format!(" margin-bottom: {after:.1}pt;"));
    }
    if let Some(left) = para.indent_left_pt {
        declarations.push_str(&format!(" padding-left: {left:.1}pt;"));
    }
    if let Some(indent) = para.text_indent_pt {
        declarations.push_str(&format!(" text-indent: {indent:.1}pt;"));
    }
    if let Some(align) = &para.align {
        declarations.push_str(&format!(" text-align: {align};"));
    }
    declarations
}

pub(crate) fn detect_heading_pages(
    pdf_path: &Path,
    plan: &WordTocPlan,
) -> HashMap<usize, u32> {
    let mut pages = HashMap::new();
    let Ok(document) = lopdf::Document::load(pdf_path) else {
        return fallback_page_numbers(plan, pages);
    };
    let page_count = document.get_pages().len() as u32;
    let tokens = plan.heading_tokens();
    for page in 1..=page_count {
        let Ok(text) = document.extract_text(&[page]) else {
            continue;
        };
        let compact: String = text.chars().filter(|character| !character.is_whitespace()).collect();
        for (id, token) in &tokens {
            if !pages.contains_key(id) && compact.contains(token) {
                pages.insert(*id, page);
            }
        }
    }
    fallback_page_numbers(plan, pages)
}

fn fallback_page_numbers(
    plan: &WordTocPlan,
    mut pages: HashMap<usize, u32>,
) -> HashMap<usize, u32> {
    let mut previous = 1u32;
    for heading in &plan.headings {
        let page = pages.get(&heading.id).copied().unwrap_or(previous);
        pages.insert(heading.id, page);
        previous = page;
    }
    pages
}

fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn escape_css(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

fn local_name<'a, 'input>(node: Node<'a, 'input>) -> &'a str {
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

fn attr_u8(node: Node<'_, '_>, name: &str) -> Option<u8> {
    attr_value(node, name)?.trim().parse::<u8>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:style w:type="paragraph" w:styleId="Heading1">
  <w:name w:val="heading 1"/>
  <w:pPr><w:outlineLvl w:val="0"/></w:pPr>
  <w:rPr><w:sz w:val="32"/><w:b/></w:rPr>
</w:style>
<w:style w:type="paragraph" w:styleId="Heading2">
  <w:name w:val="heading 2"/>
  <w:pPr><w:outlineLvl w:val="1"/></w:pPr>
</w:style>
<w:style w:type="paragraph" w:styleId="TOC1">
  <w:name w:val="toc 1"/>
  <w:pPr><w:spacing w:before="120" w:after="60"/></w:pPr>
  <w:rPr><w:rFonts w:eastAsia="微软雅黑"/><w:sz w:val="24"/><w:b/></w:rPr>
</w:style>
<w:style w:type="paragraph" w:styleId="TOCHeading">
  <w:name w:val="TOC Heading"/>
  <w:rPr><w:sz w:val="32"/><w:b/></w:rPr>
</w:style>
</w:styles>"#;

    const DOCUMENT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:body>
<w:p><w:pPr><w:pStyle w:val="TOCHeading"/></w:pPr><w:r><w:t>目录</w:t></w:r></w:p>
<w:p>
  <w:r><w:fldChar w:fldCharType="begin"/></w:r>
  <w:r><w:instrText xml:space="preserve"> TOC \o "1-2" \h \z \u </w:instrText></w:r>
  <w:r><w:fldChar w:fldCharType="separate"/></w:r>
  <w:r><w:t>第一章 概述</w:t></w:r>
  <w:r><w:fldChar w:fldCharType="end"/></w:r>
</w:p>
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>第一章 概述</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>1.1 背景</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:t>正文内容</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>
</w:body>
</w:document>"#;

    #[test]
    fn marks_toc_and_headings_with_levels() {
        let (marked, plan) = mark_document_xml(DOCUMENT_XML, Some(STYLES_XML));
        let plan = plan.unwrap();

        assert!(marked.contains(TOC_MARKER));
        assert!(!marked.contains("TOC \\o"));
        assert_eq!(plan.headings.len(), 2);
        assert_eq!(plan.headings[0].level, 1);
        assert_eq!(plan.headings[0].text, "第一章 概述");
        assert_eq!(plan.headings[1].level, 2);
        assert!(marked.contains("DHLRANCHOR0001L1X"));
        assert!(marked.contains("DHLRANCHOR0002L2X"));
        assert_eq!(plan.toc_title.as_deref(), Some("目录"));
        assert!(plan.style_css.contains("font-size: 12.0pt;"));
        assert!(plan.style_css.contains("font-family: \"微软雅黑\""));
        assert!(plan.style_css.contains(".dhlr-toc-title { font-size: 16.0pt; font-weight: bold; }"));
    }

    #[test]
    fn applies_toc_markers_and_fills_page_numbers() {
        let (marked, plan) = mark_document_xml(DOCUMENT_XML, Some(STYLES_XML));
        let plan = plan.unwrap();
        assert!(marked.contains(TOC_MARKER));
        let html = r#"<p>目录</p>
<p>__DHLR_WORD_TOC__</p>
<h1>DHLRANCHOR0001L1X第一章 概述</h1>
<h2>DHLRANCHOR0002L2X1.1 背景</h2>"#;

        let applied = plan.apply_to_html(html);
        assert!(applied.contains("<nav class=\"dhlr-toc\">"));
        assert!(applied.contains("data-dhlr-toc-page=\"1\">0</span>"));
        assert!(applied.contains("id=\"dhlr-h-1\" class=\"dhlr-page-anchor\""));
        assert!(!applied.contains(TOC_MARKER));

        let mut pages = HashMap::new();
        pages.insert(1, 2);
        pages.insert(2, 3);
        let finalized = plan.finalize_html(&applied, &pages);
        assert!(finalized.contains("data-dhlr-toc-page=\"1\">2</span>"));
        assert!(finalized.contains("data-dhlr-toc-page=\"2\">3</span>"));
        assert!(!finalized.contains("DHLRANCHOR0001L1X"));
        assert!(finalized.contains("<span id=\"dhlr-h-1\"></span>"));
    }

    #[test]
    fn respects_toc_level_switch() {
        let xml = DOCUMENT_XML.replace(r#"\o "1-2""#, r#"\o "1-1""#);
        let (_, plan) = mark_document_xml(&xml, Some(STYLES_XML));
        let plan = plan.unwrap();
        assert_eq!(plan.headings.len(), 1);
        assert_eq!(plan.headings[0].level, 1);
    }

    #[test]
    fn no_toc_leaves_document_unchanged() {
        let xml = DOCUMENT_XML.replace(" TOC \\o \"1-2\" \\h \\z \\u ", " PAGE ");
        let (marked, plan) = mark_document_xml(&xml, Some(STYLES_XML));
        assert!(plan.is_none());
        assert_eq!(marked, xml);
    }

    #[test]
    fn toc_sdt_is_detected_and_removed() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:body>
<w:sdt>
  <w:sdtPr><w:docPartObj><w:docPartGallery w:val="Table of Contents"/></w:docPartObj></w:sdtPr>
  <w:sdtContent>
    <w:p><w:pPr><w:pStyle w:val="TOCHeading"/></w:pPr><w:r><w:t>Contents</w:t></w:r></w:p>
    <w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr><w:r><w:t>Old entry</w:t></w:r></w:p>
  </w:sdtContent>
</w:sdt>
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Chapter One</w:t></w:r></w:p>
<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>
</w:body>
</w:document>"#;
        let (marked, plan) = mark_document_xml(xml, Some(STYLES_XML));
        let plan = plan.unwrap();
        assert!(marked.contains(TOC_MARKER));
        assert!(!marked.contains("Old entry"));
        assert_eq!(plan.toc_title.as_deref(), Some("Contents"));
        assert_eq!(plan.headings.len(), 1);
        assert_eq!(plan.headings[0].text, "Chapter One");
    }
}
