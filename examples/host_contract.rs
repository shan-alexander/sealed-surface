//! Host contract cookbook (std only).
//!
//! The crate paints. The **host** is the other half of the moat. This example
//! is the legal shape of a sealed page — not a web framework.
//!
//! Allowed DOM (and nothing else for the data):
//!
//! ```html
//! <div class="sealed-host" data-token="…" data-mode="sealed">
//!   <img class="surface" alt="" src="/surface/{token}.png" />
//!   <img class="tooltip" alt="" hidden />
//! </div>
//! ```
//!
//! HTTP:
//! - `GET /surface/{id}.png` → `Content-Type: image/png` (`frame.png`)
//! - `GET /surface/{id}/tooltip.png?x=&y=` → `image/png` or 204
//! - `GET /surface/{id}/clipboard.tsv` → **403** when sealed; TSV only if Copyable
//!
//! Pointer JS may compute `(x, y)` from the mouse. It may **not** parse tooltip
//! bodies as text. No `aria-label` of cell values. No JSON `{ "value": "49.00" }`.
//!
//! Scroll: call `Surface::metrics`, put `content_*` on a scrollbar, send the next
//! `Viewport { origin_x, origin_y, width, height }` and re-render.
//!
//! ```text
//! cargo run -p sealed-surface --example host_contract
//! ```

use std::fs;

use sealed_surface::{
    CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface, SurfaceMode,
    Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rows = Vec::new();
    for i in 0..80u32 {
        rows.push(Row::new(
            i,
            vec![
                CellValue::text(format!("ACME-SKU-{i}")),
                CellValue::float(10.0 + f64::from(i), 2),
            ],
        ));
    }
    let grid = Grid::try_new(vec![Column::new(0, "sku"), Column::new(1, "price")], rows)?;

    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let metrics = surface.metrics(&grid);

    // Host scrollbar: window 480×160, content from metrics.
    let window = Viewport {
        origin_x: 0,
        origin_y: 0,
        width: 480,
        height: 160,
    };
    println!(
        "host scrollbar: content {}x{} window {}x{} max_origin_y={}",
        metrics.content_width,
        metrics.content_height,
        window.width,
        window.height,
        metrics.content_height.saturating_sub(window.height)
    );

    let dir = std::env::temp_dir().join("sealed-surface-examples");
    fs::create_dir_all(&dir)?;

    for (name, origin_y) in [("y0", 0u32), ("y180", 180), ("y360", 360)] {
        let mut req = FrameRequest::full(Viewport {
            origin_x: 0,
            origin_y,
            width: window.width,
            height: window.height,
        });
        req.pointer = Some(Pointer { x: 24, y: 40 });
        let frame = surface.render(&grid, &req)?;
        let path = dir.join(format!("host_{name}.png"));
        fs::write(&path, &frame.png)?;
        assert!(
            frame.host.audit_text().is_empty(),
            "sealed host leaked: {:?}",
            frame.host.audit_text()
        );
        println!(
            "{name}: rows {}..{} png={} tooltip={} file={}",
            frame.visible_row_start,
            frame.visible_row_end,
            frame.png.len(),
            frame.tooltip_png.as_ref().map_or(0, Vec::len),
            path.display()
        );
    }

    println!("forbidden: interpolating cell values, tooltip JSON, CSS blur over live rows");
    println!("allowed:   <img alt=\"\"> + tooltip PNG + metrics-driven origin");
    Ok(())
}
