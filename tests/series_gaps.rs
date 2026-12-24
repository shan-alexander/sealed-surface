//! Missing samples (NaN / infinite) in timeseries and scatter.
//!
//! A missing sample must read as a gap. Painted as if it were a number it shows
//! up as a reading at the top of the plot, which the source data never held.

use std::collections::BTreeSet;

use sealed_surface::{
    AccessTier, Appearance, Frame, FrameRequest, HitKind, LicenseLens, MarkerStyle, Pointer,
    Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode, Viewport,
};

const MISSING: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

const A: (f64, f64) = (0.0, 10.0);
const B: (f64, f64) = (1.0, 30.0);
const C: (f64, f64) = (3.0, 20.0);
const D: (f64, f64) = (4.0, 40.0);

fn layout(points: &[(f64, f64)]) -> SeriesLayout {
    let points = points
        .iter()
        .map(|&(x, y)| SeriesPoint::new(x, y))
        .collect();
    SeriesLayout::try_new(vec![Series::new(0, "px", points)]).expect("series")
}

fn surface(markers: MarkerStyle) -> Surface {
    let mut look = Appearance::default();
    look.chart.markers = markers;
    let mut s = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    s.set_appearance(look);
    s
}

fn request() -> FrameRequest {
    FrameRequest::full(Viewport::window(320, 180))
}

fn line(points: &[(f64, f64)]) -> Frame {
    surface(MarkerStyle::None)
        .render_series(&layout(points), &request())
        .expect("render")
}

fn scatter(points: &[(f64, f64)]) -> Frame {
    surface(MarkerStyle::None)
        .render_scatter(&layout(points), &request())
        .expect("render")
}

/// Source indices of the samples a host can hit anywhere in the pixmap.
fn sample_rows(frame: &Frame) -> Vec<u32> {
    let rows: BTreeSet<u32> = (0..180)
        .flat_map(|y| (0..320).map(move |x| (x, y)))
        .filter_map(|(x, y)| frame.hits.at(x, y))
        .filter(|h| h.kind == HitKind::Sample)
        .filter_map(|h| h.row_index)
        .collect();
    rows.into_iter().collect()
}

#[test]
fn line_breaks_at_a_missing_sample() {
    for bad in MISSING {
        let gap = (2.0, bad);
        let split = line(&[A, B, gap, C, D]);
        // Swapping the two runs only leaves the picture unchanged if nothing
        // is drawn into, out of, or across the gap.
        assert!(
            split.png == line(&[C, D, gap, A, B]).png,
            "{bad}: something is drawn across the gap"
        );
        assert!(
            split.png != line(&[A, B, C, D]).png,
            "{bad}: gap was bridged"
        );
    }
}

#[test]
fn missing_samples_at_the_ends_change_nothing() {
    let clean = line(&[A, B, C, D]);
    for bad in MISSING {
        let padded = line(&[(-1.0, bad), A, B, C, D, (5.0, bad)]);
        assert!(padded.png == clean.png, "{bad}: axes or line moved");
    }
}

#[test]
fn missing_x_is_a_gap_too() {
    let clean = line(&[A, B, C, D]);
    for bad in MISSING {
        assert!(line(&[(bad, 25.0), A, B, C, D]).png == clean.png, "{bad}");
    }
}

#[test]
fn scatter_skips_missing_samples() {
    let clean = scatter(&[A, B, C, D]);
    for bad in MISSING {
        assert!(
            scatter(&[A, B, (2.0, bad), C, D]).png == clean.png,
            "{bad}: marker painted or axes moved"
        );
    }
}

#[test]
fn hits_skip_missing_samples_and_keep_source_indices() {
    for bad in MISSING {
        let pts = [A, B, (2.0, bad), C, D];
        assert_eq!(sample_rows(&line(&pts)), [0, 1, 3, 4], "{bad}");
        assert_eq!(sample_rows(&scatter(&pts)), [0, 1, 3, 4], "{bad}");
    }
}

#[test]
fn hover_never_lands_on_a_missing_sample() {
    // The top-left of the plot is where a missing sample used to be painted.
    let s = surface(MarkerStyle::Hover);
    let req = request().pointer(Pointer::new(160, 12));
    let with_gap = s
        .render_series(&layout(&[A, (2.0, f64::NAN)]), &req)
        .expect("render");
    let without = s.render_series(&layout(&[A]), &req).expect("render");
    assert!(with_gap.tooltip_png.is_some());
    assert!(with_gap.tooltip_png == without.tooltip_png);
}

#[test]
fn isolated_sample_stays_visible() {
    // No neighbour to connect to, so a line alone would paint nothing.
    let gap = (2.0, f64::NAN);
    let low = line(&[A, B, gap, (3.0, 12.0), gap, D, (5.0, 10.0)]);
    let high = line(&[A, B, gap, (3.0, 28.0), gap, D, (5.0, 10.0)]);
    assert!(low.png != high.png, "isolated sample is invisible");
}

#[test]
fn last_marker_uses_the_last_present_sample() {
    let s = surface(MarkerStyle::Last);
    let clean = s
        .render_series(&layout(&[A, B, C, D]), &request())
        .expect("render");
    let trailing = s
        .render_series(&layout(&[A, B, C, D, (5.0, f64::NAN)]), &request())
        .expect("render");
    assert!(trailing.png == clean.png);
}

#[test]
fn all_missing_paints_the_empty_plot() {
    let mut empty = None;
    for bad in MISSING {
        let frame = line(&[(0.0, bad), (1.0, bad)]);
        assert_eq!(sample_rows(&frame), [0u32; 0]);
        // Same frame an empty series gives: default 0..1 axes, no line.
        let want = empty.get_or_insert_with(|| line(&[]).png);
        assert!(frame.png == *want, "{bad}");
    }
}

#[test]
fn trial_lens_counts_missing_samples_toward_its_limit() {
    // Skipping the gap before the lens would release a third, unlicensed point.
    let s = Surface::new(
        SurfaceMode::Copyable,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let pts = [(0.0, 12.37), (1.0, f64::NAN), (2.0, 49.37)];
    for frame in [
        s.render_series(&layout(&pts), &request()).expect("line"),
        s.render_scatter(&layout(&pts), &request())
            .expect("scatter"),
    ] {
        let text = frame.host.audit_text();
        assert!(text.contains("12.37"));
        assert!(!text.contains("49.37"), "{text}");
        assert!(!format!("{:?}", frame.viewed).contains("49.37"));
        assert_eq!(sample_rows(&frame), [0]);
    }
}

#[test]
fn sealed_host_stays_empty_with_missing_samples() {
    for frame in [
        line(&[A, (1.0, f64::NAN), C]),
        scatter(&[A, (1.0, f64::NAN), C]),
    ] {
        assert!(frame.host.audit_text().is_empty());
        assert!(frame.host.clipboard.is_none());
    }
}
