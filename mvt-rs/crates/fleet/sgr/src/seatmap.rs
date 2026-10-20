//! Faithful Rust port of the JS `seatLayout.js` renderer — same geometry, same
//! seat numbering, same images — so the output matches the sample exactly, but
//! with no Node/canvas dependency (it emits an SVG instead of a PNG canvas).
//!
//! Geometry mirrored from `SeatLayout.generateSeatImage`:
//! - `seatWidth = 45`, `seatHeight = 40`, `padding = 6`, `titleHeight = 40`.
//! - rows run along **X**, columns along **Y**:
//!   `x = pad + (row-1)*(w+pad)`, `y = titleHeight + pad + (col-1)*(h+pad)`.
//! - regular seats (type 39) are drawn rotated −90° with the column letter on
//!   top and the seat number in a white box below; cancelled (42) are skipped;
//!   luggage/WC/disabled (40/41/43) draw their icon upright.
//! - a two-column legend is drawn under the coach.

use std::sync::OnceLock;

use base64::Engine;

use crate::models::RailwayCar;

const SEAT_W: i64 = 45;
const SEAT_H: i64 = 40;
const PAD: i64 = 6;
const TITLE_H: i64 = 40;
const LEGEND_H: i64 = 180;
const LEGEND_PAD: i64 = 20;

// Embed the exact sample PNGs (copied from SGR-seat-layout-2025/images).
const PNG_AVAILABLE: &[u8] = include_bytes!("../assets/seats/seat-available.png");
const PNG_OCCUPIED: &[u8] = include_bytes!("../assets/seats/seat-occupied.png");
const PNG_DISABLED: &[u8] = include_bytes!("../assets/seats/disabled.png");
const PNG_LUGGAGE: &[u8] = include_bytes!("../assets/seats/luggage.png");
const PNG_WC: &[u8] = include_bytes!("../assets/seats/wc.png");

fn data_uri(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

struct Uris {
    available: String,
    occupied: String,
    disabled: String,
    luggage: String,
    wc: String,
}

fn uris() -> &'static Uris {
    static URIS: OnceLock<Uris> = OnceLock::new();
    URIS.get_or_init(|| Uris {
        available: data_uri(PNG_AVAILABLE),
        occupied: data_uri(PNG_OCCUPIED),
        disabled: data_uri(PNG_DISABLED),
        luggage: data_uri(PNG_LUGGAGE),
        wc: data_uri(PNG_WC),
    })
}

/// Port of JS `nameSeats`: sort by (row, column) then number the regular (39)
/// seats sequentially into `new_seat_no`. Mutates the car's seats in place so a
/// live TRC response (which may lack `newSeatNo`) gets the same labels as the JS.
pub fn name_seats(car: &mut RailwayCar) {
    let mut order: Vec<usize> = (0..car.seats.len()).collect();
    order.sort_by(|&a, &b| {
        let (sa, sb) = (&car.seats[a], &car.seats[b]);
        sa.row.cmp(&sb.row).then(sa.column.cmp(&sb.column))
    });
    let mut n = 1;
    for idx in order {
        if car.seats[idx].seat_type_id == 39 {
            car.seats[idx].new_seat_no = n.to_string();
            n += 1;
        }
    }
}

