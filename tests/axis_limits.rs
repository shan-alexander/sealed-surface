//! Regression: chart axes near `f64::MAX`.
//!
//! The span of `-1e308..1e308` overflows to infinity, and a flat series at
//! `f64::MAX` cannot extend its axis upwards. Samples are only ever painted, so
//! these tests read their positions through the public hit test.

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

/// Pixel row of each sample, in sample order.
fn sample_ys(frame: &Frame) -> Vec<u32> {
    corners(frame, HitKind::Sample)
        .iter()
        .map(|c| c.1)
        .collect()
}

/// Sample rows of an ordinary low, middle, high series: bottom, middle, top.
fn reference_ys(nice: bool, scatter: bool) -> Vec<u32> {
    sample_ys(&render(
        &[(0.0, -1.0), (1.0, 0.0), (2.0, 1.0)],
        nice,
        scatter,
    ))
}

#[test]
fn span_wider_than_f64_max_keeps_samples_in_place() {
    let m = f64::MAX;
    for nice in [false, true] {
        for scatter in [false, true] {
            let want = reference_ys(nice, scatter);
            for top in [m, 1e308] {
                let got = sample_ys(&render(
                    &[(0.0, -top), (1.0, 0.0), (2.0, top)],
                    nice,
                    scatter,
                ));
                assert_eq!(got, want, "-{top:e}..{top:e} nice={nice} scatter={scatter}");
            }
        }
    }
}

#[test]
fn flat_series_at_the_f64_limits_sits_on_an_axis_edge() {
    for nice in [false, true] {
        let want = reference_ys(nice, false);
        let (bottom, top) = (want[0], want[2]);
        for v in [f64::MAX, 1e308, -f64::MAX, -1e308] {
            let frame = render(&[(0.0, v), (1.0, v), (2.0, v)], nice, false);
            let edge = if v > 0.0 { top } else { bottom };
            assert_eq!(sample_ys(&frame), vec![edge; 3], "flat {v:e} nice={nice}");
        }
    }
}

#[test]
fn flat_x_at_f64_max_sits_on_the_right_edge() {
    for nice in [false, true] {
        let frame = render(&[(f64::MAX, 0.0), (f64::MAX, 1.0)], nice, true);
        let xs: Vec<u32> = corners(&frame, HitKind::Sample)
            .iter()
            .map(|c| c.0)
            .collect();
        let right = corners(
            &render(&[(0.0, 0.0), (1.0, 1.0)], nice, true),
            HitKind::Sample,
        )[1]
        .0;
        assert_eq!(xs, vec![right; 2], "nice={nice}");
    }
}
