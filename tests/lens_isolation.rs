//! What the lens hides must not change a frame.
//!
//! Each test renders two inputs that differ only in data the lens hides and
//! compares the whole [`Frame`]: PNG, tooltip, hit boxes, host strings, viewed
//! grid and content size. A leak through a column width, an axis range, a tile
//! area or a tooltip size fails here, not only a leak of readable text.

use sealed_surface::{
    AccessTier, CellValue, ClipboardPayload, Column, ColumnId, Frame, FrameRequest, Grid,
    LicenseLens, Pointer, Row, Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode, TreeLayout,
    TreeNode, Viewport,
};

/// Every field of the frame, private hit boxes included.
fn all_of(frame: &Frame) -> String {
    format!("{frame:?}")
}

/// No pointer, then a grid of pointers over the whole window.
fn requests() -> Vec<FrameRequest> {
    let base = FrameRequest::full(Viewport::window(360, 200)).caption("catalog");
    let mut out = vec![base.clone()];
    for y in (4..200).step_by(40) {
        for x in (4..360).step_by(60) {
            out.push(base.clone().pointer(Pointer::new(x, y)));
        }
    }
    out
}

/// Frames of `a` and `b` are equal under `lens`, and differ under an open lens.
fn assert_hidden<T>(
    lens: &LicenseLens,
    a: &T,
    b: &T,
    render: impl Fn(&Surface, &T, &FrameRequest) -> Frame,
) {
    for mode in [SurfaceMode::Sealed, SurfaceMode::Copyable] {
        let surface = Surface::new(mode, lens.clone());
        for req in requests() {
            assert!(
                all_of(&render(&surface, a, &req)) == all_of(&render(&surface, b, &req)),
                "hidden data changed a {mode:?} frame, pointer {:?}, lens {lens:?}",
                req.pointer
            );
        }
        let open = Surface::new(mode, LicenseLens::open());
        let req = &requests()[0];
        assert!(
            render(&open, a, req).png != render(&open, b, req).png,
            "the inputs must differ when nothing is hidden"
        );
    }
}

fn grid(rows: [(&str, f64, i64); 3]) -> Grid {
    Grid::try_new(
        vec![
            Column::new(0, "sku"),
            Column::new(1, "price"),
            Column::new(2, "qty"),
        ],
        rows.iter()
            .enumerate()
            .map(|(i, (sku, price, qty))| {
                Row::new(
                    i as u32,
                    vec![
                        CellValue::text(*sku),
                        CellValue::float(*price, 2),
                        CellValue::int(*qty),
                    ],
                )
            })
            .collect(),
    )
    .expect("grid")
}

fn render_table(surface: &Surface, grid: &Grid, req: &FrameRequest) -> Frame {
    surface.render(grid, req).expect("table")
}

#[test]
fn hidden_table_rows_do_not_change_the_frame() {
    let a = grid([("A-1", 49.0, 12), ("A-2", 19.5, 3), ("B", 1.0, 1)]);
    let b = grid([
        ("A-1", 49.0, 12),
        ("A-2", 19.5, 3),
        ("A-MUCH-LONGER-SKU", 9_999_999.0, 1_000_000),
    ]);
    let lens = LicenseLens::from_tier(AccessTier::Trial);
    assert_hidden(&lens, &a, &b, render_table);

    let surface = Surface::new(SurfaceMode::Sealed, lens);
    assert_eq!(surface.metrics(&a), surface.metrics(&b));
}

#[test]
fn public_tier_hides_every_table_cell() {
    let a = grid([("A", 1.0, 1), ("B", 2.0, 2), ("C", 3.0, 3)]);
    let b = grid([
        ("A-MUCH-LONGER-SKU", 9_999_999.0, -1),
        ("", f64::NAN, i64::MIN),
        ("C", 3.0, 3),
    ]);
    let lens = LicenseLens::from_tier(AccessTier::Public);
    assert_hidden(&lens, &a, &b, render_table);
}

