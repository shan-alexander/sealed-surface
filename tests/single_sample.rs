//! A timeseries with one sample has no line to draw, so the sample itself must
//! be painted, as it is when a longer series leaves a sample isolated.

use sealed_surface::{
    AccessTier, Appearance, Frame, FrameRequest, HitKind, LicenseLens, MarkerStyle, Series,
    SeriesLayout, SeriesPoint, Surface, SurfaceMode, TypeScale, Viewport,
};

const MARKERS: [MarkerStyle; 3] = [MarkerStyle::Hover, MarkerStyle::None, MarkerStyle::Last];
const SCALES: [TypeScale; 3] = [TypeScale::Compact, TypeScale::Large, TypeScale::XLarge];

fn series(id: u32, points: &[(f64, f64)]) -> Series {
    Series::new(
        id,
        format!("s{id}"),
        points
            .iter()
            .map(|&(x, y)| SeriesPoint::new(x, y))
            .collect(),
    )
}

fn surface(markers: MarkerStyle, scale: TypeScale, lens: LicenseLens) -> Surface {
    let mut look = Appearance::default();
    look.chart.markers = markers;
    look.type_scale = scale;
    let mut s = Surface::new(SurfaceMode::Sealed, lens);
    s.set_appearance(look);
    s
}

fn render(s: &Surface, all: &[Series]) -> Frame {
    let layout = SeriesLayout::try_new(all.to_vec()).expect("series");
    s.render_series(&layout, &FrameRequest::full(Viewport::window(400, 240)))
        .expect("render")
}

#[test]
fn a_series_with_one_sample_is_painted_like_any_isolated_sample() {
    for markers in MARKERS {
        for scale in SCALES {
            let s = surface(markers, scale, LicenseLens::open());
            let single = render(&s, &[series(0, &[(3.0, 12.5)])]);
            for missing in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                let padded = render(&s, &[series(0, &[(3.0, 12.5), (4.0, missing)])]);
                assert!(
                    single.png == padded.png,
                    "{markers:?} {scale:?}: single sample is not painted ({missing})"
                );
            }
            assert!(single.host.audit_text().is_empty());
        }
    }
}

#[test]
fn one_sample_series_beside_a_longer_series_stays_visible() {
    let s = surface(MarkerStyle::Hover, TypeScale::Compact, LicenseLens::open());
    let long = series(0, &[(0.0, 1.0), (5.0, 20.0), (10.0, 5.0)]);
    let single = render(&s, &[long.clone(), series(1, &[(7.0, 30.0)])]);
    let isolated = render(&s, &[long, series(1, &[(6.0, f64::NAN), (7.0, 30.0)])]);
    assert!(
        single.png == isolated.png,
        "second series' only sample is not painted"
    );
}

#[test]
fn a_lens_that_leaves_one_sample_paints_only_that_sample() {
    let mut lens = LicenseLens::open();
    lens.sample_clear_rows = 1;
    let s = surface(MarkerStyle::Hover, TypeScale::Compact, lens);
    let open = surface(MarkerStyle::Hover, TypeScale::Compact, LicenseLens::open());
    let layout = SeriesLayout::try_new(vec![series(0, &[(3.0, 12.5)])]).expect("series");
    let want = open
        .render_scatter(&layout, &FrameRequest::full(Viewport::window(400, 240)))
        .expect("scatter");
    let first = render(&s, &[series(0, &[(3.0, 12.5), (4.0, 99.0), (5.0, -50.0)])]);
    let second = render(&s, &[series(0, &[(3.0, 12.5), (8.0, 300.0)])]);
    assert!(first.png == second.png, "hidden samples changed the frame");
    assert_eq!(first.viewed.rows.len(), 1);
    let samples: Vec<_> = (0..240)
        .flat_map(|y| (0..400).map(move |x| (x, y)))
        .filter_map(|(x, y)| first.hits.at(x, y))
        .filter(|h| h.kind == HitKind::Sample)
        .map(|h| (h.col_index, h.row_index))
        .collect();
    assert!(!samples.is_empty());
    assert!(samples.iter().all(|&h| h == (0, Some(0))));
    assert!(
        first.png == want.png,
        "the one licensed sample should look like the same single scatter point"
    );

    let public = surface(
        MarkerStyle::Hover,
        TypeScale::Compact,
        LicenseLens::from_tier(AccessTier::Public),
    );
    let hidden = render(&public, &[series(0, &[(3.0, 12.5)])]);
    let empty = render(&open, &[series(0, &[])]);
    assert!(
        hidden.png == empty.png,
        "public lens painted a hidden sample"
    );
}
