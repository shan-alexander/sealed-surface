//! Localhost gallery of sealed-surface looks (tables + timeseries).
//!
//! ```text
//! cargo run --example gallery
//! # open http://127.0.0.1:3939/
//! ```
//!
//! Std only. No Axum. Binds 3939, then 3940..=3950.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;

use sealed_surface::{
    AccessTier, Appearance, CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row,
    Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode, TypeScale, Viewport,
};

struct Card {
    title: &'static str,
    blurb: &'static str,
    png: Vec<u8>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cards = build_cards()?;
    let listener = bind_listener()?;
    let addr = listener.local_addr()?;
    println!("sealed-surface gallery → http://{addr}/");
    println!("Ctrl-C to stop");
    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = std::str::from_utf8(&buf[..n]).unwrap_or("");
        let path = req.split_whitespace().nth(1).unwrap_or("/");
        if path == "/" || path == "/index.html" {
            let html = index_html(&cards);
            respond(&mut stream, "text/html; charset=utf-8", html.as_bytes());
        } else if let Some(name) = path.strip_prefix("/i/") {
            let key = name.trim_end_matches(".png");
            if let Some(c) = cards.get(key) {
                respond(&mut stream, "image/png", &c.png);
            } else {
                respond_status(&mut stream, 404, b"not found");
            }
        } else {
            respond_status(&mut stream, 404, b"not found");
        }
    }
    Ok(())
}

fn bind_listener() -> Result<TcpListener, Box<dyn std::error::Error>> {
    for p in [3939u16].into_iter().chain(3940..=3950) {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) {
            return Ok(l);
        }
    }
    Err("no free port 3939–3950".into())
}

fn respond(stream: &mut std::net::TcpStream, ctype: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
}

fn respond_status(stream: &mut std::net::TcpStream, code: u16, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {code} X\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
}

