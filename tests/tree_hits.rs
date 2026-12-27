//! Treemap hits must point at the row of the leaf under the pointer.

use std::collections::BTreeMap;

use sealed_surface::{
    CellValue, Frame, FrameRequest, LicenseLens, Surface, SurfaceMode, TreeLayout, TreeNode,
    Viewport,
};

const W: u32 = 320;
const H: u32 = 200;

fn render(root: TreeNode) -> Frame {
    let layout = TreeLayout::try_new(root).expect("tree");
    Surface::new(SurfaceMode::Sealed, LicenseLens::open())
        .render_tree(&layout, &FrameRequest::full(Viewport::window(W, H)))
        .expect("render")
}

/// Hit every pixel. Returns the painted leaves as node id -> name of the row the hit points at.
fn hit_rows(frame: &Frame) -> BTreeMap<u32, String> {
    let mut seen = BTreeMap::new();
    for y in 0..H {
        for x in 0..W {
            let Some(hit) = frame.hits.at(x, y) else {
                continue;
            };
            let Some(ri) = hit.row_index else {
                continue;
            };
            let row = &frame.viewed.rows[ri as usize];
            assert_eq!(hit.row, row.id, "row id and row index disagree");
            let CellValue::Text(name) = &row.cells[0] else {
                panic!("leaf row {ri} has no name");
            };
            seen.insert(hit.col.0, name.clone());
        }
    }
    seen
}

fn named(pairs: &[(u32, &str)]) -> BTreeMap<u32, String> {
    pairs.iter().map(|(i, n)| (*i, (*n).to_owned())).collect()
}

#[test]
fn leaves_without_area_do_not_shift_later_hits() {
    // Zero, negative and missing masses get no rectangle but keep their row.
    let frame = render(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::leaf(1, "zero", 0.0),
            TreeNode::leaf(2, "alpha", 30.0),
            TreeNode::leaf(3, "negative", -4.0),
            TreeNode::leaf(4, "missing", f64::NAN),
            TreeNode::leaf(5, "beta", 20.0),
        ],
    ));
    assert_eq!(frame.viewed.rows.len(), 5);
    assert_eq!(hit_rows(&frame), named(&[(2, "alpha"), (5, "beta")]));
}

#[test]
fn a_leaf_too_small_to_paint_does_not_shift_later_hits() {
    let frame = render(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::leaf(1, "alpha", 1000.0),
            TreeNode::leaf(2, "speck", 0.000_1),
            TreeNode::leaf(3, "beta", 1000.0),
        ],
    ));
    assert_eq!(hit_rows(&frame), named(&[(1, "alpha"), (3, "beta")]));
}

#[test]
fn branches_that_paint_no_leaves_do_not_shift_later_hits() {
    let frame = render(TreeNode::branch(
        0,
        "catalog",
        vec![
            // No mass at all: the branch gets no rectangle.
            TreeNode::branch(
                1,
                "empty",
                vec![TreeNode::leaf(2, "e1", 0.0), TreeNode::leaf(3, "e2", 0.0)],
            ),
            TreeNode::leaf(4, "alpha", 500.0),
            // About one pixel wide: the branch paints, its leaves have no room.
            TreeNode::branch(
                5,
                "sliver",
                vec![TreeNode::leaf(6, "s1", 2.0), TreeNode::leaf(7, "s2", 2.0)],
            ),
            TreeNode::leaf(8, "beta", 0.0),
            TreeNode::leaf(9, "gamma", 500.0),
        ],
    ));
    assert_eq!(frame.viewed.rows.len(), 7);
    let rows = hit_rows(&frame);
    assert_eq!(rows.get(&4).map(String::as_str), Some("alpha"));
    assert_eq!(rows.get(&9).map(String::as_str), Some("gamma"));
}
