//! Redaction applied **before** paint. Unlicensed scalars are dropped.

use crate::model::{CellValue, ColumnId, Grid};

/// Product-agnostic entitlement bucket. Hosts map their plans onto this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AccessTier {
    /// No sample rows; every data cell is redacted.
    Public,
    /// First two data rows remain; the rest are redacted.
    Trial,
    /// All rows in the supplied grid (caller already filtered columns).
    Subscription,
    /// Same as [`AccessTier::Subscription`] in v0; column carveouts later.
    Pro,
    /// Open lens.
    Enterprise,
    /// Admin / operator: no redaction.
    Open,
}

/// How redacted cells are painted (never with the original scalar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RedactionStyle {
    /// Four middle-dot glyphs.
    Dots,
    /// The word `LOCK`.
    Lock,
}

impl RedactionStyle {
    pub(crate) fn glyph_str(self) -> &'static str {
        match self {
            Self::Dots => "....",
            Self::Lock => "LOCK",
        }
    }
}

/// Row/column policy applied to a [`Grid`] before raster.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LicenseLens {
    /// Inclusive count of leading data rows that keep their values.
    /// `0` redacts every row. `usize::MAX` redacts none (column filter still applies).
    pub sample_clear_rows: usize,
    /// When `Some`, columns not listed become [`CellValue::Redacted`] in every row.
    pub allowed_columns: Option<Vec<ColumnId>>,
    /// Placeholder paint for redacted cells.
    pub style: RedactionStyle,
}

impl LicenseLens {
    /// Lens for a named tier.
    #[must_use]
    pub fn from_tier(tier: AccessTier) -> Self {
        let sample_clear_rows = match tier {
            AccessTier::Public => 0,
            AccessTier::Trial => 2,
            AccessTier::Subscription
            | AccessTier::Pro
            | AccessTier::Enterprise
            | AccessTier::Open => usize::MAX,
        };
        Self {
            sample_clear_rows,
            allowed_columns: None,
            style: RedactionStyle::Dots,
        }
    }

    /// No redaction.
    #[must_use]
    pub fn open() -> Self {
        Self::from_tier(AccessTier::Open)
    }

    /// Restrict to these columns (others become [`CellValue::Redacted`]).
    #[must_use]
    pub fn with_allowed_columns(mut self, ids: Vec<ColumnId>) -> Self {
        self.allowed_columns = Some(ids);
        self
    }

    /// Placeholder glyphs for redacted cells.
    #[must_use]
    pub fn with_style(mut self, style: RedactionStyle) -> Self {
        self.style = style;
        self
    }

    pub(crate) fn column_allowed(&self, id: ColumnId) -> bool {
        match &self.allowed_columns {
            None => true,
            Some(ids) => ids.contains(&id),
        }
    }

    fn cell_clear(&self, row_index: usize, col: ColumnId) -> bool {
        row_index < self.sample_clear_rows && self.column_allowed(col)
    }

    /// Return a grid whose unlicensed cells are [`CellValue::Redacted`].
    /// Original scalars for those cells are not cloned or retained.
    #[must_use]
    pub fn apply(&self, grid: &Grid) -> Grid {
        if self.allowed_columns.is_some() && self.sample_clear_rows.min(grid.rows.len()) > 1 {
            return self.apply_filtered(grid);
        }
        let ncols = grid.columns.len();
        let mut rows = Vec::with_capacity(grid.rows.len());
        for (ri, row) in grid.rows.iter().enumerate() {
            let mut cells = Vec::with_capacity(ncols);
            for (ci, col) in grid.columns.iter().enumerate() {
                if self.cell_clear(ri, col.id) {
                    if let Some(cell) = row.cells.get(ci) {
                        cells.push(cell.clone());
                    } else {
                        cells.push(CellValue::Redacted);
                    }
                } else {
                    cells.push(CellValue::Redacted);
                }
            }
            rows.push(crate::model::Row { id: row.id, cells });
        }
        Grid {
            columns: grid.columns.clone(),
            rows,
        }
    }

