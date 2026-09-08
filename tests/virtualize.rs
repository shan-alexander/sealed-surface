//! Viewport clip, sticky header, metrics, column override.

use sealed_surface::{
    Appearance, CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface,
    SurfaceMode, TypeScale, Viewport, MAX_PIXMAP_AXIS,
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

fn rh(surface: &Surface, grid: &Grid) -> u32 {
    surface.metrics(grid).row_height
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
    let m = surface.metrics(&grid);
    let px = m.pad + 20;
    let py = m.pad + m.header_height + m.row_height / 2;
    req.pointer = Some(Pointer { x: px, y: py });
    let top = surface.render(&grid, &req).expect("top");
    let hit0 = top.hits.at(px, py).expect("hit0");
    assert_eq!(hit0.row_index, Some(0));

    req.viewport.origin_y = m.row_height * 10;
    let scrolled = surface.render(&grid, &req).expect("scrolled");
    let hit_s = scrolled.hits.at(px, py).expect("hit scrolled");
    assert_eq!(hit_s.row_index, Some(10));
    assert!(scrolled.visible_row_start >= 9);
}

#[test]
fn sticky_header_stays_hittable_after_scroll() {
    let grid = tall_grid(80);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let mut req = FrameRequest::full(Viewport {
        origin_x: 0,
        origin_y: rh(&surface, &grid) * 20,
        width: 400,
        height: 140,
    });
    let m = surface.metrics(&grid);
    req.pointer = Some(Pointer {
        x: m.pad + 24,
        y: m.pad + m.header_height / 2,
    });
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
    req.viewport.origin_y = rh(&surface, &grid) * 8;
    let b = surface.render(&grid, &req).expect("b");
    assert_eq!(a.content_width, b.content_width);
}

#[test]
fn scroll_by_and_resize_column() {
    let grid = tall_grid(40);
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let m = surface.metrics(&grid);
    let vp = Viewport::window(240, 80).scroll_by(0, (m.row_height * 5) as i32, &m);
    assert_eq!(vp.origin_y, m.row_height * 5);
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
        origin_y: rh(&surface, &grid),
        width: 400,
        height: 100,
    });
    let m = surface.metrics(&grid);
    req.pointer = Some(Pointer {
        x: m.pad + 20,
        y: m.pad + m.header_height + m.row_height / 2,
    });
    let frame = surface.render(&grid, &req).expect("render");
    assert!(!frame.host.audit_text().contains("ROW-"));
    assert!(frame.tooltip_png.is_some());
}

#[test]
fn compact_matches_0_2_row_height() {
    let grid = tall_grid(4);
    let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    surface.set_appearance(Appearance::compact());
    let m = surface.metrics(&grid);
    assert_eq!(m.row_height, 18);
    assert_eq!(m.header_height, 20);
    assert_eq!(m.pad, 8);
    assert_eq!(TypeScale::compact().advance(), 6);
}

#[test]
fn default_type_scale_is_compact_not_large() {
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    assert_eq!(surface.appearance().type_scale, TypeScale::Compact);
    assert_eq!(Appearance::default().type_scale, TypeScale::Compact);
    assert_eq!(Appearance::large().type_scale, TypeScale::Large);
    assert_eq!(Appearance::xlarge().type_scale, TypeScale::XLarge);
    let m = surface.metrics(&tall_grid(2));
    assert_eq!(m.row_height, 18);
    assert_eq!(Appearance::large().type_scale.row_height(), 28);
}
