//! Regression: chart / treemap numbers below 0.005 must not collapse to "0".

use sealed_surface::{
    FrameRequest, LicenseLens, Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode, TreeLayout,
    TreeNode, Viewport,
};

fn small_series() -> SeriesLayout {
    SeriesLayout::try_new(vec![Series::new(
        0,
        "rate",
        vec![
            SeriesPoint::new(0.0, 0.0012),
            SeriesPoint::new(1.0, 0.0034),
            SeriesPoint::new(2.0, 0.0045),
        ],
    )])
    .expect("series")
}

#[test]
fn copyable_series_tsv_keeps_small_values() {
    let layout = small_series();
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_series(&layout, &FrameRequest::full(Viewport::window(480, 220)))
        .expect("render");
    let audit = frame.host.audit_text();
    for v in ["0.0012", "0.0034", "0.0045"] {
        assert!(audit.contains(v), "series TSV lost {v}: {audit:?}");
    }
    let values = frame.viewed.debug_values();
    assert!(values.iter().any(|v| v == "0.0034"), "{values:?}");
}

#[test]
fn copyable_scatter_tsv_keeps_small_values() {
    let layout = small_series();
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_scatter(&layout, &FrameRequest::full(Viewport::window(480, 220)))
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("0.0012"), "{audit:?}");
}

#[test]
fn copyable_tree_tsv_keeps_small_leaf_values() {
    let layout = TreeLayout::try_new(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::leaf(1, "alpha", 0.0025),
            TreeNode::leaf(2, "beta", 0.0035),
        ],
    ))
    .expect("tree");
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_tree(&layout, &FrameRequest::full(Viewport::window(400, 240)))
        .expect("render");
    let audit = frame.host.audit_text();
    assert!(audit.contains("0.0025"), "{audit:?}");
    assert!(audit.contains("0.0035"), "{audit:?}");
}

#[test]
fn sealed_small_series_still_omits_values() {
    let layout = small_series();
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = surface
        .render_series(&layout, &FrameRequest::full(Viewport::window(480, 220)))
        .expect("render");
    let audit = frame.host.audit_text();
    for v in ["0.0012", "0.0034", "0.0045"] {
        assert!(!audit.contains(v), "sealed series leaked {v}: {audit:?}");
    }
    assert!(frame.host.clipboard.is_none());
}
