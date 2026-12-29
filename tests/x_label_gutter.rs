//! X tick labels stay inside the frame, however long the numbers are.

use sealed_surface::{
    Appearance, Frame, FrameRequest, HitKind, LicenseLens, Series, SeriesLayout, SeriesPoint,
    Surface, SurfaceMode, TypeScale, Viewport,
};

fn render(xs: [f64; 2], look: Appearance, width: u32, scatter: bool) -> Frame {
    let points = vec![SeriesPoint::new(xs[0], 1.0), SeriesPoint::new(xs[1], 4.0)];
    let layout = SeriesLayout::try_new(vec![Series::new(0, "s", points)]).expect("layout");
    let mut surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    surface.set_appearance(look);
    let request = FrameRequest::full(Viewport::window(width, 120));
    let frame = if scatter {
        surface.render_scatter(&layout, &request)
    } else {
        surface.render_series(&layout, &request)
    }
    .expect("render");
    assert!(frame.host.audit_text().is_empty());
    frame
}

/// First and exclusive last visible column.
type Extent = Option<(u32, u32)>;

/// Visible columns of every X tick and of the last sample.
#[derive(Default)]
struct Extents {
    ticks: Vec<Extent>,
    last_sample: Extent,
}

fn add(extent: &mut Extent, x: u32) {
    *extent = Some(match *extent {
        Some((lo, hi)) => (lo.min(x), hi.max(x + 1)),
        None => (x, x + 1),
    });
}

impl Extents {
    fn new(frame: &Frame) -> Self {
        let mut out = Self::default();
        for y in 0..frame.content_height {
            for x in 0..frame.content_width {
                let Some(h) = frame.hits.at(x, y) else {
                    continue;
                };
                match h.kind {
                    HitKind::TickX => {
                        let i = h.col_index as usize;
                        if out.ticks.len() <= i {
                            out.ticks.resize(i + 1, None);
                        }
                        add(&mut out.ticks[i], x);
                    }
                    HitKind::Sample if h.row_index == Some(1) => add(&mut out.last_sample, x),
                    _ => {}
                }
            }
        }
        out
    }

    fn tick(&self, i: usize) -> (u32, u32) {
        self.ticks
            .get(i)
            .copied()
            .flatten()
            .expect("visible X tick")
    }

    fn last_sample_x(&self, scale: TypeScale) -> u32 {
        let (lo, _) = self.last_sample.expect("last sample");
        lo + 8.max(scale.pixel() * 3) / 2
    }
}

#[test]
fn long_x_labels_are_whole_and_centred_on_their_ticks() {
    // (range, last label)
    let cases = [
        ([2020.0, 2024.0], "2024"),
        ([0.0, 10000.0], "10000"),
        ([-5000.0, -1000.0], "-1000"),
        ([0.0, 0.015], "0.015"),
        ([1_700_000_000.0, 1_700_000_400.0], "1700000400"),
        ([0.0, 8e-7], "8e-7"),
    ];
    for look in [
        Appearance::compact(),
        Appearance::large(),
        Appearance::xlarge(),
    ] {
        let scale = look.type_scale;
        let width = 400 * scale.pixel();
        for (xs, last) in cases {
            for scatter in [false, true] {
                let frame = render(xs, look, width, scatter);
                let extents = Extents::new(&frame);
                let n = extents.ticks.iter().take_while(|t| t.is_some()).count();
                assert!(n >= 2);
                let (lo, hi) = extents.tick(n - 1);
                let tw = last.len() as u32 * scale.advance() + 2;
                let context = format!("{xs:?}, {scale:?}, scatter {scatter}");
                assert_eq!(hi - lo, tw.max(8), "{context}: last label is cut");
                let px = extents.last_sample_x(scale);
                assert_eq!(lo, px - tw / 2, "{context}: last label is off its tick");

                // Neighbouring labels do not run into each other.
                let (prev_lo, prev_hi) = extents.tick(n - 2);
                assert!(
                    prev_lo < prev_hi && prev_hi <= lo,
                    "{context}: labels overlap"
                );
            }
        }
    }
}

#[test]
fn short_x_labels_keep_the_default_plot_edge() {
    for look in [
        Appearance::compact(),
        Appearance::large(),
        Appearance::xlarge(),
    ] {
        let scale = look.type_scale;
        for scatter in [false, true] {
            for xs in [[0.0, 8.0], [0.0, 50.0]] {
                let frame = render(xs, look, 520, scatter);
                assert_eq!(
                    Extents::new(&frame).last_sample_x(scale),
                    520 - scale.pad() - 1,
                    "{xs:?}, {scale:?}, scatter {scatter}"
                );
            }
        }
    }
}

#[test]
fn very_long_x_labels_leave_a_plot_and_narrow_frames_render() {
    for scatter in [false, true] {
        let scale = TypeScale::XLarge;
        let frame = render([-9.0e15, -8.0e15], Appearance::xlarge(), 400, scatter);
        let end = Extents::new(&frame).last_sample_x(scale);
        let original = 400 - scale.plot_left() - scale.pad();
        // The plot stops shrinking at half its original width.
        assert_eq!(end, scale.plot_left() + original - original / 2 - 1);

        for width in [1, 2, 10, 40, 60, 90] {
            let _ = render([2020.0, 2024.0], Appearance::xlarge(), width, scatter);
            let _ = render([2020.0, 2024.0], Appearance::compact(), width, scatter);
        }
    }
}
