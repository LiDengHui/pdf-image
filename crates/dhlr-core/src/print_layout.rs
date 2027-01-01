use std::path::Path;

use lopdf::{Dictionary, Document as LoDocument, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};

use crate::print::{PageRef, build_document_from_page_refs, inherited, number, parse_page_ranges};
use crate::{AppError, Result};

const MM_TO_PT: f32 = 72.0 / 25.4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    Auto,
    Portrait,
    Landscape,
}

impl Default for Orientation {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperSize {
    Auto,
    A4,
    Letter,
    A3,
    Custom {
        width_mm: f32,
        height_mm: f32,
    },
}

impl Default for PaperSize {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScaleMode {
    Fit,
    Shrink,
    Actual,
    Percent(f32),
}

impl Default for ScaleMode {
    fn default() -> Self {
        Self::Fit
    }
}

/// 一条页面规则。`pages` 支持 `1-3,5`、`odd`、`even`、`all`。
/// 多条规则按顺序匹配同一张源页时，后面的规则覆盖前面的规则。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageRule {
    pub pages: String,
    pub orientation: Orientation,
    pub paper: PaperSize,
    pub scale: ScaleMode,
    /// 内容旋转角度（度）。`None` 表示按纸张方向自动旋转。
    pub rotate: Option<u16>,
    pub margin_mm: f32,
}

impl Default for PageRule {
    fn default() -> Self {
        Self {
            pages: "all".to_string(),
            orientation: Orientation::Auto,
            paper: PaperSize::Auto,
            scale: ScaleMode::Fit,
            rotate: None,
            margin_mm: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintSpec {
    /// 要输出的源页，例如 `1-3,5` 或 `all`。
    pub pages: String,
    pub rules: Vec<PageRule>,
    pub default: PageRule,
}

impl Default for PrintSpec {
    fn default() -> Self {
        Self {
            pages: "all".to_string(),
            rules: Vec::new(),
            default: PageRule::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrintSummary {
    pub source_pages: Vec<u32>,
    pub output_pages: usize,
}

#[derive(Debug, Clone)]
enum Selector {
    All,
    Odd,
    Even,
    Pages(Vec<u32>),
}

impl Selector {
    fn parse(raw: &str, page_count: u32) -> Result<Self> {
        let trimmed = raw.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "" | "all" => Ok(Self::All),
            "odd" => Ok(Self::Odd),
            "even" => Ok(Self::Even),
            _ => Ok(Self::Pages(parse_page_ranges(trimmed, page_count)?)),
        }
    }

    fn matches(&self, page: u32) -> bool {
        match self {
            Self::All => true,
            Self::Odd => page % 2 == 1,
            Self::Even => page % 2 == 0,
            Self::Pages(pages) => pages.binary_search(&page).is_ok(),
        }
    }

    fn collect(&self, page_count: u32) -> Vec<u32> {
        match self {
            Self::All => (1..=page_count).collect(),
            Self::Odd => (1..=page_count).filter(|page| page % 2 == 1).collect(),
            Self::Even => (1..=page_count).filter(|page| page % 2 == 0).collect(),
            Self::Pages(pages) => pages.clone(),
        }
    }
}

/// 解析命令行规则字符串：`1-3,5:landscape,a4,shrink,margin=10,rotate=auto`。
pub fn parse_page_rule(text: &str) -> Result<PageRule> {
    let (selector, options) = text.split_once(':').ok_or_else(|| {
        AppError::PrintPdf(format!(
            "打印规则需要写成 页码:选项，例如 1-3:landscape,a4，收到 {text}"
        ))
    })?;
    let selector = selector.trim();
    if selector.is_empty() {
        return Err(AppError::PrintPdf(format!(
            "打印规则缺少页码范围：{text}"
        )));
    }
    let mut rule = PageRule {
        pages: selector.to_string(),
        ..PageRule::default()
    };
    for raw in options.split(',') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((key, value)) = token.split_once('=') {
            let value = value.trim();
            match key.trim().to_ascii_lowercase().as_str() {
                "margin" => {
                    rule.margin_mm = parse_non_negative(value, "margin")?;
                }
                "rotate" => {
                    if value.eq_ignore_ascii_case("auto") {
                        rule.rotate = None;
                    } else {
                        let degrees = value.parse::<u16>().map_err(|_| {
                            AppError::PrintPdf(format!("rotate 需要 auto/0/90/180/270，收到 {value}"))
                        })?;
                        if degrees % 90 != 0 || degrees >= 360 {
                            return Err(AppError::PrintPdf(format!(
                                "rotate 需要 auto/0/90/180/270，收到 {value}"
                            )));
                        }
                        rule.rotate = Some(degrees);
                    }
                }
                "percent" => {
                    let percent = value.parse::<f32>().map_err(|_| {
                        AppError::PrintPdf(format!("percent 需要正数，收到 {value}"))
                    })?;
                    if !percent.is_finite() || percent <= 0.0 {
                        return Err(AppError::PrintPdf(format!(
                            "percent 需要正数，收到 {value}"
                        )));
                    }
                    rule.scale = ScaleMode::Percent(percent);
                }
                other => {
                    return Err(AppError::PrintPdf(format!(
                        "未知规则选项 {other}（{text}）"
                    )));
                }
            }
            continue;
        }
        match token.to_ascii_lowercase().as_str() {
            "auto" | "自动" => rule.orientation = Orientation::Auto,
            "portrait" | "竖版" => rule.orientation = Orientation::Portrait,
            "landscape" | "横版" => rule.orientation = Orientation::Landscape,
            "a4" => rule.paper = PaperSize::A4,
            "a3" => rule.paper = PaperSize::A3,
            "letter" => rule.paper = PaperSize::Letter,
            "fit" | "适应" => rule.scale = ScaleMode::Fit,
            "shrink" | "缩小" => rule.scale = ScaleMode::Shrink,
            "actual" | "原始" => rule.scale = ScaleMode::Actual,
            other => {
                return Err(AppError::PrintPdf(format!(
                    "未知规则选项 {other}（{text}）"
                )));
            }
        }
    }
    Ok(rule)
}

fn parse_non_negative(value: &str, name: &str) -> Result<f32> {
    let parsed = value
        .parse::<f32>()
        .map_err(|_| AppError::PrintPdf(format!("{name} 需要非负数，收到 {value}")))?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(AppError::PrintPdf(format!(
            "{name} 需要非负数，收到 {value}"
        )));
    }
    Ok(parsed)
}

#[derive(Debug, Clone, Copy)]
struct Affine {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

impl Affine {
    const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    fn translate(tx: f32, ty: f32) -> Self {
        Self {
            e: tx,
            f: ty,
            ..Self::IDENTITY
        }
    }

    /// 先应用 `self`，再应用 `next`。
    fn then(self, next: Self) -> Self {
        Self {
            a: next.a * self.a + next.c * self.b,
            b: next.b * self.a + next.d * self.b,
            c: next.a * self.c + next.c * self.d,
            d: next.b * self.c + next.d * self.d,
            e: next.a * self.e + next.c * self.f + next.e,
            f: next.b * self.e + next.d * self.f + next.f,
        }
    }
}

#[derive(Debug, Clone)]
struct PageGeometry {
    raw_width: f32,
    raw_height: f32,
    min_x: f32,
    min_y: f32,
    rotation: i64,
    width: f32,
    height: f32,
}

struct PageLayout {
    width: f32,
    height: f32,
    matrix: Affine,
}

/// 按 `spec` 重新排版 PDF 并写到 `output`：每张输出页都有独立的纸张方向和 MediaBox，
/// 内容以矩阵变换保留矢量与文字。
pub fn compile_print_document(
    input: &Path,
    spec: &PrintSpec,
    output: &Path,
) -> Result<PrintSummary> {
    let mut source = crate::pdf_load::load_pdf_document(input)?;
    let page_count = source.get_pages().len() as u32;
    if page_count == 0 {
        return Err(AppError::EmptyDocument);
    }

    let geometries = normalize_source_pages(&mut source, page_count)?;
    let source_pages = Selector::parse(&spec.pages, page_count)?.collect(page_count);
    if source_pages.is_empty() {
        return Err(AppError::PrintPdf("没有选择要打印的页面".into()));
    }

    let mut rules = Vec::with_capacity(spec.rules.len());
    for rule in &spec.rules {
        rules.push((Selector::parse(&rule.pages, page_count)?, rule));
    }

    let order = source_pages
        .iter()
        .map(|page| PageRef {
            doc: 0,
            page: *page,
        })
        .collect::<Vec<_>>();
    source.renumber_objects_with(1);
    let mut document = build_document_from_page_refs(std::slice::from_ref(&source), &order)?;

    let output_page_ids = document.get_pages().into_values().collect::<Vec<_>>();
    if output_page_ids.len() != source_pages.len() {
        return Err(AppError::PrintPdf(
            "重新排版后页数不一致，无法继续".into(),
        ));
    }

    for (page_id, source_page) in output_page_ids.iter().zip(source_pages.iter()) {
        let geometry = &geometries[(*source_page - 1) as usize];
        let rule = rules
            .iter()
            .rev()
            .find(|(selector, _)| selector.matches(*source_page))
            .map(|(_, rule)| *rule)
            .unwrap_or(&spec.default);
        let layout = compute_layout(*source_page, geometry, rule)?;
        apply_layout(&mut document, *page_id, &layout)?;
    }

    document.prune_objects();
    document.renumber_objects();
    document.adjust_zero_pages();

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    document.save(output)?;

    Ok(PrintSummary {
        output_pages: source_pages.len(),
        source_pages,
    })
}

fn normalize_source_pages(
    document: &mut LoDocument,
    page_count: u32,
) -> Result<Vec<PageGeometry>> {
    let page_ids = document.get_pages();
    let mut geometries = Vec::with_capacity(page_count as usize);
    for (number, page_id) in page_ids {
        let (media_box, rotation, resources) = {
            let page = document.get_object(page_id)?.as_dict()?;
            let media_box = inherited(document, page, b"MediaBox")
                .cloned()
                .ok_or_else(|| AppError::PrintPdf(format!("第 {number} 页缺少 MediaBox")))?;
            let rotation = inherited(document, page, b"Rotate")
                .and_then(|value| value.as_i64().ok())
                .unwrap_or(0)
                .rem_euclid(360);
            let resources = inherited(document, page, b"Resources")
                .cloned()
                .unwrap_or_else(|| Object::Dictionary(Dictionary::new()));
            (media_box, rotation, resources)
        };
        let geometry = geometry_from_media_box(number, &media_box, rotation)?;
        let page = document.get_object_mut(page_id)?.as_dict_mut()?;
        page.set("MediaBox", media_box);
        page.set("Rotate", rotation);
        page.set("Resources", resources);
        geometries.push(geometry);
    }
    Ok(geometries)
}

fn geometry_from_media_box(page: u32, media_box: &Object, rotation: i64) -> Result<PageGeometry> {
    if rotation % 90 != 0 {
        return Err(AppError::PrintPdf(format!(
            "第 {page} 页的旋转角度 {rotation} 不是 90 的倍数"
        )));
    }
    let values = media_box
        .as_array()
        .map_err(|_| AppError::PrintPdf(format!("第 {page} 页的 MediaBox 不是数组")))?;
    if values.len() < 4 {
        return Err(AppError::PrintPdf(format!(
            "第 {page} 页的 MediaBox 需要四个数值"
        )));
    }
    let x1 = number(&values[0]).min(number(&values[2]));
    let y1 = number(&values[1]).min(number(&values[3]));
    let raw_width = (number(&values[2]) - number(&values[0])).abs();
    let raw_height = (number(&values[3]) - number(&values[1])).abs();
    if raw_width <= 0.0 || raw_height <= 0.0 {
        return Err(AppError::PrintPdf(format!(
            "第 {page} 页的 MediaBox 尺寸无效"
        )));
    }
    let (width, height) = if rotation == 90 || rotation == 270 {
        (raw_height, raw_width)
    } else {
        (raw_width, raw_height)
    };
    Ok(PageGeometry {
        raw_width,
        raw_height,
        min_x: x1,
        min_y: y1,
        rotation,
        width,
        height,
    })
}

fn normalize_matrix(geometry: &PageGeometry) -> Affine {
    let translate = Affine::translate(-geometry.min_x, -geometry.min_y);
    let rotate = match geometry.rotation {
        90 => Affine {
            a: 0.0,
            b: -1.0,
            c: 1.0,
            d: 0.0,
            e: 0.0,
            f: geometry.raw_width,
        },
        180 => Affine {
            a: -1.0,
            b: 0.0,
            c: 0.0,
            d: -1.0,
            e: geometry.raw_width,
            f: geometry.raw_height,
        },
        270 => Affine {
            a: 0.0,
            b: 1.0,
            c: -1.0,
            d: 0.0,
            e: geometry.raw_height,
            f: 0.0,
        },
        _ => Affine::IDENTITY,
    };
    translate.then(rotate)
}

fn compute_layout(page: u32, geometry: &PageGeometry, rule: &PageRule) -> Result<PageLayout> {
    if !rule.margin_mm.is_finite() || rule.margin_mm < 0.0 {
        return Err(AppError::PrintPdf(format!(
            "第 {page} 页的页边距无效：{}",
            rule.margin_mm
        )));
    }
    let (paper_width, paper_height) = target_page_size(page, rule, geometry)?;
    let margin = rule.margin_mm * MM_TO_PT;
    let box_width = paper_width - margin * 2.0;
    let box_height = paper_height - margin * 2.0;
    if box_width <= 0.0 || box_height <= 0.0 {
        return Err(AppError::PrintPdf(format!(
            "第 {page} 页的页边距过大，内容区域不足"
        )));
    }

    let degrees = match rule.rotate {
        Some(degrees) => {
            if degrees % 90 != 0 {
                return Err(AppError::PrintPdf(format!(
                    "第 {page} 页的旋转角度 {degrees} 不是 90 的倍数"
                )));
            }
            degrees % 360
        }
        None => {
            let source_landscape = geometry.width > geometry.height;
            let box_landscape = box_width > box_height;
            if (geometry.width - geometry.height).abs() > f32::EPSILON
                && source_landscape != box_landscape
            {
                90
            } else {
                0
            }
        }
    };

    let content_rotate = match degrees {
        90 => Affine {
            a: 0.0,
            b: 1.0,
            c: -1.0,
            d: 0.0,
            e: geometry.height,
            f: 0.0,
        },
        180 => Affine {
            a: -1.0,
            b: 0.0,
            c: 0.0,
            d: -1.0,
            e: geometry.width,
            f: geometry.height,
        },
        270 => Affine {
            a: 0.0,
            b: -1.0,
            c: 1.0,
            d: 0.0,
            e: 0.0,
            f: geometry.width,
        },
        _ => Affine::IDENTITY,
    };

    let (content_width, content_height) = if degrees == 90 || degrees == 270 {
        (geometry.height, geometry.width)
    } else {
        (geometry.width, geometry.height)
    };

    let factor = match rule.scale {
        ScaleMode::Fit => (box_width / content_width).min(box_height / content_height),
        ScaleMode::Shrink => (box_width / content_width)
            .min(box_height / content_height)
            .min(1.0),
        ScaleMode::Actual => 1.0,
        ScaleMode::Percent(percent) => {
            if !percent.is_finite() || percent <= 0.0 {
                return Err(AppError::PrintPdf(format!(
                    "第 {page} 页的缩放百分比无效：{percent}"
                )));
            }
            percent / 100.0
        }
    };
    if !factor.is_finite() || factor <= 0.0 {
        return Err(AppError::PrintPdf(format!("第 {page} 页的缩放比例无效")));
    }

    let offset_x = margin + (box_width - content_width * factor) / 2.0;
    let offset_y = margin + (box_height - content_height * factor) / 2.0;
    let place = Affine {
        a: factor,
        b: 0.0,
        c: 0.0,
        d: factor,
        e: offset_x,
        f: offset_y,
    };
    let matrix = normalize_matrix(geometry)
        .then(content_rotate)
        .then(place);

    Ok(PageLayout {
        width: paper_width,
        height: paper_height,
        matrix,
    })
}

fn target_page_size(page: u32, rule: &PageRule, geometry: &PageGeometry) -> Result<(f32, f32)> {
    let source_width = geometry.width;
    let source_height = geometry.height;
    match &rule.paper {
        PaperSize::Auto => match rule.orientation {
            Orientation::Auto => Ok((source_width, source_height)),
            Orientation::Portrait => Ok((source_width.min(source_height), source_width.max(source_height))),
            Orientation::Landscape => Ok((source_width.max(source_height), source_width.min(source_height))),
        },
        PaperSize::Custom {
            width_mm,
            height_mm,
        } => {
            if !width_mm.is_finite()
                || !height_mm.is_finite()
                || *width_mm <= 0.0
                || *height_mm <= 0.0
            {
                return Err(AppError::PrintPdf(format!(
                    "第 {page} 页的自定义纸张尺寸无效"
                )));
            }
            let width = width_mm * MM_TO_PT;
            let height = height_mm * MM_TO_PT;
            match rule.orientation {
                Orientation::Auto => Ok((width, height)),
                Orientation::Portrait => Ok((width.min(height), width.max(height))),
                Orientation::Landscape => Ok((width.max(height), width.min(height))),
            }
        }
        standard => {
            let (width, height) = match standard {
                PaperSize::A4 => (210.0 * MM_TO_PT, 297.0 * MM_TO_PT),
                PaperSize::Letter => (8.5 * 72.0, 11.0 * 72.0),
                PaperSize::A3 => (297.0 * MM_TO_PT, 420.0 * MM_TO_PT),
                PaperSize::Auto | PaperSize::Custom { .. } => unreachable!(),
            };
            let (short, long) = (width.min(height), width.max(height));
            match rule.orientation {
                Orientation::Auto => {
                    if source_width > source_height {
                        Ok((long, short))
                    } else {
                        Ok((short, long))
                    }
                }
                Orientation::Portrait => Ok((short, long)),
                Orientation::Landscape => Ok((long, short)),
            }
        }
    }
}

fn apply_layout(document: &mut LoDocument, page_id: ObjectId, layout: &PageLayout) -> Result<()> {
    let existing_contents = {
        let page = document.get_object(page_id)?.as_dict()?;
        page.get(b"Contents").ok().cloned()
    };
    let mut contents = Vec::new();
    if let Some(object) = existing_contents {
        match object {
            Object::Null => {}
            Object::Reference(id) => match document.get_object(id) {
                Ok(Object::Array(items)) => contents.extend(items.iter().cloned()),
                _ => contents.push(Object::Reference(id)),
            },
            Object::Array(items) => contents.extend(items),
            _ => {}
        }
    }

    let prefix = format!(
        "q\n{} {} {} {} {} {} cm\n",
        format_number(layout.matrix.a),
        format_number(layout.matrix.b),
        format_number(layout.matrix.c),
        format_number(layout.matrix.d),
        format_number(layout.matrix.e),
        format_number(layout.matrix.f),
    );
    let prefix_id = document.add_object(Object::Stream(Stream::new(
        Dictionary::new(),
        prefix.into_bytes(),
    )));
    let suffix_id = document.add_object(Object::Stream(Stream::new(
        Dictionary::new(),
        b"\nQ\n".to_vec(),
    )));
    let mut new_contents = vec![Object::Reference(prefix_id)];
    new_contents.extend(contents);
    new_contents.push(Object::Reference(suffix_id));

    let media_box = vec![
        Object::Real(0.0),
        Object::Real(0.0),
        Object::Real(layout.width),
        Object::Real(layout.height),
    ];
    let page = document.get_object_mut(page_id)?.as_dict_mut()?;
    page.set("MediaBox", media_box.clone());
    page.set("CropBox", media_box);
    page.set("Rotate", 0);
    page.set("Contents", new_contents);
    page.remove(b"Annots");
    page.remove(b"TrimBox");
    page.remove(b"BleedBox");
    page.remove(b"ArtBox");
    page.remove(b"UserUnit");
    Ok(())
}

fn format_number(value: f32) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    if rounded == 0.0 {
        return "0".to_string();
    }
    let mut text = format!("{rounded:.4}");
    while text.contains('.') && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}
