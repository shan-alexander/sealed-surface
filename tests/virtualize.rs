//! Viewport clip, sticky header, metrics, column override.

use sealed_surface::{
    CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface, SurfaceMode,
    Viewport, MAX_PIXMAP_AXIS,
};

fn tall_grid(n: u32) -> Grid {
    let mut rows = Vec::with_capacity(n as usize);
    for i in 0..n {
        rows.push(Row::new(
            i,
            vec![
                CellValue::text(format!("ROW-{i:04}")),
                CellValue::int(i64::from(i)),
            ],
        ));
    }
    Grid::try_new(vec![Column::new(0, "sku"), Column::new(1, "n")], rows).expect("grid")
}

#[test]
fn pixmap_is_the_window_not_the_table() {
    let grid = tall_grid(400);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = surface
        .render(
            &grid,
            &FrameRequest::full(Viewport {
                origin_x: 0,
                origin_y: 0,
                width: 320,
                height: 120,
            }),
        )
        .expect("render");
    assert!(frame.content_height > 120, "{}", frame.content_height);
    assert!(frame.content_width > 0);
    // PNG is a window; a 400-row table must not emit a 400-row pixmap.
    assert!(
        frame.visible_row_end < 400,
        "visible {}..{}",
        frame.visible_row_start,
        frame.visible_row_end
    );
    assert!(frame.hits.len() < 400 * 2);
}

#[test]
fn huge_viewport_does_not_allocate_max_axis_square() {
    let grid = tall_grid(3);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = surface
        .render(
            &grid,
            &FrameRequest::full(Viewport {
                origin_x: 0,
                origin_y: 0,
                width: MAX_PIXMAP_AXIS,
                height: MAX_PIXMAP_AXIS,
            }),
        )
        .expect("render");
    assert!(frame.content_height < 200);
    assert!(frame.png.len() < 200_000, "png {}", frame.png.len());
}

#[test]
fn scroll_changes_which_row_is_hit() {
    let grid = tall_grid(80);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let vp0 = Viewport {
        origin_x: 0,
        origin_y: 0,
        width: 400,
        height: 140,
    };
    let mut req = FrameRequest::full(vp0);
    req.pointer = Some(Pointer { x: 20, y: 36 });
    let top = surface.render(&grid, &req).expect("top");
    let hit0 = top.hits.at(20, 36).expect("hit0");
    assert_eq!(hit0.row_index, Some(0));

    req.viewport.origin_y = 18 * 10;
    let scrolled = surface.render(&grid, &req).expect("scrolled");
    let hit_s = scrolled.hits.at(20, 36).expect("hit scrolled");
    assert_eq!(hit_s.row_index, Some(10));
    assert!(scrolled.visible_row_start >= 9);
}

#[test]
fn sticky_header_stays_hittable_after_scroll() {
    let grid = tall_grid(80);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let mut req = FrameRequest::full(Viewport {
        origin_x: 0,
        origin_y: 18 * 20,
        width: 400,
        height: 140,
    });
    req.pointer = Some(Pointer { x: 24, y: 12 });
    let frame = surface.render(&grid, &req).expect("render");
    let hit = frame.hits.at(24, 12).expect("header");
    assert_eq!(hit.kind, sealed_surface::HitKind::Header);
    assert_eq!(hit.row_index, None);
}

#[test]
fn offscreen_rows_are_absent_from_hitmap() {
    let grid = tall_grid(50);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = surface
        .render(
            &grid,
            &FrameRequest::full(Viewport {
                origin_x: 0,
                origin_y: 0,
                width: 400,
                height: 80,
            }),
        )
        .expect("render");
    let mut saw_high = false;
    // Probe a dense vertical strip; row 40 cannot be on an 80px window.
    for y in 0..80 {
        if let Some(h) = frame.hits.at(20, y) {
            if h.row_index.is_some_and(|ri| ri >= 40) {
                saw_high = true;
            }
        }
    }
    assert!(!saw_high);
}

#[test]
fn column_override_is_stable_across_scroll() {
    let grid = tall_grid(30);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let mut req = FrameRequest::full(Viewport {
        origin_x: 0,
        origin_y: 0,
        width: 500,
        height: 100,
    });
    req.column_widths = Some(vec![120, 80]);
    let a = surface.render(&grid, &req).expect("a");
    req.viewport.origin_y = 18 * 8;
    let b = surface.render(&grid, &req).expect("b");
    assert_eq!(a.content_width, b.content_width);
}

#[test]
fn scroll_by_and_resize_column() {
    let grid = tall_grid(40);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let m = surface.metrics(&grid);
    let vp = Viewport::window(240, 80).scroll_by(0, 18 * 5, &m);
    assert_eq!(vp.origin_y, 18 * 5);
    let over = Viewport::window(240, 80).scroll_by(0, 1_000_000, &m);
    assert_eq!(over.origin_y, m.max_origin_y());
    let resized = m.with_resized_column(0, 200);
    assert_eq!(resized.col_widths[0], 200);
    assert!(resized.content_width > m.content_width);
}

#[test]
fn clamp_to_limits_origin() {
    let grid = tall_grid(12);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let m = surface.metrics(&grid);
    let vp = Viewport::window(200, 80)
        .scrolled(u32::MAX, u32::MAX)
        .clamp_to(&m);
    assert!(vp.origin_x <= m.max_origin_x());
    assert!(vp.origin_y <= m.max_origin_y());
}

#[test]
fn metrics_match_frame_content_size() {
    let grid = tall_grid(12);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let m = surface.metrics(&grid);
    let frame = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("render");
    assert_eq!(m.content_width, frame.content_width);
    assert_eq!(m.content_height, frame.content_height);
    assert_eq!(m.row_count, 12);
    assert_eq!(m.col_count, 2);
}

#[test]
fn copyable_tsv_is_the_window() {
    let grid = tall_grid(40);
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render(
            &grid,
            &FrameRequest::full(Viewport {
                origin_x: 0,
                origin_y: 0,
                width: 400,
                height: 80,
            }),
        )
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("ROW-0000"));
    assert!(!audit.contains("ROW-0039"), "{audit}");
}

#[test]
fn sealed_scroll_still_omits_values() {
    let grid = tall_grid(20);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let mut req = FrameRequest::full(Viewport {
        origin_x: 0,
        origin_y: 18,
        width: 400,
        height: 100,
    });
    req.pointer = Some(Pointer { x: 20, y: 40 });
    let frame = surface.render(&grid, &req).expect("render");
    assert!(!frame.host.audit_text().contains("ROW-"));
    assert!(frame.tooltip_png.is_some());
}
