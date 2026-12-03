use std::path::Path;

use pdf_to_image::render::pdfium_library_candidates_for;
use pdfium_render::prelude::Pdfium;

#[test]
fn prefers_executable_directory_for_platform_pdfium_library() {
    let candidates = pdfium_library_candidates_for(Path::new("C:/tools/pdf-to-image.exe"));
    let library_name = Pdfium::pdfium_platform_library_name();

    assert_eq!(candidates[0], Path::new("C:/tools").join(&library_name));
    assert_eq!(
        candidates[1],
        Pdfium::pdfium_platform_library_name_at_path("./")
    );
}
