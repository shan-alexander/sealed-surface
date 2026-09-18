//! Squarified treemap. Leaf area is mass; labels are glyphs.
//!
//! ```text
//! cargo run --example treemap
//! ```

use std::fs;
use std::path::PathBuf;

use sealed_surface::{
    AccessTier, FrameRequest, LicenseLens, Pointer, Surface, SurfaceMode, TreeLayout, TreeNode,
    Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let layout = TreeLayout::try_new(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::branch(
                1,
                "apparel",
                vec![
                    TreeNode::leaf(2, "shirts", 42.0),
                    TreeNode::leaf(3, "pants", 18.0),
                    TreeNode::leaf(4, "hats", 9.0),
                ],
            ),
            TreeNode::branch(
                5,
                "home",
                vec![
                    TreeNode::leaf(6, "lamps", 21.0),
                    TreeNode::leaf(7, "rugs", 14.0),
                ],
            ),
            TreeNode::leaf(8, "other", 7.0),
        ],
    ))?;

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/renders");
    fs::create_dir_all(&dir)?;

    let mut sealed = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let vp = Viewport::window(520, 280);
    let rest = FrameRequest::full(vp).caption("catalog");
    let idle = sealed.render_tree(&layout, &rest)?;
    fs::write(dir.join("tm_sealed.png"), &idle.png)?;
    fs::write(dir.join("readme_tree.png"), &idle.png)?;

    let hit = sealed.render_tree(&layout, &rest.clone().pointer(Pointer::new(80, 90)))?;
    fs::write(dir.join("tm_hover.png"), &hit.png)?;
    if let Some(tip) = &hit.tooltip_png {
        fs::write(dir.join("tm_tooltip.png"), tip)?;
    }
    println!(
        "sealed tree audit={:?} hits={} tooltip={}",
        hit.host.audit_text(),
        hit.hits.len(),
        hit.tooltip_png.as_ref().map_or(0, Vec::len)
    );

    sealed.set_mode(SurfaceMode::Copyable);
    let copy = sealed.render_tree(&layout, &rest)?;
    fs::write(dir.join("tm_copyable.png"), &copy.png)?;
    println!(
        "copyable TSV (120): {:?}",
        copy.host.audit_text().chars().take(120).collect::<String>()
    );

    let trial = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let t = trial.render_tree(&layout, &rest)?;
    fs::write(dir.join("tm_trial_lens.png"), &t.png)?;
    println!(
        "wrote treemap renders; trial viewed rows={}",
        t.viewed.rows.len()
    );
    Ok(())
}
