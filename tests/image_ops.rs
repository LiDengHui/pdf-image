use std::fs;
use std::path::{Path, PathBuf};

use image::{ImageBuffer, Rgba};
use pdf_to_image::progress::NoopProgressSink;
use pdf_to_image::{Cli, Command, CropType, ImageArgs, run_with_progress};
use tempfile::tempdir;

#[test]
fn merge_images_vertically_preserves_order_and_dimensions() {
    let temp = tempdir().expect("temp dir");
    let top = create_fixture_image(temp.path(), "top.png", 10, 20, [255, 0, 0, 255]);
    let bottom = create_fixture_image(temp.path(), "bottom.png", 20, 30, [0, 255, 0, 255]);
    let output = temp.path().join("merged.png");

    run_with_progress(
        Cli {
            command: Command::Image(ImageArgs {
                merge: true,
                crop: false,
                inputs: vec![top, bottom],
                output: output.clone(),
                crop_type: None,
                x: None,
                y: None,
                w: None,
                h: None,
            }),
        },
        &NoopProgressSink,
    )
    .expect("merge succeeds");

    let merged = image::open(output)
        .expect("merged image readable")
        .to_rgba8();
    assert_eq!(merged.width(), 20);
    assert_eq!(merged.height(), 50);
    assert_eq!(merged.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(merged.get_pixel(0, 25).0, [0, 255, 0, 255]);
    assert_eq!(merged.get_pixel(15, 10).0, [0, 0, 0, 0]);
}

#[test]
fn merge_directory_input_sorts_by_filename() {
    let temp = tempdir().expect("temp dir");
    let image_dir = temp.path().join("images");
    fs::create_dir_all(&image_dir).expect("image dir created");
    create_fixture_image(&image_dir, "b.png", 10, 10, [255, 0, 0, 255]);
    create_fixture_image(&image_dir, "a.png", 10, 10, [0, 255, 0, 255]);
    create_fixture_image(&image_dir, "c.png", 10, 10, [0, 0, 255, 255]);
    let output = temp.path().join("merged-dir.png");

    run_with_progress(
        Cli {
            command: Command::Image(ImageArgs {
                merge: true,
                crop: false,
                inputs: vec![image_dir],
                output: output.clone(),
                crop_type: None,
                x: None,
                y: None,
                w: None,
                h: None,
            }),
        },
        &NoopProgressSink,
    )
    .expect("merge directory succeeds");

    let merged = image::open(output)
        .expect("merged image readable")
        .to_rgba8();
    assert_eq!(merged.width(), 10);
    assert_eq!(merged.height(), 30);
    assert_eq!(merged.get_pixel(0, 0).0, [0, 255, 0, 255]); // a.png
    assert_eq!(merged.get_pixel(0, 10).0, [255, 0, 0, 255]); // b.png
    assert_eq!(merged.get_pixel(0, 20).0, [0, 0, 255, 255]); // c.png
}

#[test]
fn merge_rejects_mixed_directory_and_file_inputs() {
    let temp = tempdir().expect("temp dir");
    let image_dir = temp.path().join("images");
    fs::create_dir_all(&image_dir).expect("image dir created");
    let file = create_fixture_image(temp.path(), "single.png", 10, 10, [255, 0, 0, 255]);
    let output = temp.path().join("merged.png");

    let error = run_with_progress(
        Cli {
            command: Command::Image(ImageArgs {
                merge: true,
                crop: false,
                inputs: vec![image_dir, file],
                output,
                crop_type: None,
                x: None,
                y: None,
                w: None,
                h: None,
            }),
        },
        &NoopProgressSink,
    )
    .expect_err("mixed inputs should fail");

    assert_eq!(
        error.to_string(),
        "image merge inputs must be either one directory or one or more image files"
    );
}

#[test]
fn crop_rect_uses_xywh_bounds() {
    let temp = tempdir().expect("temp dir");
    let input = create_coordinate_fixture_image(temp.path(), "source.png", 80, 90);
    let output = temp.path().join("cropped-rect.png");

    run_with_progress(
        Cli {
            command: Command::Image(ImageArgs {
                merge: false,
                crop: true,
                inputs: vec![input],
                output: output.clone(),
                crop_type: Some(CropType::Rect),
                x: Some(10),
                y: Some(20),
                w: Some(30),
                h: Some(40),
            }),
        },
        &NoopProgressSink,
    )
    .expect("crop succeeds");

    let cropped = image::open(output)
        .expect("cropped image readable")
        .to_rgba8();
    assert_eq!(cropped.width(), 30);
    assert_eq!(cropped.height(), 40);
    assert_eq!(cropped.get_pixel(0, 0).0, [10, 20, 0, 255]);
    assert_eq!(cropped.get_pixel(29, 39).0, [39, 59, 0, 255]);
}

#[test]
fn crop_circle_masks_corners() {
    let temp = tempdir().expect("temp dir");
    let input = create_fixture_image(temp.path(), "source.png", 60, 60, [30, 40, 50, 255]);
    let output = temp.path().join("cropped-circle.png");

    run_with_progress(
        Cli {
            command: Command::Image(ImageArgs {
                merge: false,
                crop: true,
                inputs: vec![input],
                output: output.clone(),
                crop_type: Some(CropType::Circle),
                x: Some(10),
                y: Some(10),
                w: Some(40),
                h: Some(40),
            }),
        },
        &NoopProgressSink,
    )
    .expect("circle crop succeeds");

    let cropped = image::open(output)
        .expect("cropped image readable")
        .to_rgba8();
    assert_eq!(cropped.get_pixel(0, 0).0[3], 0);
    assert_eq!(cropped.get_pixel(39, 0).0[3], 0);
    assert_eq!(cropped.get_pixel(20, 20).0, [30, 40, 50, 255]);
}

fn create_fixture_image(
    root: &Path,
    name: &str,
    width: u32,
    height: u32,
    rgba: [u8; 4],
) -> PathBuf {
    let path = root.join(name);
    let image = ImageBuffer::from_pixel(width, height, Rgba(rgba));
    image.save(&path).expect("image fixture written");
    path
}

fn create_coordinate_fixture_image(root: &Path, name: &str, width: u32, height: u32) -> PathBuf {
    let path = root.join(name);
    let mut image = ImageBuffer::from_pixel(width, height, Rgba([0, 0, 0, 255]));

    for y in 0..height {
        for x in 0..width {
            image.put_pixel(x, y, Rgba([x as u8, y as u8, 0, 255]));
        }
    }

    image.save(&path).expect("coordinate image fixture written");
    path
}
