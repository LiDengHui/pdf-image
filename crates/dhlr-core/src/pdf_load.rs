use std::path::Path;

use lopdf::Document as LoDocument;

use crate::Result;

/// 读取供编辑 / 排版使用的 PDF。
/// lopdf 对非标准 xref 表或 trailer 会严格失败（例如 justpdf 生成的 PDF 报 InvalidTrailer）；
/// 这类文件交给 pdfium 重新序列化成规范结构后再用 lopdf 读取。
/// 只在首次解析失败时触发，正常文件没有额外开销。
pub(crate) fn load_pdf_document(path: &Path) -> Result<LoDocument> {
    match LoDocument::load(path) {
        Ok(document) => Ok(document),
        Err(error) => {
            let Some(normalized) = normalize_via_pdfium(path) else {
                return Err(error.into());
            };
            LoDocument::load_mem(&normalized).map_err(|_| error.into())
        }
    }
}

fn normalize_via_pdfium(path: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let pdfium = crate::render::bind_pdfium_public().ok()?;
    let document = pdfium.load_pdf_from_byte_vec(bytes, None).ok()?;
    document.save_to_bytes().ok()
}
