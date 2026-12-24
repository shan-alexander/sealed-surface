//! Regression: axis tick labels must be told apart, and the tick at zero is "0".
//!
//! Tick labels are only ever painted, so these tests measure each tick's hit box,
//! which is as wide as its label.

use sealed_surface::{
    Frame, FrameRequest, HitKind, LicenseLens, Series, SeriesLayout, SeriesPoint, Surface,
    SurfaceMode, Viewport,
};

const W: u32 = 640;
const H: u32 = 240;

/// Label widths of the first four ticks. The fifth x tick runs off the image.
fn tick_widths(frame: &Frame, kind: HitKind) -> [u32; 4] {
    let mut extent = [(W, 0); 4];
    for (x, y) in (0..H).flat_map(|y| (0..W).map(move |x| (x, y))) {
        let Some(hit) = frame.hits.at(x, y).filter(|h| h.kind == kind) else {
            continue;
        };
        if let Some((lo, hi)) = extent.get_mut(hit.col_index as usize) {
            *lo = x.min(*lo);
            *hi = x.max(*hi);
        }
    }
    extent.map(|(lo, hi)| {
        assert!(lo <= hi, "missing {kind:?} label");
        hi - lo + 1
    })
}

/// Both axes of a line and a scatter chart whose x and y both span `min..max`.
fn for_each_axis(min: f64, max: f64, check: impl Fn([u32; 4])) {
    let points = vec![SeriesPoint::new(min, min), SeriesPoint::new(max, max)];
    let layout = SeriesLayout::try_new(vec![Series::new(0, "rate", points)]).expect("series");
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let request = FrameRequest::full(Viewport::window(W, H));
    for frame in [
        surface.render_series(&layout, &request).expect("line"),
        surface.render_scatter(&layout, &request).expect("scatter"),
    ] {
        assert!(frame.host.audit_text().is_empty());
        check(tick_widths(&frame, HitKind::TickX));
        check(tick_widths(&frame, HitKind::TickY));
    }
}

#[test]
fn narrow_axis_paints_the_digits_that_differ() {
    // 1.1, 1.102, 1.104, 1.106, 1.108
    for_each_axis(1.1012, 1.1078, |[a, b, c, d]| {
        assert!(a < b && b == c && c == d, "{a} {b} {c} {d}");
    });
}

#[test]
fn tick_at_zero_is_painted_as_one_glyph() {
    // -0.6, -0.4, -0.2, 0, 0.2; adding 0.2 three times misses zero by 5.6e-17.
    for_each_axis(-0.6, 0.2, |[a, b, c, zero]| {
        assert!(a == b && b == c && zero < c, "{a} {b} {c} {zero}");
    });
}
