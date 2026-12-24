//! Regression: text outside ASCII must paint readable, distinct glyphs.
//!
//! Every such character used to paint the same hollow box, so `€49` and `£49`
//! were the same picture.

use sealed_surface::{
    CellValue, Column, Frame, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface, SurfaceMode,
    Viewport,
};

fn paint(mode: SurfaceMode, text: &str) -> Frame {
    let grid = Grid::try_new(
        vec![Column::new(0, "price")],
        vec![Row::new(0, vec![CellValue::text(text)])],
    )
    .expect("grid");
    let request = FrameRequest::full(Viewport::window(240, 80)).pointer(Pointer::new(20, 30));
    Surface::new(mode, LicenseLens::open())
        .render(&grid, &request)
        .expect("render")
}

#[test]
fn values_that_differ_outside_ascii_paint_differently() {
    for (a, b) in [
        ("€49.00", "£49.00"),
        ("£49.00", "¥49.00"),
        ("▲ 2.4%", "▼ 2.4%"),
        ("≤ 10", "≥ 10"),
        ("Málaga", "Màlaga"),
    ] {
        let (fa, fb) = (paint(SurfaceMode::Sealed, a), paint(SurfaceMode::Sealed, b));
        assert!(fa.png != fb.png, "{a} and {b} are the same picture");
        assert!(fa.tooltip_png.is_some(), "pointer missed the cell");
        assert!(fa.tooltip_png != fb.tooltip_png, "tooltips for {a} and {b}");
    }
}

#[test]
fn grouped_number_paints_like_its_plain_space_form() {
    let plain = paint(SurfaceMode::Sealed, "-1 234 567");
    let typeset = paint(SurfaceMode::Sealed, "\u{2212}1\u{202F}234\u{A0}567");
    assert!(plain.png == typeset.png);
}

#[test]
fn non_ascii_text_keeps_the_leak_contract() {
    let sealed = paint(SurfaceMode::Sealed, "Café €49.00");
    let audit = sealed.host.audit_text();
    for leak in ["Café", "€", "49.00"] {
        assert!(
            !audit.contains(leak),
            "sealed host leaked {leak}: {audit:?}"
        );
    }
    // The copied value is the original text, not what the font could draw.
    let copyable = paint(SurfaceMode::Copyable, "Café €49.00");
    assert!(copyable.host.audit_text().contains("Café €49.00"));
}
