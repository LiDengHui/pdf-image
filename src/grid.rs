use image::{Rgba, RgbaImage, imageops};

use crate::error::{AppError, Result};
use crate::progress::PageProgress;
use crate::render::RenderedPage;

const MAX_GRID_PIXELS: u64 = 100_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLayout {
    pub columns: usize,
    pub rows: usize,
    pub cell_width: u32,
    pub cell_height: u32,
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub placements: Vec<Placement>,
}

pub fn compute_layout(page_sizes: &[(u32, u32)], columns: usize) -> Result<GridLayout> {
    if columns == 0 {
        return Err(AppError::InvalidColumns);
    }
    if page_sizes.is_empty() {
        return Err(AppError::EmptyDocument);
    }

    let cell_width = page_sizes
        .iter()
        .map(|(width, _)| *width)
        .max()
        .ok_or(AppError::EmptyDocument)?;
    let cell_height = page_sizes
        .iter()
        .map(|(_, height)| *height)
        .max()
        .ok_or(AppError::EmptyDocument)?;
    let rows = page_sizes.len().div_ceil(columns);
    let canvas_width = cell_width
        .checked_mul(columns as u32)
        .ok_or(AppError::GridTooLarge {
            width: u32::MAX,
            height: u32::MAX,
            pixels: u64::MAX,
        })?;
    let canvas_height = cell_height
        .checked_mul(rows as u32)
        .ok_or(AppError::GridTooLarge {
            width: u32::MAX,
            height: u32::MAX,
            pixels: u64::MAX,
        })?;

    let placements = page_sizes
        .iter()
        .enumerate()
        .map(|(index, (page_width, page_height))| {
            let row = index / columns;
            let column = index % columns;
            let x = column as u32 * cell_width + (cell_width - *page_width) / 2;
            let y = row as u32 * cell_height + (cell_height - *page_height) / 2;
            Placement { x, y }
        })
        .collect();

    Ok(GridLayout {
        columns,
        rows,
        cell_width,
        cell_height,
        canvas_width,
        canvas_height,
        placements,
    })
}

pub fn compose_grid(pages: &[RenderedPage], columns: usize) -> Result<RgbaImage> {
    compose_grid_with_progress(pages, columns, |_| {})
}

pub fn compose_grid_with_progress<F>(
    pages: &[RenderedPage],
    columns: usize,
    mut on_page_composed: F,
) -> Result<RgbaImage>
where
    F: FnMut(PageProgress),
{
    let page_sizes = pages
        .iter()
        .map(|page| (page.image.width(), page.image.height()))
        .collect::<Vec<_>>();
    let layout = compute_layout(&page_sizes, columns)?;
    let pixels = u64::from(layout.canvas_width) * u64::from(layout.canvas_height);
    if pixels > MAX_GRID_PIXELS {
        return Err(AppError::GridTooLarge {
            width: layout.canvas_width,
            height: layout.canvas_height,
            pixels,
        });
    }

    let mut canvas = RgbaImage::from_pixel(
        layout.canvas_width,
        layout.canvas_height,
        Rgba([255, 255, 255, 255]),
    );

    let total_pages = pages.len();
    for (index, (page, placement)) in pages.iter().zip(layout.placements.iter()).enumerate() {
        imageops::overlay(
            &mut canvas,
            &page.image,
            i64::from(placement.x),
            i64::from(placement.y),
        );
        on_page_composed(PageProgress {
            completed_items: index + 1,
            total_items: total_pages,
        });
    }

    Ok(canvas)
}
