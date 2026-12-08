//! The results table of the PDF report: one line per scale with its numbers, a cut-off bar and
//! its „Einordnung“.
use super::*;

// Table columns: label width, then right edges of raw score, cut-off, norm value; then the
// cut-off bar and the classification, both starting after the last number column.
const T_LABEL: f32 = 175.0;
const T_RAW: f32 = 270.0;
const T_CUT: f32 = 315.0;
const T_NORM: f32 = 368.0;
const T_BAR: f32 = 64.0;

/// `rows` of `r` under the heading `title`. Only an evaluable result gives scores with a cut-off a
/// bar and an „Einordnung“; an invalid one gets neither, as „unauffällig“ would be a finding too.
/// Without norms in the definition or the result, „Einordnung“ reads „auffällig“ or „unauffällig“
/// for every scale with a cut-off; with, it holds the norm band and „über Cut-off“, see [`class`].
pub(super) fn table(d: &mut Doc, r: &Report, rows: &[&ResultRow], title: &str) {
    let colors = &r.colors;
    let valid = r.grading.invalid.is_empty();
    let normed = r.norms.is_some()
        || r.grading
            .rows
            .iter()
            .any(|row| matches!(row, ResultRow::Sum { norm: Some(_), .. }));
    let typical = typical(r.norms.as_ref());
    heading(d, title);
    let cutoff_wording = valid && !normed;
    let norm_column = rows
        .iter()
        .any(|r| matches!(r, ResultRow::Sum { norm: Some(_), .. }));
    let bars = valid
        && rows.iter().any(|r| {
            matches!(
                r,
                ResultRow::Sum {
                    cutoff: Some(_),
                    ..
                }
            )
        });
    let bar_x = if norm_column { T_NORM } else { T_CUT } + 14.0;
    let class_x = if bars { bar_x + T_BAR + 10.0 } else { bar_x };
    let header = |d: &mut Doc| {
        let y = d.y + 11.0;
        let c = d.c();
        ink(c, MUTED);
        text(c, M, y, Font::Bold, 8.0, "Skala");
        right(c, T_RAW, y, Font::Bold, 8.0, "Rohwert");
        right(c, T_CUT, y, Font::Bold, 8.0, "Cut-off");
        if norm_column {
            right(c, T_NORM, y, Font::Bold, 8.0, "Normwert");
        }
        text(c, class_x, y, Font::Bold, 8.0, "Einordnung");
        ink(c, FG);
        d.y += 16.0;
        d.line(M, d.y, W - M, d.y, 0.8, FG);
    };
    header(d);
    // Rows as in the profile: at least `P_ROW` high, content centred, every other row striped.
    let mut stripe = false;
    for row in rows {
        let label = match row {
            ResultRow::Sum { label, .. } | ResultRow::Answer { label, .. } => label,
        };
        let label = wrap(label, Font::Regular, 9.0, T_LABEL - 5.0);
        let (short, answer) = match row {
            ResultRow::Answer { answer, .. } => answer_cell(answer.as_deref().unwrap_or("–")),
            ResultRow::Sum { .. } => (None, vec![]),
        };
        let h = row_height(label.len().max(answer.len()));
        if d.y + h > BOTTOM {
            d.line(M, d.y, W - M, d.y, 0.8, FG);
            d.new_page();
            header(d);
            stripe = false;
        }
        let top = d.y;
        let c = d.c();
        if stripe {
            ink(c, colors.row);
            c.rect(M, H - top - h, W - 2.0 * M, h).fill_nonzero();
            ink(c, FG);
        }
        stripe = !stripe;
        let mid = top + h / 2.0;
        let first = |lines: usize, size: f32| first_baseline(mid, lines, size);
        for (j, l) in label.iter().enumerate() {
            let y = first(label.len(), 9.0) + j as f32 * P_LEADING;
            text(c, M, y, Font::Regular, 9.0, l);
        }
        for (j, l) in answer.iter().enumerate() {
            let y = first(answer.len(), 9.0) + j as f32 * P_LEADING;
            text(c, M + T_LABEL, y, Font::Bold, 9.0, l);
        }
        let base = first(1, 10.0);
        if let Some(short) = short {
            right(c, T_RAW, base, Font::Bold, 10.0, short);
        }
        if let ResultRow::Sum {
            value,
            cutoff,
            over,
            norm,
            ..
        } = row
        {
            right(c, T_RAW, base, Font::Bold, 10.0, &number(*value));
            right(
                c,
                T_CUT,
                base,
                Font::Regular,
                10.0,
                &cutoff.map_or("–".into(), |c| c.to_string()),
            );
            if norm_column {
                right(
                    c,
                    T_NORM,
                    base,
                    Font::Regular,
                    10.0,
                    &norm
                        .as_ref()
                        .map_or("–".into(), |n| format!("{} {}", n.name, n.value)),
                );
            }
            if let (true, Some(cutoff)) = (bars, cutoff) {
                cutoff_bar(c, bar_x, mid - 3.5, meter(*value, *cutoff), *over, colors);
            }
            let (font, color) = if *over {
                (Font::Bold, colors.over)
            } else {
                (Font::Regular, FG)
            };
            let class = match cutoff_wording {
                true => cutoff_class(*cutoff, *over).into(),
                false => class(norm.as_ref(), *over, typical),
            };
            ink(c, color);
            text(
                c,
                class_x,
                base,
                font,
                10.0,
                &fit(&class, font, 10.0, W - M - class_x),
            );
            ink(c, FG);
        }
        d.y += h;
    }
    d.line(M, d.y, W - M, d.y, 0.8, FG);
    if bars && r.legend {
        legend_block(d, &[(Symbol::Bar, BAR_LEGEND.into())], colors);
    }
}

