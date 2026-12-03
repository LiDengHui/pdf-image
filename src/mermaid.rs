use std::path::{Path, PathBuf};

pub fn preprocess_mermaid(markdown: &str, work_dir: &Path, name_prefix: &str) -> String {
    let mut result = String::with_capacity(markdown.len());
    let mut lines = markdown.lines().peekable();
    let mut diagram_index = 0usize;

    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("```") {
            result.push_str(line);
            result.push('\n');
            continue;
        }
        let info = trimmed.trim_start_matches('`').trim();
        if !info.eq_ignore_ascii_case("mermaid") {
            result.push_str(line);
            result.push('\n');
            continue;
        }

        let mut block = String::new();
        let mut closed = false;
        for block_line in lines.by_ref() {
            if block_line.trim_start().starts_with("```") {
                closed = true;
                break;
            }
            block.push_str(block_line);
            block.push('\n');
        }
        if !closed {
            result.push_str(line);
            result.push('\n');
            result.push_str(&block);
            break;
        }

        match render_mermaid_png(&block, work_dir, name_prefix, diagram_index) {
            Some(png_path) => {
                let path = png_path.to_string_lossy().replace('\\', "/");
                result.push_str(&format!("![mermaid diagram](<{path}>)\n"));
                diagram_index += 1;
            }
            None => {
                eprintln!(
                    "warning: skipping mermaid diagram {} (could not be rendered); keeping the source block",
                    diagram_index + 1
                );
                result.push_str(line);
                result.push('\n');
                result.push_str(&block);
                result.push_str("```\n");
            }
        }
    }

    result
}

fn render_mermaid_png(
    source: &str,
    work_dir: &Path,
    name_prefix: &str,
    index: usize,
) -> Option<PathBuf> {
    let svg = mermaid_to_svg(source)?;

    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&svg, &options).ok()?;

    let scale = 2.0f32;
    let size = tree.size().to_int_size().scale_by(scale)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    let png_path = work_dir.join(format!("{name_prefix}-mermaid-{index}.png"));
    pixmap.save_png(&png_path).ok()?;
    Some(png_path)
}

fn mermaid_to_svg(source: &str) -> Option<String> {
    let theme = rusty_mermaid::Theme::light();
    if let Ok(svg) = rusty_mermaid::to_svg(source, &theme) {
        return Some(svg);
    }
    rusty_mermaid::to_svg(&source.replace(';', "\n"), &theme).ok()
}
