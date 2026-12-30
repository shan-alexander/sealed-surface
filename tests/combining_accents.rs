//! Decomposed (NFD) text paints and measures like its precomposed (NFC) form.

use sealed_surface::{
    AccessTier, CellValue, Column, Frame, FrameRequest, Grid, LicenseLens, Pointer, Row, Series,
    SeriesLayout, SeriesPoint, Surface, SurfaceMode, TreeLayout, TreeNode, TypeScale, Viewport,
};

/// (decomposed, precomposed)
const PAIRS: &[(&str, &str)] = &[
    ("=\u{338}", "\u{2260}"),
    ("A\u{300}", "\u{C0}"),
    ("A\u{301}", "\u{C1}"),
    ("A\u{302}", "\u{C2}"),
    ("A\u{303}", "\u{C3}"),
    ("A\u{308}", "\u{C4}"),
    ("A\u{30A}", "\u{C5}"),
    ("C\u{327}", "\u{C7}"),
    ("E\u{300}", "\u{C8}"),
    ("E\u{301}", "\u{C9}"),
    ("E\u{302}", "\u{CA}"),
    ("E\u{308}", "\u{CB}"),
    ("I\u{300}", "\u{CC}"),
    ("I\u{301}", "\u{CD}"),
    ("I\u{302}", "\u{CE}"),
    ("I\u{308}", "\u{CF}"),
    ("N\u{303}", "\u{D1}"),
    ("O\u{300}", "\u{D2}"),
    ("O\u{301}", "\u{D3}"),
    ("O\u{302}", "\u{D4}"),
    ("O\u{303}", "\u{D5}"),
    ("O\u{308}", "\u{D6}"),
    ("S\u{30C}", "\u{160}"),
    ("U\u{300}", "\u{D9}"),
    ("U\u{301}", "\u{DA}"),
    ("U\u{302}", "\u{DB}"),
    ("U\u{308}", "\u{DC}"),
    ("Y\u{301}", "\u{DD}"),
    ("Y\u{308}", "\u{178}"),
    ("Z\u{30C}", "\u{17D}"),
    ("a\u{300}", "\u{E0}"),
    ("a\u{301}", "\u{E1}"),
    ("a\u{302}", "\u{E2}"),
    ("a\u{303}", "\u{E3}"),
    ("a\u{308}", "\u{E4}"),
    ("a\u{30A}", "\u{E5}"),
    ("c\u{327}", "\u{E7}"),
    ("e\u{300}", "\u{E8}"),
    ("e\u{301}", "\u{E9}"),
    ("e\u{302}", "\u{EA}"),
    ("e\u{308}", "\u{EB}"),
    ("i\u{300}", "\u{EC}"),
    ("i\u{301}", "\u{ED}"),
    ("i\u{302}", "\u{EE}"),
    ("i\u{308}", "\u{EF}"),
    ("n\u{303}", "\u{F1}"),
    ("o\u{300}", "\u{F2}"),
    ("o\u{301}", "\u{F3}"),
    ("o\u{302}", "\u{F4}"),
    ("o\u{303}", "\u{F5}"),
    ("o\u{308}", "\u{F6}"),
    ("s\u{30C}", "\u{161}"),
    ("u\u{300}", "\u{F9}"),
    ("u\u{301}", "\u{FA}"),
    ("u\u{302}", "\u{FB}"),
    ("u\u{308}", "\u{FC}"),
    ("y\u{301}", "\u{FD}"),
    ("y\u{308}", "\u{FF}"),
    ("z\u{30C}", "\u{17E}"),
];

fn table(header: &str, text: &str) -> Grid {
    Grid::try_new(
        vec![Column::new(0, header)],
        vec![Row::new(0, vec![CellValue::text(text)])],
    )
    .expect("grid")
}

fn open() -> Surface {
    Surface::new(SurfaceMode::Sealed, LicenseLens::open())
}

fn same(a: &Frame, b: &Frame, what: &str) {
    assert!(a.png == b.png, "{what}: frames differ");
    assert!(a.tooltip_png == b.tooltip_png, "{what}: tooltips differ");
    assert_eq!(a.content_width, b.content_width, "{what}: content width");
}

#[test]
fn decomposed_letters_paint_like_precomposed_ones_in_tables() {
    let surface = open();
    let request = FrameRequest::full(Viewport::window(320, 100)).pointer(Pointer::new(20, 30));
    // Keep each sample below the maximum column width.
    for chunk in PAIRS.chunks(8) {
        let nfd: String = chunk.iter().map(|p| p.0).collect();
        let nfc: String = chunk.iter().map(|p| p.1).collect();
        let a_grid = table(&nfd, &nfd);
        let b_grid = table(&nfc, &nfc);
        assert_eq!(surface.metrics(&a_grid), surface.metrics(&b_grid), "{nfc}");
        let a = surface
            .render(&a_grid, &request.clone().caption(nfd.clone()))
            .expect("nfd");
        let b = surface
            .render(&b_grid, &request.clone().caption(nfc.clone()))
            .expect("nfc");
        assert!(a.tooltip_png.is_some(), "pointer missed the cell");
        same(&a, &b, &nfc);
        assert_eq!(a.viewed, a_grid, "viewed text must stay as given");
    }
}

