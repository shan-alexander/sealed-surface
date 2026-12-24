//! Copyable TSV must keep every value in its own cell, whatever the text holds.

use sealed_surface::{
    AccessTier, CellValue, ClipboardPayload, Column, Frame, FrameRequest, Grid, LicenseLens, Row,
    Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode, TreeLayout, TreeNode, Viewport,
};

const AWKWARD: [&str; 6] = [
    "tab\there",
    "line\nbreak",
    "crlf\r\nbreak",
    "3/4\" pipe",
    "\"quoted\"",
    "all\t\"of\"\r\nit",
];

fn tsv(frame: &Frame) -> &str {
    match &frame.host.clipboard {
        Some(ClipboardPayload::Tsv(s)) => s,
        other => panic!("expected TSV, got {other:?}"),
    }
}

/// Quote-aware TSV reader, written independently of the crate's writer.
fn parse(s: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            '\t' if !quoted => row.push(std::mem::take(&mut field)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    assert!(!quoted, "unterminated quote in {s:?}");
    assert!(field.is_empty() && row.is_empty(), "missing final newline");
    rows
}

fn copyable() -> Surface {
    Surface::new(SurfaceMode::Copyable, LicenseLens::open())
}

fn request() -> FrameRequest {
    FrameRequest::full(Viewport::window(640, 400))
}

fn awkward_grid() -> Grid {
    let rows = AWKWARD
        .iter()
        .zip(0u32..)
        .map(|(s, i)| Row::new(i, vec![CellValue::text(*s), CellValue::int(i64::from(i))]))
        .collect();
    Grid::try_new(vec![Column::new(0, "no\tte"), Column::new(1, "qty")], rows).expect("grid")
}

#[test]
fn table_tsv_round_trips_awkward_text() {
    let frame = copyable()
        .render(&awkward_grid(), &request())
        .expect("render");
    let mut want = vec![vec!["no\tte".to_owned(), "qty".to_owned()]];
    want.extend(
        AWKWARD
            .iter()
            .enumerate()
            .map(|(i, s)| vec![(*s).to_owned(), i.to_string()]),
    );
    assert_eq!(parse(tsv(&frame)), want);
}

#[test]
fn plain_table_tsv_is_unchanged() {
    let grid = Grid::try_new(
        vec![Column::new(0, "sku"), Column::new(1, "price")],
        vec![
            Row::new(0, vec![CellValue::text("A, 1"), CellValue::float(49.0, 2)]),
            Row::new(1, vec![CellValue::Empty, CellValue::Redacted]),
        ],
    )
    .expect("grid");
    let frame = copyable().render(&grid, &request()).expect("render");
    assert_eq!(tsv(&frame), "sku\tprice\nA, 1\t49.00\n\t\n");
}

#[test]
fn series_tsv_round_trips_awkward_names() {
    let series = AWKWARD
        .iter()
        .zip(0u32..)
        .map(|(s, i)| Series::new(i, *s, vec![SeriesPoint::new(1.0, 2.0)]))
        .collect();
    let layout = SeriesLayout::try_new(series).expect("series");
    let surface = copyable();
    for frame in [
        layout.render(&surface, &request()).expect("timeseries"),
        layout
            .render_scatter(&surface, &request())
            .expect("scatter"),
    ] {
        let rows = parse(tsv(&frame));
        assert_eq!(rows.len(), AWKWARD.len() + 1);
        for (row, name) in rows[1..].iter().zip(AWKWARD) {
            assert_eq!(row, &[name, "1", "2"]);
        }
    }
}

#[test]
fn treemap_tsv_round_trips_awkward_names() {
    let leaves = AWKWARD
        .iter()
        .zip(1u32..)
        .map(|(s, i)| TreeNode::leaf(i, *s, 3.0))
        .collect();
    let layout = TreeLayout::try_new(TreeNode::branch(0, "root", leaves)).expect("tree");
    let frame = layout.render(&copyable(), &request()).expect("render");
    let rows = parse(tsv(&frame));
    assert_eq!(rows.len(), AWKWARD.len() + 1);
    for (row, name) in rows[1..].iter().zip(AWKWARD) {
        assert_eq!(row, &[name, "3"]);
    }
}

#[test]
fn quoting_never_opens_a_sealed_or_redacted_value() {
    let grid = awkward_grid();
    let sealed = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let frame = sealed.render(&grid, &request()).expect("render");
    assert!(frame.host.clipboard.is_none());
    assert_eq!(frame.host.audit_text(), "");

    let lens = LicenseLens::from_tier(AccessTier::Trial);
    let viewed = lens.apply(&grid);
    let trial = Surface::new(SurfaceMode::Copyable, lens);
    let frame = trial.render(&grid, &request()).expect("render");
    let rows = parse(tsv(&frame));
    assert_eq!(rows.len(), viewed.rows.len() + 1);
    let mut redacted = 0;
    for (row, want) in rows[1..].iter().zip(&viewed.rows) {
        for (field, cell) in row.iter().zip(&want.cells) {
            assert_eq!(field, &cell.copy_str().unwrap_or_default());
            redacted += usize::from(matches!(cell, CellValue::Redacted));
        }
    }
    assert!(redacted > 0, "trial lens should redact part of this grid");
}
