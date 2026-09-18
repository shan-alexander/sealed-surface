//! Load-bearing host-projection contract.

use sealed_surface::{
    AccessTier, CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Series,
    SeriesLayout, SeriesPoint, Surface, SurfaceMode, TreeLayout, TreeNode, Viewport,
};

fn fixture_grid() -> Grid {
    Grid::try_new(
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
    )
    .expect("grid")
}

const SECRETS: &[&str] = &[
    "ACME-SKU-1",
    "ACME-SKU-2",
    "SECRET-ROW",
    "49.00",
    "19.50",
    "999.00",
];

fn assert_png(bytes: &[u8]) {
    assert!(bytes.len() > 16, "png too small");
    assert_eq!(
        &bytes[..8],
        &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
    );
}

#[test]
fn sealed_host_omits_fixture_values() {
    let grid = fixture_grid();
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("render");
    assert_png(&frame.png);
    let audit = frame.host.audit_text();
    for secret in SECRETS {
        assert!(
            !audit.contains(secret),
            "sealed host leaked {secret:?} in {audit:?}"
        );
    }
    assert!(frame.host.clipboard.is_none());
}

#[test]
fn copyable_host_includes_values() {
    let grid = fixture_grid();
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("ACME-SKU-1"));
    assert!(audit.contains("49.00"));
    assert!(audit.contains("SECRET-ROW"));
}

#[test]
fn mode_toggle_changes_host_not_widget() {
    let grid = fixture_grid();
    let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let sealed = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("sealed");
    surface.set_mode(SurfaceMode::Copyable);
    let copyable = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("copyable");
    assert!(sealed.host.clipboard.is_none());
    assert!(copyable.host.audit_text().contains("49.00"));
    assert_eq!(sealed.png.len() > 8, copyable.png.len() > 8);
}

#[test]
fn trial_lens_drops_unlicensed_scalars() {
    let grid = fixture_grid();
    let lens = LicenseLens::from_tier(AccessTier::Trial);
    let viewed = lens.apply(&grid);
    let values = viewed.debug_values();
    assert!(values.iter().any(|v| v == "ACME-SKU-1"));
    assert!(values.iter().any(|v| v == "ACME-SKU-2"));
    assert!(!values.iter().any(|v| v == "SECRET-ROW"));
    assert!(!values.iter().any(|v| v == "999.00"));
}

#[test]
fn public_lens_redacts_all_rows() {
    let grid = fixture_grid();
    let viewed = LicenseLens::from_tier(AccessTier::Public).apply(&grid);
    assert!(viewed.debug_values().is_empty());
}

#[test]
fn render_applies_lens_so_host_cannot_forget() {
    let grid = fixture_grid();
    let surface = Surface::new(
        SurfaceMode::Copyable,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let frame = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("ACME-SKU-1"));
    assert!(!audit.contains("SECRET-ROW"));
    assert!(!frame
        .viewed
        .debug_values()
        .iter()
        .any(|v| v == "SECRET-ROW"));
}

#[test]
fn sealed_tooltip_is_png_not_host_text() {
    let grid = fixture_grid();
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let m = surface.metrics(&grid);
    let mut req = FrameRequest::full(Viewport::default());
    req.pointer = Some(Pointer {
        x: m.pad + 12,
        y: m.pad + m.header_height + m.row_height / 2,
    });
    let frame = surface.render(&grid, &req).expect("render");
    assert!(
        frame.host.audit_text().is_empty(),
        "tooltip must not write host text: {:?}",
        frame.host.audit_text()
    );
    let tip = frame.tooltip_png.expect("tooltip png");
    assert_png(&tip);
}

#[test]
fn hit_map_returns_ids_not_values() {
    let grid = fixture_grid();
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = surface
        .render(&grid, &FrameRequest::full(Viewport::default()))
        .expect("render");
    let m = surface.metrics(&grid);
    let hit = frame
        .hits
        .at(m.pad + 12, m.pad + m.header_height + m.row_height / 2)
        .expect("hit");
    assert_eq!(hit.col_index, 0);
    assert_eq!(hit.row_index, Some(0));
}

