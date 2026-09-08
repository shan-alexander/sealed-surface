# Examples

```bash
cargo run --example gallery         # http://127.0.0.1:3939/  (all looks)
cargo run --example paint_grid
cargo run --example host_contract
cargo run --example scroll_resize   # clamp / scroll / column resize
cargo run --example timeseries      # ticks, polyline, crosshair, trial lens
```

PNGs land in [`renders/`](renders/):

| File | What it shows |
|---|---|
| `scroll_y0.png` | Virtualized table, origin 0 |
| `scroll_y90.png` | `Viewport::scroll_by(0, 90, &metrics)` |
| `scroll_clamped.png` | `scroll_by` past the end, clamped |
| `resize_sku200.png` | `TableMetrics::resize_column(0, 200)` |
| `ts_sealed.png` | Timeseries, sealed (no host Unicode) |
| `ts_crosshair.png` | Crosshair + glyph ticks |
| `ts_tooltip.png` | Tooltip PNG (not JSON) |
| `ts_copyable.png` | Same pixels; TSV allowed |
| `ts_trial_lens.png` | `AccessTier::Trial` keeps two samples / series |
