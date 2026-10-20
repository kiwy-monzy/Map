//! Coach seat-layout: turn a [`RailwayCar`]'s flat seat list into a grid and
//! render it three ways — a structured JSON grid (for a frontend), a "nice"
//! Unicode ASCII map (for a terminal), and an SVG (for the browser/HTML page).

use serde::Serialize;

use crate::models::{RailwayCar, Seat, SeatType};

/// One rendered cell of the coach grid.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    pub row: i64,
    pub column: i64,
    /// None = aisle / empty grid position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat_no: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seat_type: Option<SeatType>,
    pub available: bool,
    pub rotation: i64,
}

/// The full coach layout: a `row_count` × `column_count` grid of cells.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoachLayout {
    pub coach_id: i64,
    pub name: String,
    pub class: String,
    pub row_count: i64,
    pub column_count: i64,
    pub capacity: i64,
    pub available: usize,
    /// Row-major grid: `rows[r][c]`.
    pub rows: Vec<Vec<Cell>>,
}

impl CoachLayout {
    /// Build the grid from a coach, placing each seat at its (row, column).
    pub fn from_car(car: &RailwayCar) -> Self {
        let rows = car.row_count.max(0) as usize;
        let cols = car.column_count.max(0) as usize;

        // Empty grid first (every position an aisle), then drop seats in.
        let mut grid: Vec<Vec<Cell>> = (1..=rows.max(1) as i64)
            .map(|r| {
                (1..=cols.max(1) as i64)
                    .map(|c| Cell {
                        row: r,
                        column: c,
                        seat_no: None,
                        seat_type: None,
                        available: false,
                        rotation: 0,
                    })
                    .collect()
            })
            .collect();

        for seat in &car.seats {
            if let Some(cell) = cell_at_mut(&mut grid, seat) {
                cell.seat_no = if seat.new_seat_no.trim().is_empty() {
                    None
                } else {
                    Some(seat.new_seat_no.clone())
                };
                cell.seat_type = Some(seat.seat_type());
                cell.available = seat.is_available && seat.seat_type().is_bookable();
                cell.rotation = seat.rotation;
            }
        }

        Self {
            coach_id: car.id,
            name: car.name.clone(),
            class: car.railway_car_type.clone(),
            row_count: car.row_count,
            column_count: car.column_count,
            capacity: car.capacity,
            available: car.available_count(),
            rows: grid,
        }
    }

    /// A "nice" Unicode seat map for terminals, with a header + legend.
    ///
    /// ```text
    /// ROYAL CLASS KIOSK  ·  Royal Class  ·  44 seats  ·  12 available
    ///   ┌───────── front ─────────┐
    ///   │  1  2     3  4  5        │
    ///   ...
    /// ```
    pub fn render_ascii(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "{}  ·  {}  ·  {} seats  ·  {} available\n",
            self.name, self.class, self.capacity, self.available
        ));
        out.push_str("  ┌─── front ───┐\n");
        for row in &self.rows {
            out.push_str("  │ ");
            for cell in row {
                let g = match (&cell.seat_type, cell.available) {
                    (None, _) => ' ',                       // aisle
                    (Some(SeatType::Regular), true) => '□', // free
                    (Some(SeatType::Regular), false) => '■',
                    (Some(SeatType::Disabled), true) => '♿',
                    (Some(SeatType::Disabled), false) => '✖',
                    (Some(other), _) => other.glyph(),
                };
                out.push(g);
                out.push(' ');
            }
            out.push_str("│\n");
        }
        out.push_str("  └─── rear ────┘\n");
        out.push_str("  Legend: □ free  ■ taken  ♿ disabled  W wc  L luggage  · cancelled\n");
        out
    }

    /// A self-contained SVG of the coach (used by the HTML viewer / embeds).
    pub fn render_svg(&self) -> String {
        let pad = 16i64;
        let size = 34i64; // cell box
        let gap = 6i64;
        let head = 30i64;
        let w = pad * 2 + self.column_count.max(1) * (size + gap);
        let h = head + pad * 2 + self.row_count.max(1) * (size + gap);

        let mut s = String::new();
        s.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"system-ui,sans-serif\">"
        ));
        // Coach body
        s.push_str(&format!(
            "<rect x=\"4\" y=\"4\" rx=\"18\" ry=\"18\" width=\"{}\" height=\"{}\" fill=\"#0b1220\" stroke=\"#334155\"/>",
            w - 8,
            h - 8
        ));
        s.push_str(&format!(
            "<text x=\"{}\" y=\"22\" fill=\"#94a3b8\" font-size=\"13\">{} — {}</text>",
            pad,
            xml_escape(&self.name),
            xml_escape(&self.class)
        ));

        for (ri, row) in self.rows.iter().enumerate() {
            for (ci, cell) in row.iter().enumerate() {
                if cell.seat_type.is_none() {
                    continue; // aisle
                }
                let x = pad + ci as i64 * (size + gap);
                let y = head + pad + ri as i64 * (size + gap);
                let (fill, stroke) = seat_colors(cell);
                s.push_str(&format!(
                    "<rect x=\"{x}\" y=\"{y}\" width=\"{size}\" height=\"{size}\" rx=\"7\" fill=\"{fill}\" stroke=\"{stroke}\"/>"
                ));
                let label = cell
                    .seat_no
                    .clone()
                    .unwrap_or_else(|| cell.seat_type.map(|t| t.glyph().to_string()).unwrap_or_default());
                s.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" fill=\"#e2e8f0\" font-size=\"11\" text-anchor=\"middle\">{}</text>",
                    x + size / 2,
                    y + size / 2 + 4,
                    xml_escape(&label)
                ));
            }
        }
        s.push_str("</svg>");
        s
    }
}

