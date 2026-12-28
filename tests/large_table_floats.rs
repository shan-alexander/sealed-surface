//! Regression: table float cells from 1e16 up must not show false digits.
//!
//! Fixed-decimal formatting writes the exact decimal expansion of the `f64`,
//! so a cell holding `4e29` was painted as
//! `399999999999999965732603428864.00`, and `f64::MAX` as 309 digits that no
//! column can show. Such cells are now painted in scientific notation, in the
//! cell, its tooltip and the copyable TSV.

use sealed_surface::{
    CellValue, ClipboardPayload, Column, Frame, FrameRequest, Grid, LicenseLens, Pointer, Row,
    Surface, SurfaceMode, Viewport,
};

fn grid(cells: Vec<CellValue>) -> Grid {
    let rows = cells
        .into_iter()
        .enumerate()
        .map(|(i, c)| Row::new(i as u32, vec![c]))
        .collect();
    Grid::try_new(vec![Column::new(0, "v")], rows).expect("grid")
}

fn render(mode: SurfaceMode, g: &Grid, pointer: Option<Pointer>) -> Frame {
    let mut request = FrameRequest::full(Viewport::window(640, 400));
    request.pointer = pointer;
    Surface::new(mode, LicenseLens::open())
        .render(g, &request)
        .expect("render")
}

fn tsv(frame: &Frame) -> String {
    match &frame.host.clipboard {
        Some(ClipboardPayload::Tsv(s)) => s.clone(),
        other => panic!("expected TSV, got {other:?}"),
    }
}

/// Values at or above 1e16, and the text each one is painted as.
const LARGE: [(f64, &str); 6] = [
    (4e29, "4e29"),
    (-4e29, "-4e29"),
    (1e23, "1e23"),
    (1.23456789e17, "1.23456789e17"),
    (1e16, "1e16"),
    (f64::MAX, "1.7976931348623157e308"),
];

#[test]
fn large_float_cells_paint_like_their_scientific_text() {
    for (v, text) in LARGE {
        for decimals in [0, 2, 8] {
            let number = render(
                SurfaceMode::Sealed,
                &grid(vec![CellValue::float(v, decimals)]),
                None,
            );
            let words = render(
                SurfaceMode::Sealed,
                &grid(vec![CellValue::text(text)]),
                None,
            );
            assert!(
                number.png == words.png,
                "{v:?} with {decimals} decimals is not painted as {text}"
            );
        }
    }
}

#[test]
fn large_float_tooltips_match_their_scientific_text() {
    let pointer = Some(Pointer::new(20, 30));
    for (v, text) in LARGE {
        let number = render(
            SurfaceMode::Sealed,
            &grid(vec![CellValue::float(v, 2)]),
            pointer,
        );
        let words = render(
            SurfaceMode::Sealed,
            &grid(vec![CellValue::text(text)]),
            pointer,
        );
        assert!(number.tooltip_png.is_some(), "pointer missed the cell");
        assert!(
            number.tooltip_png == words.tooltip_png,
            "tooltip for {v:?} is not {text}"
        );
    }
}

#[test]
fn copyable_tsv_writes_large_floats_in_scientific_notation() {
    let g = grid(LARGE.iter().map(|(v, _)| CellValue::float(*v, 2)).collect());
    let copied = tsv(&render(SurfaceMode::Copyable, &g, None));
    let mut lines = copied.lines();
    assert_eq!(lines.next(), Some("v"));
    let got: Vec<&str> = lines.collect();
    let want: Vec<&str> = LARGE.iter().map(|(_, t)| *t).collect();
    assert_eq!(got, want);
}

#[test]
fn floats_below_1e16_keep_their_fixed_decimals() {
    let g = grid(vec![
        CellValue::float(9_007_199_254_740_992.0, 2),
        CellValue::float(1234.5, 2),
        CellValue::float(-0.125, 3),
        CellValue::float(f64::NAN, 2),
        CellValue::float(f64::INFINITY, 2),
    ]);
    let copied = tsv(&render(SurfaceMode::Copyable, &g, None));
    let got: Vec<&str> = copied.lines().skip(1).collect();
    assert_eq!(
        got,
        ["9007199254740992.00", "1234.50", "-0.125", "NaN", "inf"]
    );
}

#[test]
fn large_float_cells_size_their_column_to_the_painted_text() {
    let surface = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    for (v, text) in LARGE {
        let number = surface.metrics(&grid(vec![CellValue::float(v, 2)]));
        let words = surface.metrics(&grid(vec![CellValue::text(text)]));
        assert_eq!(
            number.col_widths, words.col_widths,
            "column width for {v:?}"
        );
    }
}

#[test]
fn large_redacted_floats_stay_redacted() {
    let g = grid(vec![CellValue::float(4e29, 2)]);
    let sealed = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(sealed_surface::AccessTier::Public),
    )
    .render(&g, &FrameRequest::full(Viewport::window(640, 400)))
    .expect("render");
    let audit = sealed.host.audit_text();
    assert!(
        !audit.contains("4e29") && !audit.contains("3999"),
        "{audit:?}"
    );
    let redacted = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(sealed_surface::AccessTier::Public),
    )
    .render(
        &grid(vec![CellValue::float(1.0, 2)]),
        &FrameRequest::full(Viewport::window(640, 400)),
    )
    .expect("render");
    assert!(sealed.png == redacted.png, "redacted large float differs");
}
