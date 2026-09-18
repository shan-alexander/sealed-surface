//! Localhost gallery. Hover fetches a **tooltip PNG** (host contract).
//!
//! ```text
//! cargo run --example gallery
//! # open http://127.0.0.1:3939/
//! ```
//!
//! Std only. Binds 3939, then 3940..=3950.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use sealed_surface::{
    AccessTier, Appearance, CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row,
    Series, SeriesLayout, SeriesPoint, Surface, SurfaceMode, TreeLayout, TreeNode, Viewport,
};

#[derive(Clone, Copy)]
enum Kind {
    Table,
    Series,
    Scatter,
    Tree,
}

struct Spec {
    title: &'static str,
    blurb: &'static str,
    kind: Kind,
    appearance: Appearance,
    mode: SurfaceMode,
    lens: LicenseLens,
    viewport: Viewport,
    caption: Option<&'static str>,
    widths: Option<Vec<u32>>,
}

struct Gallery {
    grid: Grid,
    series: SeriesLayout,
    scatter: SeriesLayout,
    tree: TreeLayout,
    specs: BTreeMap<&'static str, Spec>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let gallery = Gallery::build()?;
    let listener = bind_listener()?;
    let addr = listener.local_addr()?;
    println!("sealed-surface gallery → http://{addr}/");
    println!("hover a surface: tooltip is image/png, not JSON");
    println!("Ctrl-C to stop");
    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = std::str::from_utf8(&buf[..n]).unwrap_or("");
        let line = req.lines().next().unwrap_or("");
        let raw = line.split_whitespace().nth(1).unwrap_or("/");
        let (path, query) = split_query(raw);
        route(&gallery, &mut stream, path, query);
    }
    Ok(())
}

fn split_query(raw: &str) -> (&str, &str) {
    match raw.find('?') {
        Some(i) => (&raw[..i], &raw[i + 1..]),
        None => (raw, ""),
    }
}

fn query_u32(query: &str, key: &str) -> Option<u32> {
    for pair in query.split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some(key) {
            return it.next().and_then(|v| v.parse().ok());
        }
    }
    None
}

fn bind_listener() -> Result<TcpListener, Box<dyn std::error::Error>> {
    for p in [3939u16].into_iter().chain(3940..=3950) {
        if let Ok(l) = TcpListener::bind(("127.0.0.1", p)) {
            return Ok(l);
        }
    }
    Err("no free port 3939–3950".into())
}

fn route(g: &Gallery, stream: &mut TcpStream, path: &str, query: &str) {
    if path == "/" || path == "/index.html" {
        let html = index_html(g);
        respond(stream, "text/html; charset=utf-8", html.as_bytes());
        return;
    }
    if let Some(rest) = path.strip_prefix("/i/") {
        let pointer = match (query_u32(query, "x"), query_u32(query, "y")) {
            (Some(x), Some(y)) => Some(Pointer::new(x, y)),
            _ => None,
        };
        if let Some(id) = rest.strip_suffix("/tip.png") {
            match g.tooltip(id, pointer) {
                Ok(Some(png)) => respond(stream, "image/png", &png),
                Ok(None) => respond_status(stream, 204, b""),
                Err(_) => respond_status(stream, 500, b"render"),
            }
            return;
        }
        let id = rest.strip_suffix(".png").unwrap_or(rest);
        match g.frame_png(id, pointer) {
            Ok(png) => respond(stream, "image/png", &png),
            Err(_) => respond_status(stream, 404, b"not found"),
        }
        return;
    }
    respond_status(stream, 404, b"not found");
}