#[test]
fn sealed_scatter_omits_sample_values() {
    let layout = SeriesLayout::try_new(vec![Series::new(
        0,
        "px",
        vec![
            SeriesPoint::new(0.0, 12.37),
            SeriesPoint::new(1.0, 49.37),
            SeriesPoint::new(2.0, 88.12),
        ],
    )])
    .expect("series");
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let req = FrameRequest::full(Viewport::window(480, 220)).pointer(Pointer::new(200, 80));
    let frame = surface.render_scatter(&layout, &req).expect("render");
    assert_png(&frame.png);
    let audit = frame.host.audit_text();
    for secret in ["12.37", "49.37", "88.12"] {
        assert!(
            !audit.contains(secret),
            "sealed scatter leaked {secret:?} in {audit:?}"
        );
    }
    assert!(frame.host.clipboard.is_none());
    let tip = frame.tooltip_png.expect("tooltip");
    assert_png(&tip);
}

#[test]
fn copyable_scatter_tsv_has_values() {
    let layout = SeriesLayout::try_new(vec![Series::new(
        0,
        "px",
        vec![SeriesPoint::new(0.0, 49.37)],
    )])
    .expect("series");
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_scatter(&layout, &FrameRequest::full(Viewport::window(320, 180)))
        .expect("render");
    assert!(frame.host.audit_text().contains("49.37"));
}

fn fixture_tree() -> TreeLayout {
    TreeLayout::try_new(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::leaf(1, "alpha", 12.37),
            TreeNode::leaf(2, "beta", 49.37),
            TreeNode::leaf(3, "gamma", 88.12),
        ],
    ))
    .expect("tree")
}

#[test]
fn sealed_tree_omits_leaf_values() {
    let layout = fixture_tree();
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let req = FrameRequest::full(Viewport::window(480, 240)).pointer(Pointer::new(40, 40));
    let frame = surface.render_tree(&layout, &req).expect("render");
    assert_png(&frame.png);
    let audit = frame.host.audit_text();
    for secret in ["12.37", "49.37", "88.12"] {
        assert!(
            !audit.contains(secret),
            "sealed treemap leaked {secret:?} in {audit:?}"
        );
    }
    assert!(frame.host.clipboard.is_none());
}

#[test]
fn copyable_tree_tsv_has_values() {
    let layout = fixture_tree();
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_tree(&layout, &FrameRequest::full(Viewport::window(320, 180)))
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("49.37"), "{audit:?}");
    assert!(audit.contains("beta"), "{audit:?}");
}

#[test]
fn trial_lens_drops_tree_leaves() {
    let layout = fixture_tree();
    let surface = Surface::new(
        SurfaceMode::Copyable,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let frame = surface
        .render_tree(&layout, &FrameRequest::full(Viewport::window(320, 180)))
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("12.37"), "{audit:?}");
    assert!(audit.contains("49.37"), "{audit:?}");
    assert!(
        !audit.contains("88.12"),
        "trial treemap kept unlicensed leaf: {audit:?}"
    );
    assert_eq!(frame.viewed.rows.len(), 2);
}

#[test]
fn sealed_series_omits_tick_and_sample_values() {
    let layout = SeriesLayout::try_new(vec![Series::new(
        0,
        "px",
        vec![
            SeriesPoint::new(0.0, 12.37),
            SeriesPoint::new(1.0, 49.37),
            SeriesPoint::new(2.0, 88.12),
        ],
    )])
    .expect("series");
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let req = FrameRequest::full(Viewport::window(480, 220)).pointer(Pointer::new(200, 80));
    let frame = surface.render_series(&layout, &req).expect("render");
    assert_png(&frame.png);
    let audit = frame.host.audit_text();
    for secret in ["12.37", "49.37", "88.12"] {
        assert!(
            !audit.contains(secret),
            "sealed series leaked {secret:?} in {audit:?}"
        );
    }
    assert!(frame.host.clipboard.is_none());
    let tip = frame.tooltip_png.expect("tooltip");
    assert_png(&tip);
}

#[test]
fn copyable_series_tsv_has_values() {
    let layout = SeriesLayout::try_new(vec![Series::new(
        0,
        "px",
        vec![SeriesPoint::new(0.0, 49.37)],
    )])
    .expect("series");
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_series(&layout, &FrameRequest::full(Viewport::window(320, 180)))
        .expect("render");
    assert!(frame.host.audit_text().contains("49.37"));
}