#[test]
fn hidden_columns_do_not_change_the_frame() {
    let a = grid([("A-1", 49.0, 12), ("A-2", 19.5, 3), ("B", 1.0, 1)]);
    let b = grid([
        ("A-1", 9_999_999.0, 12),
        ("A-2", -0.25, 3),
        ("B", 88_888.0, 1),
    ]);
    let lens = LicenseLens::open().with_allowed_columns(vec![ColumnId(0), ColumnId(2)]);
    assert_hidden(&lens, &a, &b, render_table);
}

#[test]
fn hidden_columns_are_blank_in_the_tsv() {
    let g = grid([("A-1", 49.0, 12), ("A-2", 19.5, 3), ("B", 1.0, 1)]);
    let lens = LicenseLens::from_tier(AccessTier::Trial)
        .with_allowed_columns(vec![ColumnId(0), ColumnId(2)]);
    let frame = Surface::new(SurfaceMode::Copyable, lens)
        .render(&g, &FrameRequest::full(Viewport::default()))
        .expect("table");
    assert_eq!(
        frame.host.clipboard,
        Some(ClipboardPayload::Tsv(
            "sku\tprice\tqty\nA-1\t\t12\nA-2\t\t3\n\t\t\n".into()
        ))
    );
}

fn series(hidden: &[(f64, f64)]) -> SeriesLayout {
    let points = |shift: f64| {
        [(0.0, 12.37), (1.0, 49.37)]
            .iter()
            .chain(hidden)
            .map(|(x, y)| SeriesPoint::new(*x, y + shift))
            .collect()
    };
    SeriesLayout::try_new(vec![
        Series::new(0, "bid", points(0.0)),
        Series::new(1, "ask", points(3.0)),
    ])
    .expect("series")
}

#[test]
fn hidden_samples_do_not_change_the_frame() {
    let lens = LicenseLens::from_tier(AccessTier::Trial);
    let a = series(&[(2.0, 88.12)]);
    // More samples, wider ranges on both axes, and a gap.
    let b = series(&[(500.0, -4_000.0), (501.0, f64::NAN), (900.0, 77_777.0)]);
    assert_hidden(&lens, &a, &b, |s, l, r| {
        s.render_series(l, r).expect("series")
    });
    assert_hidden(&lens, &a, &b, |s, l, r| {
        s.render_scatter(l, r).expect("scatter")
    });
}

#[test]
fn trial_tier_keeps_two_samples_in_viewed_and_tsv() {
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
    let surface = Surface::new(
        SurfaceMode::Copyable,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let req = FrameRequest::full(Viewport::window(360, 200));
    for frame in [
        surface.render_series(&layout, &req).expect("series"),
        surface.render_scatter(&layout, &req).expect("scatter"),
    ] {
        assert_eq!(
            frame.viewed.debug_values(),
            ["px", "0", "12.37", "px", "1", "49.37"]
        );
        assert_eq!(
            frame.host.clipboard,
            Some(ClipboardPayload::Tsv(
                "series\tx\ty\npx\t0\t12.37\npx\t1\t49.37\n".into()
            ))
        );
    }
}

fn tree(hidden: Vec<TreeNode>) -> TreeLayout {
    let mut children = vec![TreeNode::branch(
        1,
        "open",
        vec![
            TreeNode::leaf(2, "alpha", 12.37),
            TreeNode::leaf(3, "beta", 49.37),
        ],
    )];
    children.extend(hidden);
    TreeLayout::try_new(TreeNode::branch(0, "catalog", children)).expect("tree")
}

#[test]
fn hidden_leaves_do_not_change_the_frame() {
    let a = tree(vec![TreeNode::leaf(4, "gamma", 88.12)]);
    // A larger total, and a hidden branch with its own name.
    let b = tree(vec![
        TreeNode::leaf(4, "gamma", 7_777.0),
        TreeNode::branch(5, "secret group", vec![TreeNode::leaf(6, "delta", 500.0)]),
    ]);
    let lens = LicenseLens::from_tier(AccessTier::Trial);
    assert_hidden(&lens, &a, &b, |s, l, r| s.render_tree(l, r).expect("tree"));
}