fn respond(stream: &mut TcpStream, ctype: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn respond_status(stream: &mut TcpStream, code: u16, body: &[u8]) {
    let reason = if code == 204 { "No Content" } else { "X" };
    let hdr = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn index_html(g: &Gallery) -> String {
    let mut body = String::from(
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"/>
<title>sealed-surface gallery</title>
<style>
:root { color-scheme: dark; }
body { margin:0; font: 15px/1.4 ui-sans-serif, system-ui, sans-serif;
  background:#0e1116; color:#f2f6fc; }
h1 { font-size:1.4rem; font-weight:600; padding:24px 24px 8px; }
.sub { padding:0 24px 24px; color:#8a93a4; max-width:760px; }
.grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(420px,1fr));
  gap:20px; padding:0 24px 48px; }
figure { margin:0; background:#161b24; border:1px solid #2a3140; border-radius:10px;
  overflow:hidden; }
.stage { position:relative; background:#0e1116; cursor:crosshair; overflow:auto; }
figcaption { padding:10px 12px 14px; }
figcaption strong { display:block; margin-bottom:4px; }
figcaption span { color:#8a93a4; font-size:13px; }
img.surface { display:block; width:auto; max-width:100%; height:auto;
  image-rendering:pixelated; }
img.tip { position:absolute; pointer-events:none; display:none;
  image-rendering:pixelated; z-index:2; box-shadow:0 4px 16px #0008; }
</style></head><body>
<h1>sealed-surface gallery</h1>
<p class="sub">Hover a <em>data cell</em>, <em>plot well</em>, or <em>treemap leaf</em>. Tooltips are
<code>GET /i/…/tip.png?x=&amp;y=</code> → <code>image/png</code> (204 if miss — not JSON,
not SSR). Default type scale is <strong>compact</strong> 5×7.
<code>TypeScale::large()</code> is 2× opt-in (harder on the eyes). Not DRM; not OCR-proof.</p>
<div class="grid">"#,
    );
    for (id, spec) in &g.specs {
        body.push_str(&format!(
            "<figure data-id=\"{id}\"><div class=\"stage\">\
<img class=\"surface\" alt=\"\" src=\"/i/{id}.png\"/>\
<img class=\"tip\" alt=\"\"/></div>\
<figcaption><strong>{}</strong><span>{}</span></figcaption></figure>",
            spec.title, spec.blurb
        ));
    }
    body.push_str(
        r#"</div>
<script>
document.querySelectorAll("figure[data-id]").forEach((fig) => {
  const id = fig.getAttribute("data-id");
  const img = fig.querySelector("img.surface");
  const tip = fig.querySelector("img.tip");
  const toPx = (e) => {
    const r = img.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return null;
    const nw = img.naturalWidth || r.width;
    const nh = img.naturalHeight || r.height;
    const x = Math.floor((e.clientX - r.left) * nw / r.width);
    const y = Math.floor((e.clientY - r.top) * nh / r.height);
    return { x, y, l: e.clientX - r.left + 12, t: e.clientY - r.top + 12 };
  };
  let lastUrl = null;
  let seq = 0;
  let timer = 0;
  const loadTip = (p) => {
    const n = ++seq;
    fetch("/i/" + id + "/tip.png?x=" + p.x + "&y=" + p.y).then((r) => {
      if (n !== seq) return null;
      if (r.status === 204 || !r.ok) { tip.style.display = "none"; return null; }
      return r.blob();
    }).then((b) => {
      if (n !== seq) return;
      if (!b || b.size < 32) { tip.style.display = "none"; return; }
      if (lastUrl) URL.revokeObjectURL(lastUrl);
      lastUrl = URL.createObjectURL(b);
      tip.src = lastUrl;
      tip.style.display = "block";
    }).catch(() => { if (n === seq) tip.style.display = "none"; });
  };
  img.addEventListener("mousemove", (e) => {
    const p = toPx(e);
    if (!p) return;
    tip.style.left = p.l + "px";
    tip.style.top = p.t + "px";
    clearTimeout(timer);
    timer = setTimeout(() => loadTip(p), 24);
  });
  img.addEventListener("mouseleave", () => {
    seq += 1;
    clearTimeout(timer);
    tip.style.display = "none";
    if (lastUrl) { URL.revokeObjectURL(lastUrl); lastUrl = null; }
  });
});
</script>
</body></html>"#,
    );
    body
}

impl Gallery {
    fn build() -> Result<Self, sealed_surface::Error> {
        let grid = demo_grid();
        let series = demo_series()?;
        let scatter = demo_scatter()?;
        let tree = demo_tree()?;
        let vp_table = Viewport::window(520, 220);
        let vp_chart = Viewport::window(640, 280);
        let mut specs = BTreeMap::new();
        let mut add = |id, spec: Spec| {
            specs.insert(id, spec);
        };

        add(
            "table-default",
            Spec {
                title: "Table · default (compact)",
                blurb: "TypeScale::Compact — 5×7, row 18. Hover for PNG tooltip.",
                kind: Kind::Table,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_table,
                caption: None,
                widths: None,
            },
        );
        add(
            "table-large",
            Spec {
                title: "Table · large (2×)",
                blurb: "TypeScale::large() — opt-in; bigger bitmap, more strain.",
                kind: Kind::Table,
                appearance: Appearance::large(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: Viewport::window(640, 280),
                caption: None,
                widths: None,
            },
        );
        add(
            "table-xlarge",
            Spec {
                title: "Table · xlarge (3×)",
                blurb: "TypeScale::xlarge().",
                kind: Kind::Table,
                appearance: Appearance::xlarge(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: Viewport::window(720, 320),
                caption: None,
                widths: None,
            },
        );
        add(
            "table-light",
            Spec {
                title: "Table · light",
                blurb: "Theme::light(), compact glyphs.",
                kind: Kind::Table,
                appearance: Appearance::light(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_table,
                caption: None,
                widths: None,
            },
        );
        add(
            "table-hc",
            Spec {
                title: "Table · high contrast",
                blurb: "Near-white text, strong grid.",
                kind: Kind::Table,
                appearance: Appearance::high_contrast(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_table,
                caption: None,
                widths: None,
            },
        );

        let mut tmp = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
        tmp.set_appearance(Appearance::default());
        let m = tmp.metrics(&grid);
        add(
            "table-scroll",
            Spec {
                title: "Table · scroll_by",
                blurb: "Sticky header; body scrolled three rows.",
                kind: Kind::Table,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_table.scroll_by(0, (m.row_height * 3) as i32, &m),
                caption: None,
                widths: None,
            },
        );
        add(
            "table-resize",
            Spec {
                title: "Table · column resize",
                blurb: "SKU column forced to 220px.",
                kind: Kind::Table,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_table,
                caption: None,
                widths: Some(m.resize_column(0, 220)),
            },
        );
        add(
            "table-copyable",
            Spec {
                title: "Table · copyable",
                blurb: "Same pixels; TSV allowed. Tooltip still PNG.",
                kind: Kind::Table,
                appearance: Appearance::default(),
                mode: SurfaceMode::Copyable,
                lens: LicenseLens::open(),
                viewport: vp_table,
                caption: None,
                widths: None,
            },
        );
        add(
            "table-trial",
            Spec {
                title: "Table · trial lens",
                blurb: "Two clear rows; rest redacted before paint.",
                kind: Kind::Table,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::from_tier(AccessTier::Trial),
                viewport: vp_table,
                caption: None,
                widths: None,
            },
        );
        add(
            "ts-default",
            Spec {
                title: "Timeseries · default",
                blurb: "AA 2px stroke, area fill, nice ticks. Hover the line.",
                kind: Kind::Series,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_chart,
                caption: Some("px / qty"),
                widths: None,
            },
        );
        add(
            "ts-large",
            Spec {
                title: "Timeseries · large type",
                blurb: "Same chart, 2× tick glyphs.",
                kind: Kind::Series,
                appearance: Appearance::large(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_chart,
                caption: Some("large"),
                widths: None,
            },
        );
        add(
            "ts-light",
            Spec {
                title: "Timeseries · light",
                blurb: "Light theme + derived ChartStyle.",
                kind: Kind::Series,
                appearance: Appearance::light(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_chart,
                caption: Some("light"),
                widths: None,
            },
        );
        add(
            "ts-hc",
            Spec {
                title: "Timeseries · high contrast",
                blurb: "Strong grid and series colors.",
                kind: Kind::Series,
                appearance: Appearance::high_contrast(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_chart,
                caption: Some("HC"),
                widths: None,
            },
        );
        add(
            "ts-trial",
            Spec {
                title: "Timeseries · trial lens",
                blurb: "Two samples kept per series.",
                kind: Kind::Series,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::from_tier(AccessTier::Trial),
                viewport: vp_chart,
                caption: Some("trial"),
                widths: None,
            },
        );
        add(
            "sc-default",
            Spec {
                title: "Scatter · default",
                blurb: "Unconnected markers. Same Series type, different encoding.",
                kind: Kind::Scatter,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: vp_chart,
                caption: Some("scatter"),
                widths: None,
            },
        );
        add(
            "sc-trial",
            Spec {
                title: "Scatter · trial lens",
                blurb: "Two points kept per series.",
                kind: Kind::Scatter,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::from_tier(AccessTier::Trial),
                viewport: vp_chart,
                caption: Some("trial"),
                widths: None,
            },
        );
        add(
            "tm-default",
            Spec {
                title: "Treemap · default",
                blurb: "Squarified leaves. Hover a cell for PNG tooltip.",
                kind: Kind::Tree,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: Viewport::window(640, 320),
                caption: Some("catalog"),
                widths: None,
            },
        );
        add(
            "tm-trial",
            Spec {
                title: "Treemap · trial lens",
                blurb: "Two leaves kept; areas reflow.",
                kind: Kind::Tree,
                appearance: Appearance::default(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::from_tier(AccessTier::Trial),
                viewport: Viewport::window(640, 320),
                caption: Some("trial"),
                widths: None,
            },
        );
        add(
            "tm-light",
            Spec {
                title: "Treemap · light",
                blurb: "Same layout, light theme.",
                kind: Kind::Tree,
                appearance: Appearance::light(),
                mode: SurfaceMode::Sealed,
                lens: LicenseLens::open(),
                viewport: Viewport::window(640, 320),
                caption: Some("light"),
                widths: None,
            },
        );

        Ok(Self {
            grid,
            series,
            scatter,
            tree,
            specs,
        })
    }

    fn surface(&self, spec: &Spec) -> Surface {
        let mut s = Surface::new(spec.mode, spec.lens.clone());
        s.set_appearance(spec.appearance);
        s
    }

    fn request(&self, spec: &Spec, pointer: Option<Pointer>) -> FrameRequest {
        let mut req = FrameRequest::full(spec.viewport);
        if let Some(c) = spec.caption {
            req = req.caption(c);
        }
        if let Some(w) = spec.widths.clone() {
            req = req.column_widths(w);
        }
        if let Some(p) = pointer {
            req = req.pointer(p);
        }
        req
    }

    fn frame_png(
        &self,
        id: &str,
        pointer: Option<Pointer>,
    ) -> Result<Vec<u8>, sealed_surface::Error> {
        let spec = self
            .specs
            .get(id)
            .ok_or(sealed_surface::Error::InvalidGrid("unknown card"))?;
        let s = self.surface(spec);
        let req = self.request(spec, pointer);
        let frame = match spec.kind {
            Kind::Table => s.render(&self.grid, &req)?,
            Kind::Series => s.render_series(&self.series, &req)?,
            Kind::Scatter => s.render_scatter(&self.scatter, &req)?,
            Kind::Tree => s.render_tree(&self.tree, &req)?,
        };
        Ok(frame.png)
    }

    fn tooltip(
        &self,
        id: &str,
        pointer: Option<Pointer>,
    ) -> Result<Option<Vec<u8>>, sealed_surface::Error> {
        let Some(p) = pointer else {
            return Ok(None);
        };
        let spec = self
            .specs
            .get(id)
            .ok_or(sealed_surface::Error::InvalidGrid("unknown card"))?;
        let s = self.surface(spec);
        let req = self.request(spec, Some(p));
        let frame = match spec.kind {
            Kind::Table => s.render(&self.grid, &req)?,
            Kind::Series => s.render_series(&self.series, &req)?,
            Kind::Scatter => s.render_scatter(&self.scatter, &req)?,
            Kind::Tree => s.render_tree(&self.tree, &req)?,
        };
        Ok(frame.tooltip_png)
    }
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

fn demo_scatter() -> Result<SeriesLayout, sealed_surface::Error> {
    let mut a = Vec::new();
    let mut b = Vec::new();
    for i in 0..28u32 {
        let t = f64::from(i);
        a.push(SeriesPoint::new(
            6.0 + (t * 0.37).sin() * 5.0 + t * 0.12,
            22.0 + (t * 0.51).cos() * 8.0,
        ));
        b.push(SeriesPoint::new(
            18.0 + (t * 0.29).cos() * 6.0,
            12.0 + (t * 0.41).sin() * 7.0 + t * 0.15,
        ));
    }
    SeriesLayout::try_new(vec![Series::new(0, "a", a), Series::new(1, "b", b)])
}

fn demo_tree() -> Result<TreeLayout, sealed_surface::Error> {
    TreeLayout::try_new(TreeNode::branch(
        0,
        "catalog",
        vec![
            TreeNode::branch(
                1,
                "apparel",
                vec![
                    TreeNode::leaf(2, "shirts", 42.0),
                    TreeNode::leaf(3, "pants", 18.0),
                    TreeNode::leaf(4, "hats", 9.0),
                ],
            ),
            TreeNode::branch(
                5,
                "home",
                vec![
                    TreeNode::leaf(6, "lamps", 21.0),
                    TreeNode::leaf(7, "rugs", 14.0),
                ],
            ),
            TreeNode::leaf(8, "other", 7.0),
        ],
    ))
}
