//! Regression: chart / treemap numbers from 1e16 up stay short and correct.

use sealed_surface::{
    Appearance, FrameRequest, LicenseLens, Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode,
    TreeLayout, TreeNode, Viewport,
};

fn series(pts: &[(f64, f64)]) -> SeriesLayout {
    let points = pts.iter().map(|&(x, y)| SeriesPoint::new(x, y)).collect();
    SeriesLayout::try_new(vec![Series::new(0, "s", points)]).expect("series")
}

fn copyable_series_values(pts: &[(f64, f64)], scatter: bool) -> Vec<String> {
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let request = FrameRequest::full(Viewport::window(480, 220));
    let layout = series(pts);
    let frame = if scatter {
        surface.render_scatter(&layout, &request)
    } else {
        surface.render_series(&layout, &request)
    }
    .expect("render");
    frame.viewed.debug_values()
}

#[test]
fn copyable_series_writes_large_values_in_scientific_notation() {
    let pts = [
        (0.0, 4e29),
        (1.0, -4e29),
        (2.0, 1e16),
        (3.0, 1e120),
        // Just below the switch: unchanged 16-digit text.
        (4.0, 9_999_999_999_999_998.0),
        (5.0, 1_500_000_000_000_000.0),
    ];
    for scatter in [false, true] {
        let values = copyable_series_values(&pts, scatter);
        for want in ["4e29", "-4e29", "1e16", "1e120"] {
            assert!(
                values.iter().any(|v| v == want),
                "scatter {scatter}: missing {want}: {values:?}"
            );
        }
        for want in ["9999999999999998", "1500000000000000"] {
            assert!(
                values.iter().any(|v| v == want),
                "scatter {scatter}: missing {want}: {values:?}"
            );
        }
        assert!(
            values.iter().all(|v| !v.contains("39999999999999996")),
            "scatter {scatter}: {values:?}"
        );
    }
}

#[test]
fn copyable_tree_writes_large_leaf_values_in_scientific_notation() {
    let layout = TreeLayout::try_new(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::leaf(1, "alpha", 4e29),
            TreeNode::leaf(2, "beta", 2.5e16),
            TreeNode::leaf(3, "gamma", 9_999_999_999_999_998.0),
        ],
    ))
    .expect("tree");
    let surface = Surface::new(SurfaceMode::Copyable, LicenseLens::open());
    let frame = surface
        .render_tree(&layout, &FrameRequest::full(Viewport::window(400, 240)))
        .expect("render");
    let values = frame.viewed.debug_values();
    for want in ["4e29", "2.5e16", "9999999999999998"] {
        assert!(
            values.iter().any(|v| v == want),
            "missing {want}: {values:?}"
        );
    }
}

/// Render through the public API and report a panic instead of unwinding.
fn renders_without_panic(pts: &[(f64, f64)], nice: bool, scatter: bool) -> bool {
    let layout = series(pts);
    let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let mut look = Appearance::default();
    look.chart.nice_ticks = nice;
    surface.set_appearance(look);
    let request = FrameRequest::full(Viewport::window(640, 240));
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if scatter {
            surface.render_scatter(&layout, &request)
        } else {
            surface.render_series(&layout, &request)
        }
    }))
    .is_ok_and(|r| r.is_ok())
}

#[test]
fn axes_whose_nice_ticks_collapse_still_render() {
    let a: f64 = 1e16;
    let b = f64::from_bits(a.to_bits() + 1);
    // One f64 apart at 1e16: the nice step is below the f64 spacing, so
    // every nice tick lands on 1e16.
    let cases: [&[(f64, f64)]; 3] = [
        &[(0.0, a), (1.0, b)],
        &[(a, 0.0), (b, 1.0)],
        &[(0.0, f64::MAX), (1.0, f64::MAX)],
    ];
    for pts in cases {
        for nice in [true, false] {
            for scatter in [false, true] {
                assert!(
                    renders_without_panic(pts, nice, scatter),
                    "{pts:?} nice {nice} scatter {scatter} failed to render"
                );
            }
        }
    }
}