fn index_html(cards: &BTreeMap<&str, Card>) -> String {
    let mut body = String::from(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"/>
<title>sealed-surface gallery</title>
<style>
:root { color-scheme: dark; }
body { margin:0; font: 15px/1.4 ui-sans-serif, system-ui, sans-serif;
  background:#0e1116; color:#f2f6fc; }
h1 { font-size:1.4rem; font-weight:600; padding:24px 24px 8px; }
.sub { padding:0 24px 24px; color:#8a93a4; max-width:720px; }
.grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(420px,1fr));
  gap:20px; padding:0 24px 48px; }
figure { margin:0; background:#161b24; border:1px solid #2a3140; border-radius:10px;
  overflow:hidden; }
figcaption { padding:10px 12px 14px; }
figcaption strong { display:block; margin-bottom:4px; }
figcaption span { color:#8a93a4; font-size:13px; }
img { display:block; width:100%; height:auto; image-rendering:pixelated; background:#0e1116; }
</style></head><body>
<h1>sealed-surface 0.3 gallery</h1>
<p class="sub">Glyph tables and timeseries. Not DRM; not OCR-proof. Values are pixels.
Default look is <code>Appearance::default()</code> (comfortable 2× glyphs). Compact is 0.2.0 pixels.</p>
<div class="grid">"#,
    );
    for (id, c) in cards {
        body.push_str(&format!(
            "<figure><img alt=\"\" src=\"/i/{id}.png\"/><figcaption><strong>{}</strong><span>{}</span></figcaption></figure>",
            c.title, c.blurb
        ));
    }
    body.push_str("</div></body></html>");
    body
}

fn build_cards() -> Result<BTreeMap<&'static str, Card>, sealed_surface::Error> {
    let grid = demo_grid();
    let series = demo_series()?;
    let vp_table = Viewport::window(520, 220);
    let vp_chart = Viewport::window(640, 280);
    let mut out = BTreeMap::new();

    let push = |map: &mut BTreeMap<&str, Card>,
                id: &'static str,
                title: &'static str,
                blurb: &'static str,
                png: Vec<u8>| {
        map.insert(id, Card { title, blurb, png });
    };

    let mut s = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let f = s.render(&grid, &FrameRequest::full(vp_table))?;
    push(
        &mut out,
        "table-default",
        "Table · default (comfortable)",
        "2× 5×7 glyphs, higher-contrast dark theme.",
        f.png,
    );

    s.set_appearance(Appearance::compact());
    let f = s.render(&grid, &FrameRequest::full(vp_table))?;
    push(
        &mut out,
        "table-compact",
        "Table · compact (0.2.0 metrics)",
        "TypeScale::compact() — row height 18.",
        f.png,
    );

    s.set_appearance(Appearance::large());
    let f = s.render(&grid, &FrameRequest::full(Viewport::window(640, 280)))?;
    push(
        &mut out,
        "table-large",
        "Table · large",
        "TypeScale::large() — 3× glyphs.",
        f.png,
    );

    s.set_appearance(Appearance::light());
    let f = s.render(&grid, &FrameRequest::full(vp_table))?;
    push(
        &mut out,
        "table-light",
        "Table · light",
        "Theme::light() via Appearance::light().",
        f.png,
    );

    s.set_appearance(Appearance::high_contrast());
    let f = s.render(&grid, &FrameRequest::full(vp_table))?;
    push(
        &mut out,
        "table-hc",
        "Table · high contrast",
        "Near-white text, strong grid.",
        f.png,
    );

    s.set_appearance(Appearance::default());
    let m = s.metrics(&grid);
    let f = s.render(
        &grid,
        &FrameRequest::full(vp_table.scroll_by(0, (m.row_height * 3) as i32, &m)),
    )?;
    push(
        &mut out,
        "table-scroll",
        "Table · scroll_by",
        "Viewport::scroll_by down three rows; sticky header.",
        f.png,
    );

    let wide = m.resize_column(0, 220);
    let f = s.render(&grid, &FrameRequest::full(vp_table).column_widths(wide))?;
    push(
        &mut out,
        "table-resize",
        "Table · column resize",
        "SKU column forced to 220px.",
        f.png,
    );

    s.set_mode(SurfaceMode::Copyable);
    s.set_appearance(Appearance::default());
    let f = s.render(&grid, &FrameRequest::full(vp_table))?;
    push(
        &mut out,
        "table-copyable",
        "Table · copyable",
        "Same pixels; TSV is allowed (admin).",
        f.png,
    );
    s.set_mode(SurfaceMode::Sealed);

    let mut trial = Surface::new(
        SurfaceMode::Sealed,
        LicenseLens::from_tier(AccessTier::Trial),
    );
    let f = trial.render(&grid, &FrameRequest::full(vp_table))?;
    push(
        &mut out,
        "table-trial",
        "Table · trial lens",
        "Two clear rows; rest Redacted before paint.",
        f.png,
    );

    s.set_appearance(Appearance::default());
    let hit = {
        let mm = s.metrics(&grid);
        Pointer::new(mm.pad + 40, mm.pad + mm.header_height + mm.row_height / 2)
    };
    let f = s.render(&grid, &FrameRequest::full(vp_table).pointer(hit))?;
    push(
        &mut out,
        "table-hover",
        "Table · hover + tooltip",
        "Pointer in pixmap space; tooltip is PNG.",
        f.png,
    );

    s.set_appearance(Appearance::default());
    let f = s.render_series(&series, &FrameRequest::full(vp_chart).caption("px / qty"))?;
    push(
        &mut out,
        "ts-default",
        "Timeseries · default",
        "AA 2px stroke, area fill, nice ticks.",
        f.png,
    );

    let f = s.render_series(
        &series,
        &FrameRequest::full(vp_chart)
            .caption("px / qty")
            .pointer(Pointer::new(320, 140)),
    )?;
    push(
        &mut out,
        "ts-crosshair",
        "Timeseries · crosshair",
        "Nearest sample, glyph ticks, PNG tooltip.",
        f.png,
    );

    s.set_appearance(Appearance::compact());
    let f = s.render_series(&series, &FrameRequest::full(vp_chart).caption("compact"))?;
    push(
        &mut out,
        "ts-compact",
        "Timeseries · compact type",
        "Same chart style, 5×7 ticks.",
        f.png,
    );

    s.set_appearance(Appearance::light());
    let f = s.render_series(&series, &FrameRequest::full(vp_chart).caption("light"))?;
    push(
        &mut out,
        "ts-light",
        "Timeseries · light",
        "Light theme + derived ChartStyle.",
        f.png,
    );

    s.set_appearance(Appearance::high_contrast());
    let f = s.render_series(&series, &FrameRequest::full(vp_chart).caption("HC"))?;
    push(
        &mut out,
        "ts-hc",
        "Timeseries · high contrast",
        "Strong grid and series colors.",
        f.png,
    );

    trial.set_appearance(Appearance::default());
    let f = trial.render_series(&series, &FrameRequest::full(vp_chart).caption("trial"))?;
    push(
        &mut out,
        "ts-trial",
        "Timeseries · trial lens",
        "Two samples kept per series.",
        f.png,
    );

    let _ = TypeScale::comfortable();
    Ok(out)
}

fn demo_grid() -> Grid {
    let mut rows = Vec::new();
    for i in 0..16u32 {
        rows.push(Row::new(
            i,
            vec![
                CellValue::text(format!("SKU-{i:03}")),
                CellValue::float(12.0 + f64::from(i) * 2.15, 2),
                CellValue::int(i64::from(i) * 4 + 3),
            ],
        ));
    }
    Grid::try_new(
        vec![
            Column::new(0, "sku"),
            Column::new(1, "price"),
            Column::new(2, "qty"),
        ],
        rows,
    )
    .expect("grid")
}

fn demo_series() -> Result<SeriesLayout, sealed_surface::Error> {
    let mut px = Vec::new();
    let mut qty = Vec::new();
    for i in 0..48u32 {
        let x = f64::from(i);
        px.push(SeriesPoint::new(
            x,
            40.0 + 14.0 * (x * 0.22).sin() + x * 0.2,
        ));
        qty.push(SeriesPoint::new(x, 10.0 + 4.0 * (x * 0.18).cos()));
    }
    SeriesLayout::try_new(vec![Series::new(0, "px", px), Series::new(1, "qty", qty)])
}