#[test]
fn accents_stay_with_their_letters_when_clipped_and_scrolled() {
    for scale in [TypeScale::compact(), TypeScale::large()] {
        let mut surface = open();
        surface.set_type_scale(scale);
        let nfd = table(
            "he\u{301}ader",
            "e\u{301}e\u{300}c\u{327}a\u{30a}n\u{303}XYZ",
        );
        let nfc = table("h\u{e9}ader", "\u{e9}\u{e8}\u{e7}\u{e5}\u{f1}XYZ");
        for width in [30, 40, 60, 400] {
            for origin in [0, 3, 8, 15, 30, 60] {
                let mut viewport = Viewport::window(120, 100);
                viewport.origin_x = origin;
                let request = FrameRequest::full(viewport).column_widths(vec![width]);
                let a = surface.render(&nfd, &request).expect("nfd");
                let b = surface.render(&nfc, &request).expect("nfc");
                same(&a, &b, &format!("width {width}, origin {origin}"));
            }
        }
    }
}

#[test]
fn decomposed_text_in_charts_scatters_and_treemaps() {
    let surface = open();
    let request = FrameRequest::full(Viewport::window(320, 180))
        .caption("R\u{e9}sum\u{e9}")
        .pointer(Pointer::new(160, 90));
    let nfd_request = FrameRequest::full(Viewport::window(320, 180))
        .caption("Re\u{301}sume\u{301}")
        .pointer(Pointer::new(160, 90));

    let series = |name: &str| {
        SeriesLayout::try_new(vec![Series::new(
            0,
            name,
            vec![SeriesPoint::new(0.0, 1.0), SeriesPoint::new(1.0, 2.0)],
        )])
        .expect("series")
    };
    let a = series("Zoe\u{308}");
    let b = series("Zo\u{eb}");
    same(
        &a.render(&surface, &nfd_request).expect("nfd"),
        &b.render(&surface, &request).expect("nfc"),
        "series",
    );
    same(
        &a.render_scatter(&surface, &nfd_request).expect("nfd"),
        &b.render_scatter(&surface, &request).expect("nfc"),
        "scatter",
    );

    let tree = |name: &str| {
        TreeLayout::try_new(TreeNode::branch(
            0,
            "root",
            vec![
                TreeNode::leaf(1, name, 3.0),
                TreeNode::leaf(2, "other", 1.0),
            ],
        ))
        .expect("tree")
    };
    let hover = |r: FrameRequest| r.pointer(Pointer::new(30, 60));
    let a = tree("Mala\u{301}ga =\u{338}3")
        .render(&surface, &hover(nfd_request))
        .expect("nfd");
    let b = tree("Mal\u{e1}ga \u{2260}3")
        .render(&surface, &hover(request))
        .expect("nfc");
    assert!(a.tooltip_png.is_some(), "pointer missed the leaf");
    same(&a, &b, "treemap");
}

#[test]
fn unmatched_accents_are_still_painted_as_missing() {
    let surface = open();
    let request = FrameRequest::full(Viewport::window(320, 100)).column_widths(vec![300]);
    let paint = |s: &str| surface.render(&table("sku", s), &request).expect("render");
    // U+4E2D has no glyph and paints the missing box.
    for (input, boxes) in [
        ("\u{301}e", "\u{4e2d}e"),
        ("q\u{301}", "q\u{4e2d}"),
        ("e\u{301}\u{301}", "\u{e9}\u{4e2d}"),
        ("e\u{323}", "e\u{4e2d}"),
        ("e\u{36f}", "e\u{4e2d}"),
        (" \u{301}", " \u{4e2d}"),
    ] {
        same(&paint(input), &paint(boxes), input);
        assert_eq!(
            surface.metrics(&table("sku", input)).col_widths,
            surface.metrics(&table("sku", boxes)).col_widths,
            "{input}"
        );
    }
}

#[test]
fn decomposed_text_keeps_the_leak_contract() {
    let text = "Cafe\u{301} 49.00";
    let grid = table("price", text);
    let request = FrameRequest::full(Viewport::window(320, 100)).pointer(Pointer::new(20, 30));

    let sealed = open().render(&grid, &request).expect("sealed");
    let audit = sealed.host.audit_text();
    assert!(!audit.contains("Caf"), "{audit}");
    assert!(!audit.contains("49.00"), "{audit}");
    assert!(sealed.host.clipboard.is_none());

    let copy = Surface::new(SurfaceMode::Copyable, LicenseLens::open())
        .render(&grid, &request)
        .expect("copy");
    assert!(copy.host.audit_text().contains(text));

    let public = Surface::new(
        SurfaceMode::Copyable,
        LicenseLens::from_tier(AccessTier::Public),
    );
    let hidden = public.render(&grid, &request).expect("hidden");
    let other = public
        .render(&table("price", "Cafe\u{300} 51.00"), &request)
        .expect("other");
    same(&hidden, &other, "hidden");
    assert_eq!(hidden.viewed, other.viewed);
    assert_eq!(hidden.host, other.host);
    assert_eq!(
        public.metrics(&grid),
        public.metrics(&table("price", "Cafe\u{300} 51.00"))
    );
}
