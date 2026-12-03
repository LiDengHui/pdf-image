use pdf_to_image::grid::compute_layout;

#[test]
fn single_column_stacks_pages_vertically() {
    let layout = compute_layout(&[(100, 200), (80, 150), (120, 180)], 1).expect("layout");

    assert_eq!(layout.columns, 1);
    assert_eq!(layout.rows, 3);
    assert_eq!(layout.cell_width, 120);
    assert_eq!(layout.cell_height, 200);
    assert_eq!(layout.canvas_width, 120);
    assert_eq!(layout.canvas_height, 600);
    assert_eq!(layout.placements[0].x, 10);
    assert_eq!(layout.placements[1].x, 20);
    assert_eq!(layout.placements[1].y, 225);
}

#[test]
fn multiple_columns_wrap_pages_into_rows() {
    let layout = compute_layout(&[(120, 200), (120, 200), (120, 200)], 2).expect("layout");

    assert_eq!(layout.columns, 2);
    assert_eq!(layout.rows, 2);
    assert_eq!(layout.canvas_width, 240);
    assert_eq!(layout.canvas_height, 400);
    assert_eq!(layout.placements[2].x, 0);
    assert_eq!(layout.placements[2].y, 200);
}
