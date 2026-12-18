use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::ImageFormat;
use rayon::prelude::*;

use crate::grid::compose_grid_with_progress;
use crate::progress::{PageProgress, ProgressEvent, ProgressSink};
use crate::render::render_pdf_with_progress;
use crate::{AppError, Result};

#[derive(Debug, Clone)]
pub struct Pdf2ImageOptions {
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub mode: Mode,
    pub columns: usize,
    pub dpi: f64,
    pub threads: ThreadCount,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Grid,
    Pages,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThreadCount {
    Auto,
    Fixed(usize),
}

impl ThreadCount {
    pub fn resolve(&self) -> usize {
        match self {
            ThreadCount::Auto => std::thread::available_parallelism()
                .map(|parallelism| parallelism.get())
                .unwrap_or(1)
                .clamp(1, 8),
            ThreadCount::Fixed(count) => (*count).max(1),
        }
    }
}

pub fn run_with_progress(args: Pdf2ImageOptions, progress: &dyn ProgressSink) -> Result<()> {
    validate_input(&args.input)?;
    validate_options(&args)?;

    let output_dir = resolve_output_dir(&args.input, args.output.as_deref())?;
    ensure_output_dir(&output_dir)?;

    let stem = input_stem(&args.input)?;
    let threads = args.threads.resolve();
    let rendered_pages = render_pdf_with_progress(&args.input, args.dpi, threads, progress)?;

    match args.mode {
        Mode::Pages => write_pages(&output_dir, &rendered_pages, threads, progress)?,
        Mode::Grid => write_grid(&output_dir, stem, &rendered_pages, args.columns, progress)?,
    }

    Ok(())
}

fn validate_input(input: &Path) -> Result<()> {
    if !input.exists() {
        return Err(AppError::InputNotFound(input.to_path_buf()));
    }
    if !input.is_file() {
        return Err(AppError::InputNotAFile(input.to_path_buf()));
    }
    Ok(())
}

fn validate_options(args: &Pdf2ImageOptions) -> Result<()> {
    if args.dpi <= 0.0 {
        return Err(AppError::InvalidDpi(args.dpi));
    }
    if args.columns == 0 {
        return Err(AppError::InvalidColumns);
    }
    Ok(())
}

fn resolve_output_dir(input: &Path, output: Option<&Path>) -> Result<PathBuf> {
    if let Some(output) = output {
        return Ok(output.to_path_buf());
    }

    let stem = input_stem(input)?;
    let parent = input
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(parent.join(format!("{stem}-images")))
}

fn ensure_output_dir(output_dir: &Path) -> Result<()> {
    if output_dir.exists() && !output_dir.is_dir() {
        return Err(AppError::OutputPathNotDirectory(output_dir.to_path_buf()));
    }
    std::fs::create_dir_all(output_dir)?;
    Ok(())
}

fn input_stem(input: &Path) -> Result<&str> {
    input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| AppError::InvalidInputStem(input.to_path_buf()))
}

fn write_pages(
    output_dir: &Path,
    rendered_pages: &[crate::render::RenderedPage],
    threads: usize,
    progress: &dyn ProgressSink,
) -> Result<()> {
    let total_pages = rendered_pages.len();
    progress.on_event(ProgressEvent::PageWriteStarted { total_pages });

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads.max(1))
        .build()?;
    let completed_pages = AtomicUsize::new(0);

    let results = pool.install(|| {
        rendered_pages
            .par_iter()
            .map(|page| {
                let path = output_dir.join(format!("page-{:04}.png", page.index + 1));
                page.image.save_with_format(path, ImageFormat::Png)?;
                let written = completed_pages.fetch_add(1, Ordering::SeqCst) + 1;
                progress.on_event(ProgressEvent::PageWritten(PageProgress {
                    completed_items: written,
                    total_items: total_pages,
                }));
                Ok::<(), AppError>(())
            })
            .collect::<Vec<_>>()
    });

    for result in results {
        result?;
    }

    progress.on_event(ProgressEvent::PageWriteFinished);
    Ok(())
}

fn write_grid(
    output_dir: &Path,
    stem: &str,
    rendered_pages: &[crate::render::RenderedPage],
    columns: usize,
    progress: &dyn ProgressSink,
) -> Result<()> {
    let total_pages = rendered_pages.len();
    progress.on_event(ProgressEvent::GridComposeStarted { total_pages });
    let grid = compose_grid_with_progress(rendered_pages, columns, |page_progress| {
        progress.on_event(ProgressEvent::GridComposed(page_progress));
    })?;
    progress.on_event(ProgressEvent::GridComposeFinished);

    let output_path = output_dir.join(format!("{stem}-grid.png"));
    progress.on_event(ProgressEvent::GridWriteStarted);
    grid.save_with_format(output_path, ImageFormat::Png)?;
    progress.on_event(ProgressEvent::GridWriteFinished);
    Ok(())
}
