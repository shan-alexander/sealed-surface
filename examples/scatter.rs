//! Scatter: unconnected markers, same seal contract as timeseries.
//!
//! ```text
//! cargo run --example scatter
//! ```

use std::fs;
use std::path::PathBuf;

use sealed_surface::{
    AccessTier, FrameRequest, LicenseLens, Pointer, Series, SeriesLayout, SeriesPoint, Surface,
    SurfaceMode, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut a = Vec::new();
    let mut b = Vec::new();
    for i in 0..28u32 {
        let t = f64::from(i);
        a.push(SeriesPoint::new(
            6.0 + (t * 0.37).sin() * 5.0 + t * 0.12,
            22.0 + (t * 0.51).cos() * 8.0,
        ));
        b.push(SeriesPoint::new(
            18.0 + (t * 0.29).cos() * 6.0,
            12.0 + (t * 0.41).sin() * 7.0 + t * 0.15,
        ));
    }
    a[10] = SeriesPoint::new(12.0, 49.37);

    let layout = SeriesLayout::try_new(vec![Series::new(0, "a", a), Series::new(1, "b", b)])?;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/renders");
    fs::create_dir_all(&dir)?;

    let mut sealed = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let vp = Viewport::window(520, 240);
    let rest = FrameRequest::full(vp).caption("scatter");
    let idle = sealed.render_scatter(&layout, &rest)?;
    fs::write(dir.join("sc_sealed.png"), &idle.png)?;
    fs::write(dir.join("readme_scatter.png"), &idle.png)?;

    let hit = sealed.render_scatter(&layout, &rest.clone().pointer(Pointer::new(240, 110)))?;
    fs::write(dir.join("sc_crosshair.png"), &hit.png)?;
    if let Some(tip) = &hit.tooltip_png {
        fs::write(dir.join("sc_tooltip.png"), tip)?;
    }
    println!(
        "sealed scatter audit={:?} tooltip={}",
        hit.host.audit_text(),
        hit.tooltip_png.as_ref().map_or(0, Vec::len)
    );

    sealed.set_mode(SurfaceMode::Copyable);
    let copy = sealed.render_scatter(&layout, &rest)?;
    fs::write(dir.join("sc_copyable.png"), &copy.png)?;

    let trial = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let t = trial.render_scatter(&layout, &rest)?;
    fs::write(dir.join("sc_trial_lens.png"), &t.png)?;
    println!(
        "wrote scatter renders; trial viewed rows={}",
        t.viewed.rows.len()
    );
    Ok(())
}
