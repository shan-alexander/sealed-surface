//! Regression: axes keep their scale for very small spans and very large flat values.
//!
//! Ticks and samples are only ever painted, so these tests read their hit boxes
//! through the public hit test.

use sealed_surface::{
    Appearance, Frame, FrameRequest, HitKind, LicenseLens, Series, SeriesLayout, SeriesPoint,
    Surface, SurfaceMode, Viewport,
};

const W: u32 = 640;
const H: u32 = 240;

fn render(pts: &[(f64, f64)], nice: bool, scatter: bool) -> Frame {
    let points = pts.iter().map(|&(x, y)| SeriesPoint::new(x, y)).collect();
    let layout = SeriesLayout::try_new(vec![Series::new(0, "s", points)]).expect("series");
    let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let mut look = Appearance::default();
    look.chart.nice_ticks = nice;
    surface.set_appearance(look);
    let request = FrameRequest::full(Viewport::window(W, H));
    let frame = if scatter {
        surface.render_scatter(&layout, &request)
    } else {
        surface.render_series(&layout, &request)
    }
    .expect("render");
    assert!(frame.host.audit_text().is_empty());
    frame
}

/// Top-left corner of each hit box of the given kind, keyed by tick or sample index.
fn corners(frame: &Frame, kind: HitKind) -> Vec<(u32, u32)> {
    let mut found: Vec<(u32, (u32, u32))> = Vec::new();
    for y in 0..frame.content_height {
        for x in 0..frame.content_width {
            let Some(hit) = frame.hits.at(x, y).filter(|h| h.kind == kind) else {
                continue;
            };
            let key = if kind == HitKind::Sample {
                hit.row_index.expect("sample row")
            } else {
                hit.col_index
            };
            match found.iter_mut().find(|(k, _)| *k == key) {
                Some((_, c)) => {
                    c.0 = c.0.min(x);
                    c.1 = c.1.min(y);
                }
                None => found.push((key, (x, y))),
            }
        }
    }
    found.sort_by_key(|(k, _)| *k);
    found.into_iter().map(|(_, c)| c).collect()
}

fn extent(values: impl Iterator<Item = u32>) -> u32 {
    let (mut lo, mut hi) = (u32::MAX, 0);
    for v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    hi.saturating_sub(lo)
}

fn sample_rise(frame: &Frame) -> u32 {
    extent(corners(frame, HitKind::Sample).iter().map(|c| c.1))
}

fn sample_run(frame: &Frame) -> u32 {
    extent(corners(frame, HitKind::Sample).iter().map(|c| c.0))
}

fn tick_ys(frame: &Frame) -> Vec<u32> {
    corners(frame, HitKind::TickY).iter().map(|c| c.1).collect()
}

fn distinct_y_ticks(frame: &Frame) -> usize {
    let mut ys = tick_ys(frame);
    ys.sort_unstable();
    ys.dedup();
    ys.len()
}

#[test]
fn a_span_below_1e_9_is_drawn_as_a_span() {
    for nice in [true, false] {
        for scatter in [false, true] {
            // Y from 1e-10 to 5e-10 used to be flattened onto a 0 to 1.2 axis.
            let frame = render(&[(0.0, 1e-10), (1.0, 3e-10), (2.0, 5e-10)], nice, scatter);
            let rise = sample_rise(&frame);
            assert!(rise > 100, "nice {nice} scatter {scatter}: rise {rise}");

            // The same on X: all samples used to share one column.
            let frame = render(&[(1e-10, 1.0), (5e-10, 2.0)], nice, scatter);
            let run = sample_run(&frame);
            assert!(run > 100, "nice {nice} scatter {scatter}: run {run}");
        }
    }
}

#[test]
fn a_flat_series_at_a_huge_value_has_several_ticks() {
    for nice in [true, false] {
        for scatter in [false, true] {
            for v in [2e15, 4e15, 1e16, 1e17, -1e17, 1e18] {
                let frame = render(&[(0.0, v), (1.0, v), (2.0, v)], nice, scatter);
                let ticks = distinct_y_ticks(&frame);
                assert!(
                    ticks >= 2,
                    "{v:e} nice {nice} scatter {scatter}: {ticks} distinct Y tick(s)"
                );
            }
        }
    }
}

#[test]
fn a_flat_series_at_a_tiny_value_keeps_its_own_scale() {
    for v in [1e-12, -1e-12] {
        let frame = render(&[(0.0, v), (1.0, v)], true, false);
        // Extending the axis by 1 put the value on a 0 to 1.2 axis.
        let ticks = distinct_y_ticks(&frame);
        assert!(ticks >= 2, "{v:e}: {ticks} distinct Y tick(s)");
        // The axis geometry must match the same chart scaled by 1e12: a flat 1
        // spans 1..2, so a flat 1e-12 spans 1e-12..2e-12. Labels differ in width,
        // so compare where the samples and the tick lines sit vertically.
        let scaled = render(&[(0.0, v * 1e12), (1.0, v * 1e12)], true, false);
        let ys = |f: &Frame| {
            corners(f, HitKind::Sample)
                .iter()
                .map(|c| c.1)
                .collect::<Vec<_>>()
        };
        assert_eq!(ys(&frame), ys(&scaled), "{v:e} samples");
        assert_eq!(tick_ys(&frame), tick_ys(&scaled), "{v:e} ticks");
    }
}

#[test]
fn ordinary_axes_are_unchanged() {
    // A flat series at 5 still spans 5..6, with the samples on the bottom tick.
    let frame = render(&[(0.0, 5.0), (1.0, 5.0)], true, false);
    let sample_y = corners(&frame, HitKind::Sample)[0].1;
    let bottom = tick_ys(&frame).into_iter().max().expect("ticks");
    assert!(sample_y.abs_diff(bottom) <= 1, "{sample_y} vs {bottom}");
    assert_eq!(distinct_y_ticks(&frame), 6);

    // 1 to 5 spans the plot.
    let frame = render(&[(0.0, 1.0), (1.0, 3.0), (2.0, 5.0)], true, false);
    assert!(sample_rise(&frame) > 150);
}
