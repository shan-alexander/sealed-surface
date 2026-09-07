//! Scroll helpers, clamp, and column resize — writes PNGs under `examples/renders/`.
//!
//! ```text
//! cargo run --example scroll_resize
//! ```

use std::fs;
use std::path::PathBuf;

use sealed_surface::{
    CellValue, Column, FrameRequest, Grid, LicenseLens, Row, Surface, SurfaceMode, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    for i in 0..40u32 {
        rows.push(Row::new(
            i,
            vec![
                CellValue::text(format!("SKU-{i:03}")),
                CellValue::float(10.0 + f64::from(i), 2),
                CellValue::int(i64::from(i) * 3),
            ],
        ));
    }
    let grid = Grid::try_new(
        vec![
            Column::new(0, "sku"),
            Column::new(1, "price"),
            Column::new(2, "qty"),
        ],
        rows,
    )?;

    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let metrics = surface.metrics(&grid);
    let dir = renders_dir();
    fs::create_dir_all(&dir)?;

    let window = Viewport::window(420, 140);
    let frames = [
        ("scroll_y0.png", window.clamp_to(&metrics), None),
        ("scroll_y90.png", window.scroll_by(0, 90, &metrics), None),
        (
            "scroll_clamped.png",
            window.scroll_by(0, 9_999, &metrics),
            None,
        ),
        (
            "resize_sku200.png",
            window,
            Some(metrics.resize_column(0, 200)),
        ),
    ];

    for (name, vp, widths) in frames {
        let mut req = FrameRequest::full(vp);
        if let Some(w) = widths {
            req = req.column_widths(w);
        }
        let frame = surface.render(&grid, &req)?;
        let path = dir.join(name);
        fs::write(&path, &frame.png)?;
        println!(
            "{name}: origin_y={} visible {}..{} bytes={} -> {}",
            vp.origin_y,
            frame.visible_row_start,
            frame.visible_row_end,
            frame.png.len(),
            path.display()
        );
    }
    Ok(())
}

fn renders_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/renders")
}
