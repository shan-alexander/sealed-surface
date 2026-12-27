//! A chart hit names the sample that the crosshair and tooltip show.

use sealed_surface::{
    Frame, FrameRequest, HitKind, LicenseLens, Pointer, Series, SeriesLayout, SeriesPoint, Surface,
    SurfaceMode, Viewport,
};

const WINDOW: (u32, u32) = (240, 110);

fn surface() -> Surface {
    Surface::new(SurfaceMode::Sealed, LicenseLens::open())
}

fn request(x: u32, y: u32) -> FrameRequest {
    FrameRequest::full(Viewport::window(WINDOW.0, WINDOW.1)).pointer(Pointer::new(x, y))
}

/// The tooltip a lone sample gets: series name and y, whatever the pointer.
fn tooltip_of(name: &str, y: f64) -> Vec<u8> {
    let one = SeriesLayout::try_new(vec![Series::new(0, name, vec![SeriesPoint::new(0.0, y)])])
        .expect("layout");
    let pointer = request(WINDOW.0 / 2, WINDOW.1 / 2);
    let frame = surface().render_series(&one, &pointer).expect("frame");
    frame.tooltip_png.expect("tooltip")
}

/// Two crossing series, about one sample per pixel. Every y is distinct.
fn dense() -> Vec<Series> {
    let up = (0..160).map(|i| SeriesPoint::new(f64::from(i), f64::from(i)));
    let down = (0..160).map(|i| SeriesPoint::new(f64::from(i), 159.5 - f64::from(i)));
    vec![
        Series::new(0, "up", up.collect()),
        Series::new(1, "down", down.collect()),
    ]
}

fn assert_hits_match_tooltips(render: impl Fn(&SeriesLayout, &FrameRequest) -> Frame) {
    let series = dense();
    let layout = SeriesLayout::try_new(series.clone()).expect("layout");
    let mut sample_hits = 0;
    for x in (55..230).step_by(7) {
        for y in (10..80).step_by(4) {
            let frame = render(&layout, &request(x, y));
            let Some(hit) = frame.hits.at(x, y).filter(|h| h.kind == HitKind::Sample) else {
                continue;
            };
            sample_hits += 1;
            let hit_series = &series[hit.col_index as usize];
            let point = hit.row_index.expect("sample hits have a row index") as usize;
            assert_eq!(hit.col.0, hit_series.id.0);
            assert_eq!(hit.row.0 as usize, point);
            assert!(
                frame.tooltip_png == Some(tooltip_of(&hit_series.name, hit_series.points[point].y)),
                "at ({x}, {y}) the hit is {} sample {point}, but the tooltip shows another",
                hit_series.name,
            );
        }
    }
    assert!(sample_hits > 20, "only {sample_hits} probes hit a sample");
}

#[test]
fn line_hits_name_the_tooltip_sample() {
    assert_hits_match_tooltips(|l, r| surface().render_series(l, r).expect("frame"));
}

#[test]
fn scatter_hits_name_the_tooltip_sample() {
    assert_hits_match_tooltips(|l, r| surface().render_scatter(l, r).expect("frame"));
}
