//! Table render timings on large grids. Std only, no benchmark crate.
//!
//! Run with `cargo bench --bench table`. Each line is the median and the
//! fastest of repeated runs. Compare numbers only from the same machine.
//!
//! `render` and `render, host widths` differ only in who supplies the column
//! widths, so the gap between them is the cost of measuring columns.

use std::hint::black_box;
use std::time::{Duration, Instant};

use sealed_surface::{
    CellValue, Column, FrameRequest, Grid, LicenseLens, Pointer, Row, Surface, SurfaceMode,
    Viewport,
};

const MIN_RUNS: usize = 15;
const BUDGET: Duration = Duration::from_millis(600);

/// Catalog-like rows: two text columns, two prices, one count.
fn catalog(n: u32) -> Grid {
    let columns = ["sku", "title", "price", "cost", "qty"]
        .iter()
        .enumerate()
        .map(|(i, h)| Column::new(i as u32, *h))
        .collect();
    let rows = (0..n)
        .map(|i| {
            // Knuth's multiplicative hash: values vary but every run is equal.
            let h = i.wrapping_mul(2_654_435_761);
            Row::new(
                i,
                vec![
                    CellValue::text(format!("SKU-{i:06}")),
                    CellValue::text(format!("Item {}", h % 9_973)),
                    CellValue::float(f64::from(h % 100_000) / 100.0, 2),
                    CellValue::float(f64::from(h % 70_000) / 100.0, 2),
                    CellValue::int(i64::from(h % 5_000)),
                ],
            )
        })
        .collect();
    match Grid::try_new(columns, rows) {
        Ok(grid) => grid,
        Err(e) => panic!("fixture grid: {e}"),
    }
}

fn time<T>(name: &str, rows: u32, mut f: impl FnMut() -> T) {
    black_box(f());
    let mut runs = Vec::with_capacity(256);
    let started = Instant::now();
    while runs.len() < MIN_RUNS || started.elapsed() < BUDGET {
        let t = Instant::now();
        black_box(f());
        runs.push(t.elapsed());
    }
    runs.sort_unstable();
    let us = |d: Duration| d.as_secs_f64() * 1e6;
    println!(
        "{name:<30} {rows:>7} rows  median {:>10.1} us  min {:>10.1} us",
        us(runs[runs.len() / 2]),
        us(runs[0]),
    );
}

fn main() {
    let open = Surface::new(SurfaceMode::Sealed, LicenseLens::open());
    let public = Surface::default();
    for n in [100, 10_000, 50_000] {
        let grid = catalog(n);
        let window = Viewport::window(960, 360);
        let measured = FrameRequest::full(window);
        let widths = open.metrics(&grid).col_widths;
        let hosted = FrameRequest::full(window).column_widths(widths);
        let hover = FrameRequest::full(window).pointer(Pointer { x: 40, y: 60 });

        time("metrics", n, || open.metrics(black_box(&grid)));
        time("metrics, public lens", n, || {
            public.metrics(black_box(&grid))
        });
        time("render", n, || open.render(black_box(&grid), &measured));
        time("render, hover", n, || open.render(black_box(&grid), &hover));
        time("render, host widths", n, || {
            open.render(black_box(&grid), &hosted)
        });
        time("render, public lens", n, || {
            public.render(black_box(&grid), &measured)
        });
        println!();
    }
}
