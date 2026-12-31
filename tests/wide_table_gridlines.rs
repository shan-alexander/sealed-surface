//! Regression: host column widths that add up to more than `u32::MAX` used to
//! panic in debug builds when the table grid lines were painted.

use sealed_surface::{
    CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface, SurfaceMode,
    Viewport,
};

fn grid(values: [i64; 3]) -> Grid {
    Grid::try_new(
        vec![
            Column::new(0, "sku"),
            Column::new(1, "price"),
            Column::new(2, "qty"),
        ],
        vec![
            Row::new(0, values.iter().map(|&v| CellValue::int(v)).collect()),
            Row::new(1, values.iter().map(|&v| CellValue::int(v)).collect()),
        ],
    )
    .unwrap()
}

#[test]
fn render_accepts_host_widths_whose_sum_exceeds_u32() {
    let g = grid([1, 49, 3]);
    for mode in [SurfaceMode::Sealed, SurfaceMode::Copyable] {
        let surface = Surface::new(mode, LicenseLens::open());
        let resized = surface
            .metrics(&g)
            .with_resized_column(0, u32::MAX)
            .with_resized_column(1, u32::MAX);
        assert_eq!(resized.content_width, u32::MAX);
        for widths in [
            vec![1 << 31, 1 << 31, 16],
            vec![1 << 31, (1 << 31) - 1, 8],
            vec![8, u32::MAX, u32::MAX],
            resized.col_widths.clone(),
        ] {
            for (ox, oy) in [(0, 0), (100, 0), (1 << 31, 9), (u32::MAX, u32::MAX)] {
                let request = FrameRequest::full(Viewport::window(200, 100).scrolled(ox, oy))
                    .column_widths(widths.clone())
                    .pointer(Pointer::new(20, 40));
                let frame = surface.render(&g, &request).unwrap();
                assert_eq!(frame.content_width, u32::MAX);
                assert!(frame.png.starts_with(b"\x89PNG"));
                if mode == SurfaceMode::Sealed {
                    assert!(frame.host.clipboard.is_none());
                    assert!(frame.host.audit_text().is_empty());
                }
            }
        }
    }
}
