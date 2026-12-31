//! Y tick labels stay out of the plot, however long the numbers are.

use sealed_surface::{
    Appearance, Frame, FrameRequest, HitKind, LicenseLens, Series, SeriesLayout, SeriesPoint,
    Surface, SurfaceMode, TypeScale, Viewport,
};

fn layout(ys: [f64; 3]) -> SeriesLayout {
    let points = (0u32..)
        .zip(ys)
        .map(|(x, y)| SeriesPoint::new(f64::from(x), y))
        .collect();
    SeriesLayout::try_new(vec![Series::new(0, "s", points)]).expect("layout")
}

fn render(ys: [f64; 3], look: Appearance, width: u32, scatter: bool) -> Frame {
    let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    surface.set_appearance(look);
    let request = FrameRequest::full(Viewport::window(width, 260));
    if scatter {
        surface.render_scatter(&layout(ys), &request)
    } else {
        surface.render_series(&layout(ys), &request)
    }
    .expect("render")
}

/// Right edge of the Y label boxes, and the plot's left edge, which is where the
/// first sample's X is drawn. Read through the public hit test, over every pixel.
fn label_end_and_plot_start(frame: &Frame, scale: TypeScale) -> (u32, u32) {
    let mut label_end = 0;
    let mut sample_end = 0;
    for y in 0..frame.content_height {
        for x in 0..frame.content_width {
            match frame.hits.at(x, y) {
                Some(h) if h.kind == HitKind::TickY => label_end = label_end.max(x + 1),
                Some(h) if h.kind == HitKind::Sample && h.row_index == Some(0) => {
                    sample_end = sample_end.max(x + 1);
                }
                _ => {}
            }
        }
    }
    assert!(label_end > 0 && sample_end > 0, "no tick or sample box");
    // A sample box is this wide and centred on the sample.
    let sample_w = 8.max(scale.pixel() * 3);
    (label_end, sample_end - sample_w + sample_w / 2)
}

const LONG: [[f64; 3]; 4] = [
    // Billions: ten digits.
    [1_000_000_000.0, 1_500_000_000.0, 2_500_000_000.0],
    [-2_500_000_000.0, -1_500_000_000.0, 0.0],
    // Large values that differ in the decimals.
    [123_456.001, 123_456.002, 123_456.004],
    // Trillions.
    [1e12, 2e12, 4e12],
];

#[test]
fn long_labels_end_before_the_plot() {
    for look in [
        Appearance::compact(),
        Appearance::large(),
        Appearance::xlarge(),
    ] {
        for ys in LONG {
            for scatter in [false, true] {
                let frame = render(ys, look, 900, scatter);
                let (label_end, plot_start) = label_end_and_plot_start(&frame, look.type_scale);
                assert!(
                    label_end <= plot_start,
                    "{ys:?} at {:?}: label ends at {label_end}, plot starts at {plot_start}",
                    look.type_scale
                );
            }
        }
    }
}

#[test]
fn ordinary_labels_keep_the_default_gutter() {
    for (look, scale) in [
        (Appearance::compact(), TypeScale::Compact),
        (Appearance::large(), TypeScale::Large),
        (Appearance::xlarge(), TypeScale::XLarge),
    ] {
        for ys in [[1.0, 2.0, 4.0], [0.0025, 0.003, 0.0045], [0.0, 5e4, 1e5]] {
            let (_, plot_start) = label_end_and_plot_start(&render(ys, look, 520, false), scale);
            assert_eq!(plot_start, scale.plot_left(), "{ys:?} at {scale:?}");
        }
    }
}

#[test]
fn gutter_never_takes_more_than_half_the_frame() {
    // Sixteen-digit labels in the largest type: wider than half the frame, so
    // no gutter could hold them. (Values from 1e16 up are written in scientific
    // notation now, so they no longer make labels this long.)
    let ys = [1e15, 2e15, 4e15];
    let (_, plot_start) = label_end_and_plot_start(
        &render(ys, Appearance::xlarge(), 400, false),
        TypeScale::XLarge,
    );
    assert_eq!(plot_start, 200);
    // A frame narrower than the default gutter still renders.
    for width in [1, 10, 60] {
        let _ = render(LONG[0], Appearance::compact(), width, false);
    }
}