fn seat_colors(cell: &Cell) -> (&'static str, &'static str) {
    match (cell.seat_type, cell.available) {
        (Some(SeatType::Regular), true) => ("#16a34a", "#22c55e"), // free green
        (Some(SeatType::Regular), false) => ("#7f1d1d", "#b91c1c"), // taken red
        (Some(SeatType::Disabled), true) => ("#2563eb", "#3b82f6"),
        (Some(SeatType::Disabled), false) => ("#1e3a8a", "#1d4ed8"),
        (Some(SeatType::Wc), _) => ("#475569", "#64748b"),
        (Some(SeatType::Luggage), _) => ("#92400e", "#b45309"),
        (Some(SeatType::Cancelled), _) => ("#1f2937", "#374151"),
        _ => ("#334155", "#475569"),
    }
}

fn cell_at_mut<'a>(grid: &'a mut [Vec<Cell>], seat: &Seat) -> Option<&'a mut Cell> {
    let r = usize::try_from(seat.row - 1).ok()?;
    let c = usize::try_from(seat.column - 1).ok()?;
    grid.get_mut(r)?.get_mut(c)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Seat;

    fn seat(row: i64, col: i64, no: &str, type_id: i64, avail: bool) -> Seat {
        Seat {
            id: 0,
            row,
            column: col,
            row_description: row.to_string(),
            column_description: String::new(),
            is_available: avail,
            seat_type_id: type_id,
            seat_type_code: type_id,
            rotation: 0,
            new_seat_no: no.to_string(),
        }
    }

    #[test]
    fn builds_grid_and_counts_available() {
        let car = RailwayCar {
            id: 1,
            standard_capacity: 2,
            disabled_capacity: 0,
            capacity: 2,
            empty_seats: 1,
            row_count: 2,
            column_count: 2,
            is_active: true,
            is_disabled: false,
            name: "Coach 1".into(),
            railway_car_id: 1,
            railway_car_type_id: 1,
            railway_car_type: "Economy".into(),
            has_seat: true,
            order_no: 1,
            seats: vec![
                seat(1, 1, "1", 39, true),
                seat(1, 2, "2", 39, false),
                seat(2, 1, "", 41, false), // WC, not bookable
            ],
        };
        let layout = CoachLayout::from_car(&car);
        assert_eq!(layout.rows.len(), 2);
        assert_eq!(layout.rows[0].len(), 2);
        assert_eq!(layout.available, 1);
        assert!(layout.render_ascii().contains("Coach 1"));
        assert!(layout.render_svg().starts_with("<svg"));
    }
}