    /// Column-filtered lens with at least two rows to copy from. One lookup
    /// per column replaces one lookup per cell.
    fn apply_filtered(&self, grid: &Grid) -> Grid {
        let ncols = grid.columns.len();
        let allowed: Vec<bool> = grid
            .columns
            .iter()
            .map(|col| self.column_allowed(col.id))
            .collect();
        let (clear, hidden) = grid
            .rows
            .split_at(self.sample_clear_rows.min(grid.rows.len()));
        let mut rows = Vec::with_capacity(grid.rows.len());
        for row in clear {
            let mut cells = Vec::with_capacity(ncols);
            for (ci, &allow) in allowed.iter().enumerate() {
                match row.cells.get(ci) {
                    Some(cell) if allow => cells.push(cell.clone()),
                    _ => cells.push(CellValue::Redacted),
                }
            }
            rows.push(crate::model::Row { id: row.id, cells });
        }
        for row in hidden {
            let mut cells = Vec::with_capacity(ncols);
            for _ in 0..ncols {
                cells.push(CellValue::Redacted);
            }
            rows.push(crate::model::Row { id: row.id, cells });
        }
        Grid {
            columns: grid.columns.clone(),
            rows,
        }
    }

    /// Drop unlicensed **points** (index treated as a row). Original y is not kept.
    #[must_use]
    pub fn apply_series(&self, series: &[crate::chart::Series]) -> Vec<crate::chart::Series> {
        series
            .iter()
            .map(|s| crate::chart::Series {
                id: s.id,
                name: s.name.clone(),
                points: s
                    .points
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i < self.sample_clear_rows)
                    .map(|(_, p)| *p)
                    .collect(),
            })
            .collect()
    }
}

impl Default for LicenseLens {
    fn default() -> Self {
        Self::from_tier(AccessTier::Public)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Column, Row};

    /// The per-cell definition: each cell stays only when its row is within
    /// the limit and its column is listed.
    fn reference(lens: &LicenseLens, grid: &Grid) -> Grid {
        let mut out = Grid {
            columns: grid.columns.clone(),
            rows: Vec::new(),
        };
        for (ri, row) in grid.rows.iter().enumerate() {
            let mut cells = Vec::new();
            for (ci, col) in grid.columns.iter().enumerate() {
                let listed = match &lens.allowed_columns {
                    None => true,
                    Some(ids) => ids.contains(&col.id),
                };
                match row.cells.get(ci) {
                    Some(cell) if ri < lens.sample_clear_rows && listed => cells.push(cell.clone()),
                    _ => cells.push(CellValue::Redacted),
                }
            }
            out.rows.push(Row { id: row.id, cells });
        }
        out
    }

    #[test]
    fn apply_matches_the_per_cell_definition() {
        let sample = [
            CellValue::text("ACME-SKU-1"),
            CellValue::float(49.0, 2),
            CellValue::int(3),
            CellValue::Empty,
            CellValue::Redacted,
        ];
        // Column ids need not follow positions, and a host can repeat one.
        for ids in [vec![], vec![4], vec![4, 2, 9], vec![4, 2, 4, 7, 1]] {
            for nrows in [0, 1, 3] {
                for len_offset in [None, Some(0), Some(1), Some(2)] {
                    let columns = ids.iter().map(|&id| Column::new(id, "sku")).collect();
                    let rows = (0..nrows)
                        .map(|ri| {
                            let len = match len_offset {
                                None => ids.len(),
                                Some(0) => 0,
                                Some(1) => ids.len().saturating_sub(1),
                                Some(_) => ids.len() + 1,
                            };
                            Row::new(
                                100 + ri as u32,
                                (0..len)
                                    .map(|ci| sample[(ri + ci) % sample.len()].clone())
                                    .collect(),
                            )
                        })
                        .collect();
                    let grid = Grid { columns, rows };
                    for limit in [0, 1, 2, 3, 4, usize::MAX] {
                        for filter in [
                            None,
                            Some(vec![]),
                            Some(vec![4]),
                            Some(vec![9, 2, 2]),
                            Some(vec![1, 7, 2, 4, 99]),
                            Some(vec![99]),
                        ] {
                            let mut lens = LicenseLens::open();
                            lens.sample_clear_rows = limit;
                            lens.allowed_columns =
                                filter.map(|v| v.into_iter().map(ColumnId).collect());
                            assert_eq!(
                                lens.apply(&grid),
                                reference(&lens, &grid),
                                "{lens:?} on {grid:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
