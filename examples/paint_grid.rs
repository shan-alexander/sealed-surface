//! Paint a sealed grid to PNG files. No HTTP, no DOM.
//!
//! ```text
//! cargo run -p sealed-surface --example paint_grid
//! ```

use std::fs;
use std::path::PathBuf;

use sealed_surface::{
    AccessTier, CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface,
    SurfaceMode, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let grid = Grid::try_new(
        vec![
            Column::new(0, "sku"),
            Column::new(1, "price"),
            Column::new(2, "qty"),
        ],
        vec![
            Row::new(
                0,
                vec![
                    CellValue::text("ACME-SKU-1"),
                    CellValue::float(49.00, 2),
                    CellValue::int(12),
                ],
            ),
            Row::new(
                1,
                vec![
                    CellValue::text("ACME-SKU-2"),
                    CellValue::float(19.50, 2),
                    CellValue::int(3),
                ],
            ),
            Row::new(
                2,
                vec![
                    CellValue::text("SECRET-ROW"),
                    CellValue::float(999.00, 2),
                    CellValue::int(1),
                ],
            ),
        ],
    )?;

    let mut surface = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let metrics = surface.metrics(&grid);
    let mut req = FrameRequest::full(Viewport {
        origin_x: 0,
        origin_y: 0,
        width: metrics.content_width.clamp(320, 960),
        height: metrics.content_height.clamp(120, 360),
    });
    req.pointer = Some(Pointer { x: 24, y: 36 });

    let frame = surface.render(&grid, &req)?;
    let dir = example_out_dir();
    fs::create_dir_all(&dir)?;
    let frame_path = dir.join("frame.png");
    fs::write(&frame_path, &frame.png)?;
    if let Some(tip) = &frame.tooltip_png {
        fs::write(dir.join("tooltip.png"), tip)?;
    }
    let renders = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/renders");
    fs::create_dir_all(&renders)?;
    fs::write(renders.join("readme_table.png"), &frame.png)?;
    if let Some(tip) = &frame.tooltip_png {
        fs::write(renders.join("readme_tooltip.png"), tip)?;
    }

    println!("mode={:?} lens=trial", surface.mode());
    println!(
        "content={}x{} visible_rows={}..{} png_bytes={}",
        frame.content_width,
        frame.content_height,
        frame.visible_row_start,
        frame.visible_row_end,
        frame.png.len()
    );
    println!(
        "host audit (must not contain prices): {:?}",
        frame.host.audit_text()
    );
    println!("wrote {}", frame_path.display());

    surface.set_mode(SurfaceMode::Copyable);
    let copyable = surface.render(&grid, &req)?;
    println!("copyable TSV:\n{}", copyable.host.audit_text());

    write_readme_shots(&renders)?;
    Ok(())
}

fn write_readme_shots(renders: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    for i in 0..8u32 {
        rows.push(Row::new(
            i,
            vec![
                CellValue::text(format!("SKU-{i:03}")),
                CellValue::float(12.0 + f64::from(i) * 2.15, 2),
                CellValue::int(i64::from(i) * 4 + 3),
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
    let m = surface.metrics(&grid);
    let frame = surface.render(
        &grid,
        &FrameRequest::full(Viewport::window(m.content_width.max(320), 200)),
    )?;
    fs::write(renders.join("readme_table.png"), &frame.png)?;
    Ok(())
}

fn example_out_dir() -> PathBuf {
    std::env::temp_dir().join("sealed-surface-examples")
}
