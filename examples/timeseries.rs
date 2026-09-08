//! Timeseries: glyph ticks, polyline, crosshair, sealed vs copyable.
//!
//! ```text
//! cargo run --example timeseries
//! ```

use std::fs;
use std::path::PathBuf;

use sealed_surface::{
    AccessTier, FrameRequest, LicenseLens, Pointer, Series, SeriesLayout, SeriesPoint, Surface,
    SurfaceMode, Viewport,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut pts = Vec::new();
    for i in 0..48u32 {
        let x = f64::from(i);
        let y = 40.0 + 12.0 * (x * 0.28).sin() + x * 0.35;
        pts.push(SeriesPoint::new(x, y));
    }
    // Distinct sealed-contract values near the middle of the window.
    pts[20] = SeriesPoint::new(20.0, 49.37);

    let layout = SeriesLayout::try_new(vec![
        Series::new(0, "px", pts),
        Series::new(
            1,
            "qty",
            (0..48u32)
                .map(|i| {
                    let x = f64::from(i);
                    SeriesPoint::new(x, 8.0 + (x * 0.19).cos() * 3.0)
                })
                .collect(),
        ),
    ])?;

    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/renders");
    fs::create_dir_all(&dir)?;

    let mut sealed = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let vp = Viewport::window(520, 240);
    let rest = FrameRequest::full(vp).caption("px / qty");
    let rest_hit = rest.clone().pointer(Pointer::new(240, 110));

    let idle = sealed.render_series(&layout, &rest)?;
    fs::write(dir.join("ts_sealed.png"), &idle.png)?;
    fs::write(dir.join("readme_chart.png"), &idle.png)?;
    let hit = sealed.render_series(&layout, &rest_hit)?;
    fs::write(dir.join("ts_crosshair.png"), &hit.png)?;
    if let Some(tip) = &hit.tooltip_png {
        fs::write(dir.join("ts_tooltip.png"), tip)?;
    }
    println!(
        "sealed audit (must be empty of values): {:?}",
        hit.host.audit_text()
    );
    println!(
        "crosshair tooltip_png={} hits={}",
        hit.tooltip_png.as_ref().map_or(0, Vec::len),
        hit.hits.len()
    );

    sealed.set_mode(SurfaceMode::Copyable);
    let copy = sealed.render_series(&layout, &rest)?;
    fs::write(dir.join("ts_copyable.png"), &copy.png)?;
    println!("copyable TSV (first 120 chars): {:?}", {
        let a = copy.host.audit_text();
        a.chars().take(120).collect::<String>()
    });

    let trial = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let t = trial.render_series(&layout, &rest)?;
    fs::write(dir.join("ts_trial_lens.png"), &t.png)?;
    println!(
        "trial lens viewed rows={} (two sample points per series)",
        t.viewed.rows.len()
    );

    println!("wrote {}", dir.display());
    Ok(())
}
