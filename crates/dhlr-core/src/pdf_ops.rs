use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lopdf::{Document as LoDocument, Object, ObjectId};

use crate::print::{PageRef, build_document_from_page_refs};
use crate::progress::ProgressSink;
use crate::{AppError, Result};

#[derive(Debug, Clone)]
pub enum PdfOperation {
    Merge {
        inputs: Vec<PathBuf>,
        output: PathBuf,
    },
    Split {
        input: PathBuf,
        output: PathBuf,
        pages: Option<String>,
    },
}

pub fn run_with_progress(operation: PdfOperation, _progress: &dyn ProgressSink) -> Result<()> {
    match operation {
        PdfOperation::Merge { inputs, output } => run_merge(inputs, output),
        PdfOperation::Split {
            input,
            output,
            pages,
        } => run_split(input, output, pages),
    }
}

fn run_merge(inputs: Vec<PathBuf>, output: PathBuf) -> Result<()> {
    if inputs.is_empty() {
        return Err(AppError::InvalidPdfMergeInputCount);
    }

    let inputs = inputs
        .iter()
        .map(|path| validate_pdf_input(path.as_path()))
        .collect::<Result<Vec<_>>>()?;
    validate_merge_output_path(&output)?;
    ensure_output_parent_for_file(&output)?;

    let mut merged = merge_pdfs(&inputs)?;
    if merged.get_pages().is_empty() {
        return Err(AppError::EmptyDocument);
    }
    merged.save(&output)?;
    Ok(())
}

fn run_split(input: PathBuf, output: PathBuf, pages: Option<String>) -> Result<()> {
    let input = validate_pdf_input(input.as_path())?;
    ensure_output_dir(&output)?;

    let mut source = crate::pdf_load::load_pdf_document(&input)?;
    let page_count = source.get_pages().len() as u32;
    if page_count == 0 {
        return Err(AppError::EmptyDocument);
    }
    source.renumber_objects_with(1);

    let split_points = normalized_split_markers(pages.as_deref(), page_count)?;
    let ranges = split_ranges(page_count, &split_points);
    let stem = input
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::InvalidInputStem(input.clone()))?;

    for (index, (start, end)) in ranges.iter().enumerate() {
        let order = (*start..=*end)
            .map(|page| PageRef { doc: 0, page })
            .collect::<Vec<_>>();
        let mut part_document =
            build_document_from_page_refs(std::slice::from_ref(&source), &order)?;

        let output_file = output.join(format!("{stem}-part-{part:04}.pdf", part = index + 1));
        part_document.save(output_file)?;
    }

    Ok(())
}

fn validate_pdf_input(path: &Path) -> Result<PathBuf> {
    let is_pdf = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));

    if !path.exists() || !path.is_file() || !is_pdf {
        return Err(AppError::UnsupportedPdfInput(path.to_path_buf()));
    }

    Ok(path.to_path_buf())
}

fn validate_merge_output_path(output: &Path) -> Result<()> {
    let is_pdf = output
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if !is_pdf {
        return Err(AppError::InvalidPdfMergeOutput(output.to_path_buf()));
    }
    Ok(())
}

fn ensure_output_parent_for_file(output: &Path) -> Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn ensure_output_dir(output_dir: &Path) -> Result<()> {
    if output_dir.exists() && !output_dir.is_dir() {
        return Err(AppError::OutputPathNotDirectory(output_dir.to_path_buf()));
    }
    std::fs::create_dir_all(output_dir)?;
    Ok(())
}

fn normalized_split_markers(raw: Option<&str>, page_count: u32) -> Result<Vec<u32>> {
    if page_count <= 1 {
        return Ok(Vec::new());
    }

    let mut markers = if let Some(raw) = raw {
        let mut parsed = Vec::new();
        for token in raw.split(',') {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            let marker = token
                .parse::<u32>()
                .map_err(|_| AppError::InvalidSplitPageMarkerFormat(token.to_string()))?;
            if marker < 1 {
                return Err(AppError::InvalidSplitPageMarker);
            }
            parsed.push(marker);
        }
        parsed
    } else {
        (1..page_count).collect::<Vec<_>>()
    };

    markers.sort_unstable();
    markers.dedup();
    markers.retain(|marker| *marker < page_count);
    Ok(markers)
}

fn split_ranges(page_count: u32, split_points: &[u32]) -> Vec<(u32, u32)> {
    let mut ranges = Vec::new();
    let mut start = 1;

    for point in split_points {
        if *point < start {
            continue;
        }
        ranges.push((start, *point));
        start = point + 1;
    }

    if start <= page_count {
        ranges.push((start, page_count));
    }

    ranges
}

fn merge_pdfs(inputs: &[PathBuf]) -> Result<LoDocument> {
    let mut max_id = 1;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut first_info_object: Option<Object> = None;

    for path in inputs {
        let mut document = crate::pdf_load::load_pdf_document(path)?;
        document.renumber_objects_with(max_id);
        max_id = document.max_id + 1;

        if first_info_object.is_none() {
            first_info_object = document.trailer.get(b"Info").ok().cloned();
        }

        for page_id in document.get_pages().into_values() {
            documents_pages.insert(page_id, document.get_object(page_id)?.to_owned());
        }
        documents_objects.extend(document.objects);
    }

    let mut merged = LoDocument::with_version("1.5");
    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                if catalog_object.is_none() {
                    catalog_object = Some((object_id, object));
                }
            }
            b"Pages" => {
                if let Ok(dictionary) = object.as_dict() {
                    let mut merged_dictionary = dictionary.clone();
                    if let Some((_, existing_pages_object)) = pages_object.as_ref()
                        && let Ok(existing_dictionary) = existing_pages_object.as_dict()
                    {
                        merged_dictionary.extend(existing_dictionary);
                    }

                    let pages_id = pages_object
                        .as_ref()
                        .map(|(existing_id, _)| *existing_id)
                        .unwrap_or(object_id);
                    pages_object = Some((pages_id, Object::Dictionary(merged_dictionary)));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(object_id, object);
            }
        }
    }

    let (catalog_id, catalog_object) =
        catalog_object.ok_or_else(|| AppError::PrintPdf("Catalog root not found".to_string()))?;
    let (pages_id, pages_object) =
        pages_object.ok_or_else(|| AppError::PrintPdf("Pages root not found".to_string()))?;

    for (object_id, object) in &documents_pages {
        if let Ok(dictionary) = object.as_dict() {
            let mut page = dictionary.clone();
            page.set("Parent", pages_id);
            merged.objects.insert(*object_id, Object::Dictionary(page));
        }
    }

    if let Ok(dictionary) = pages_object.as_dict() {
        let mut pages = dictionary.clone();
        pages.set("Count", documents_pages.len() as u32);
        pages.set(
            "Kids",
            documents_pages
                .keys()
                .map(|object_id| Object::Reference(*object_id))
                .collect::<Vec<_>>(),
        );
        merged.objects.insert(pages_id, Object::Dictionary(pages));
    }

    if let Ok(dictionary) = catalog_object.as_dict() {
        let mut catalog = dictionary.clone();
        catalog.set("Pages", pages_id);
        catalog.remove(b"Outlines");
        merged
            .objects
            .insert(catalog_id, Object::Dictionary(catalog));
    }

    merged.trailer.set("Root", catalog_id);
    if let Some(info) = first_info_object {
        merged.trailer.set("Info", info);
    }

    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.adjust_zero_pages();
    merged.compress();

    Ok(merged)
}