/// A single answer's cell: one that fits the „Rohwert“ column stands right-aligned like the
/// numbers (first), a longer one starts at the column and wraps up to the right margin (second).
fn answer_cell(answer: &str) -> (Option<&str>, Vec<String>) {
    match width(answer, Font::Bold, 10.0) <= T_RAW - M - T_LABEL {
        true => (Some(answer), vec![]),
        false => (None, wrap(answer, Font::Bold, 9.0, W - 2.0 * M - T_LABEL)),
    }
}

/// A score's bar from `x`, `y` (top): the track runs to twice the cut-off, marked at its middle.
/// Over the cut-off the bar takes the „auffällig“ colour, which is also darker in grayscale.
fn cutoff_bar(c: &mut Content, x: f32, y: f32, share: f32, over: bool, colors: &ResultColors) {
    const BAR_H: f32 = 7.0;
    c.save_state().set_parameters(Name(b"Shade"));
    ink(c, colors.bar);
    c.rect(x, H - y - BAR_H, T_BAR, BAR_H).fill_nonzero();
    c.restore_state();
    ink(c, if over { colors.over } else { colors.bar });
    c.rect(x, H - y - BAR_H, T_BAR * share, BAR_H)
        .fill_nonzero();
    line(
        c,
        x + T_BAR / 2.0,
        y - 2.5,
        x + T_BAR / 2.0,
        y + BAR_H + 2.5,
        1.2,
        FG,
    );
    ink(c, FG);
}

/// Share of the bar for `value` with the cut-off at the middle; `meter` in `src/lib/meter.ts`.
/// A cut-off of 0 or less cannot be scaled, so only the side shows.
fn meter(value: f64, cutoff: i64) -> f32 {
    let cutoff = cutoff as f64;
    if cutoff <= 0.0 {
        return match value.partial_cmp(&cutoff) {
            Some(std::cmp::Ordering::Greater) => 1.0,
            Some(std::cmp::Ordering::Equal) => 0.5,
            _ => 0.0,
        };
    }
    (value / (cutoff * 2.0)).clamp(0.0, 1.0) as f32
}

/// The „Einordnung“ of a scale without norms: only scales with a cut-off have one.
fn cutoff_class(cutoff: Option<i64>, over: bool) -> &'static str {
    match (cutoff, over) {
        (None, _) => "",
        (Some(_), true) => "auffällig",
        (Some(_), false) => "unauffällig",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_answers_line_up_with_the_numbers_and_long_ones_wrap_to_the_margin() {
        for short in ["Ja", "Nein", "–", "12345", "unklar"] {
            assert_eq!(answer_cell(short), (Some(short), vec![]), "{short}");
        }
        let long = "Erste Wörter mit 26 Monaten, Zweiwortsätze erst mit drei Jahren; laut Eltern seither unauffällig, Logopädie 2019–2020";
        let (short, lines) = answer_cell(long);
        assert_eq!(short, None);
        assert!(lines.len() > 1, "{lines:?}");
        assert_eq!(lines.join(" "), long);
        // Each line starts at the column and may use the width up to the right margin.
        let room = W - M - (M + T_LABEL);
        assert!(lines.iter().all(|l| width(l, Font::Bold, 9.0) <= room));
        assert!(width(&lines[0], Font::Bold, 9.0) > T_RAW - M - T_LABEL);
    }

    #[test]
    fn bar_puts_the_cutoff_at_the_middle() {
        assert_eq!(meter(5.0, 10), 0.25);
        assert_eq!(meter(10.0, 10), 0.5);
        assert_eq!(meter(30.0, 10), 1.0);
        assert_eq!(meter(-2.0, 10), 0.0);
        assert_eq!(meter(1.0, 0), 1.0);
        assert_eq!(meter(0.0, 0), 0.5);
    }
}