/// Render the coach exactly like the JS sample, as a standalone SVG string.
pub fn render_coach_svg(car: &RailwayCar) -> String {
    let u = uris();
    let row_count = car.row_count.max(1);
    let column_count = car.column_count.max(1);

    let layout_w = row_count * (SEAT_W + PAD) + PAD;
    let layout_h = column_count * (SEAT_H + PAD) + PAD;
    let width = layout_w.max(300);
    let height = layout_h + LEGEND_H + TITLE_H;

    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\" font-family=\"Arial, sans-serif\">"
    ));
    s.push_str(&format!("<rect width=\"{width}\" height=\"{height}\" fill=\"#FFFFFF\"/>"));

    // Title: "Coach {orderNo}" centered.
    s.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"18\" font-weight=\"bold\" fill=\"black\" text-anchor=\"middle\" dominant-baseline=\"middle\">Coach {}</text>",
        width / 2,
        TITLE_H / 2,
        car.order_no
    ));

    for seat in &car.seats {
        if seat.seat_type_id == 42 {
            continue; // cancelled: not drawn (matches JS `continue`)
        }
        let x = PAD + (seat.row - 1) * (SEAT_W + PAD);
        let y = TITLE_H + PAD + (seat.column - 1) * (SEAT_H + PAD);
        let cx = x + SEAT_W / 2;
        let cy = y + SEAT_H / 2;

        match seat.seat_type_id {
            39 => {
                let href = if seat.is_available { &u.available } else { &u.occupied };
                // Rotate -90° about the seat centre, image drawn h×w (swapped).
                s.push_str(&format!("<g transform=\"translate({cx},{cy}) rotate(-90)\">"));
                s.push_str(&format!(
                    "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"{}\"/>",
                    -SEAT_H / 2,
                    -SEAT_W / 2,
                    SEAT_H,
                    SEAT_W,
                    href
                ));
                // Column letter above, seat number in a white box below.
                s.push_str(&format!(
                    "<text x=\"0\" y=\"-8\" font-size=\"14\" font-weight=\"bold\" fill=\"black\" text-anchor=\"middle\" dominant-baseline=\"middle\">{}</text>",
                    xml_escape(&seat.column_description)
                ));
                s.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"20\" height=\"20\" fill=\"white\"/>",
                    -SEAT_W / 2 + 12,
                    -SEAT_H / 2 + 17
                ));
                s.push_str(&format!(
                    "<text x=\"0\" y=\"8\" font-size=\"14\" font-weight=\"bold\" fill=\"black\" text-anchor=\"middle\" dominant-baseline=\"middle\">{}</text>",
                    xml_escape(&seat.new_seat_no)
                ));
                s.push_str("</g>");
            }
            other => {
                let href = match other {
                    40 => &u.luggage,
                    41 => &u.wc,
                    43 => &u.disabled,
                    _ => continue,
                };
                s.push_str(&format!(
                    "<image x=\"{x}\" y=\"{y}\" width=\"{SEAT_W}\" height=\"{SEAT_H}\" href=\"{href}\"/>"
                ));
            }
        }
    }

    // Separator + legend (mirrors JS drawLegend layout).
    let sep_y = layout_h + TITLE_H + LEGEND_PAD / 2;
    s.push_str(&format!(
        "<line x1=\"0\" y1=\"{sep_y}\" x2=\"{width}\" y2=\"{sep_y}\" stroke=\"#CCCCCC\" stroke-width=\"1\"/>"
    ));
    push_legend(&mut s, LEGEND_PAD, layout_h + TITLE_H + LEGEND_PAD, width - 2 * LEGEND_PAD);

    s.push_str("</svg>");
    s
}

fn push_legend(s: &mut String, start_x: i64, start_y: i64, max_width: i64) {
    let u = uris();
    let icon = 25i64;
    let item_h = 35i64;
    let text_pad = 10i64;
    let col_w = max_width / 2 - 10;

    s.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"16\" font-weight=\"bold\" fill=\"black\" text-anchor=\"middle\" dominant-baseline=\"middle\">Seat Types</text>",
        start_x + max_width / 2,
        start_y
    ));
    let top = start_y + 35;
    let left_x = start_x;
    let right_x = start_x + col_w + 10;

    // (x, y, href, label, rotate)
    let items: [(i64, i64, &str, &str, bool); 5] = [
        (left_x, top, &u.available, "Available Seat", true),
        (left_x, top + item_h, &u.disabled, "Disabled Seat", false),
        (left_x, top + 2 * item_h, &u.wc, "WC", false),
        (right_x, top, &u.occupied, "Occupied Seat", true),
        (right_x, top + item_h, &u.luggage, "Luggage", false),
    ];
    for (x, y, href, label, rotate) in items {
        if rotate {
            s.push_str(&format!(
                "<g transform=\"translate({},{}) rotate(-90)\"><image x=\"{}\" y=\"{}\" width=\"{icon}\" height=\"{icon}\" href=\"{href}\"/></g>",
                x + icon / 2,
                y + icon / 2,
                -icon / 2,
                -icon / 2
            ));
        } else {
            s.push_str(&format!(
                "<image x=\"{x}\" y=\"{y}\" width=\"{icon}\" height=\"{icon}\" href=\"{href}\"/>"
            ));
        }
        s.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"14\" fill=\"black\" dominant-baseline=\"middle\">{}</text>",
            x + icon + text_pad,
            y + icon / 2,
            xml_escape(label)
        ));
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_only_regular_seats_in_row_col_order() {
        let mut car = crate::load_sample_train().unwrap().train_set_railway_cars[0].clone();
        name_seats(&mut car);
        // First regular seat in (row,col) order is numbered "1".
        let mut regs: Vec<_> =
            car.seats.iter().filter(|s| s.seat_type_id == 39).collect();
        regs.sort_by(|a, b| a.row.cmp(&b.row).then(a.column.cmp(&b.column)));
        assert_eq!(regs[0].new_seat_no, "1");
        let svg = render_coach_svg(&car);
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("Coach"));
        assert!(svg.contains("data:image/png;base64,"));
    }
}
