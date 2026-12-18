//! image2pdf / image_ops 共用的图片文件工具。

use std::fs;
use std::path::{Path, PathBuf};

/// 项目支持读取的图片扩展名（小写）。
pub const SUPPORTED_IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            SUPPORTED_IMAGE_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
        .unwrap_or(false)
}

/// 目录下（不递归）所有受支持的图片文件，按文件名排序。
pub fn images_in_directory(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut images = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_supported_image(path))
        .collect::<Vec<_>>();

    images.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    Ok(images)
}

/// 输出文件存在父目录时确保它已创建。
pub fn ensure_output_parent(output: &Path) -> std::io::Result<()> {
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_extensions_are_case_insensitive() {
        assert!(is_supported_image(Path::new("a.png")));
        assert!(is_supported_image(Path::new("a.JPG")));
        assert!(is_supported_image(Path::new("a.jpeg")));
        assert!(!is_supported_image(Path::new("a.pdf")));
        assert!(!is_supported_image(Path::new("a")));
    }

    #[test]
    fn directory_listing_keeps_only_images_in_name_order() {
        let temp = tempfile::tempdir().expect("temp dir");
        for name in ["b.png", "a.jpg", "note.txt", "c.jpeg"] {
            std::fs::write(temp.path().join(name), b"x").expect("fixture");
        }

        let names = images_in_directory(temp.path())
            .expect("listing")
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().to_string())
            .collect::<Vec<_>>();

        assert_eq!(names, vec!["a.jpg", "b.png", "c.jpeg"]);
    }
}
