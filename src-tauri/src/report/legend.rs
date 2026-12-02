//! Legends under the result charts, and where the band names go above the profile axis.
use super::*;

/// What a legend line explains, drawn as a small sample before it; `legend` in `src/lib/profile.ts`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Symbol {
    Axis,
    Shade,
    Bands,
    Ring,
    Bar,
}

pub(super) const BAR_LEGEND: &str =
    "Balken: Rohwert im Verhältnis zum Cut-off (senkrechter Strich)";

/// A band name above the axis: drawn from `x`, `w` wide, over the zone centred at `centre`.
pub(super) struct BandLabel<'a> {
    pub(super) text: &'a str,
    pub(super) font: Font,
    pub(super) color: u32,
    pub(super) x: f32,
    pub(super) w: f32,
    pub(super) centre: f32,
    pub(super) lifted: bool,
}

/// Where the band names go, as `(x, lifted)`, given each zone's `(left, right, label width)`. A
/// name that fits its zone is centred in it. The others move to a row above, each centred over its
/// zone as far as its lifted neighbours and the axis ends `lo`..`hi` allow, with a leader down to
/// the zone; none is cut. `placeLabels` in `src/lib/profile.ts`.
pub(super) fn place(zones: &[(f32, f32, f32)], lo: f32, hi: f32) -> Vec<(f32, bool)> {
    const GAP: f32 = 6.0;
    let mut out: Vec<(f32, bool)> = zones
        .iter()
        .map(|&(l, r, w)| ((l + r - w) / 2.0, w > r - l - 2.0))
        .collect();
    let lifted: Vec<usize> = (0..zones.len()).filter(|&i| out[i].1).collect();
    let mut edge = lo;
    for &i in &lifted {
        out[i].0 = out[i].0.max(edge);
        edge = out[i].0 + zones[i].2 + GAP;
    }
    let mut edge = hi;
    for &i in lifted.iter().rev() {
        out[i].0 = out[i].0.min(edge - zones[i].2);
        edge = out[i].0 - GAP;
    }
    out
}

/// Legend lines under a chart, each after a small sample of what it explains.
pub(super) fn legend_block(d: &mut Doc, lines: &[(Symbol, String)], colors: &ResultColors) {
    d.y += 6.0;
    for (symbol, s) in lines {
        for (i, l) in wrap(s, Font::Regular, 8.0, W - 2.0 * M - 22.0)
            .iter()
            .enumerate()
        {
            d.room(11.0);
            if i == 0 {
                let y = d.y + 5.5;
                sample(d.c(), *symbol, M, y, colors);
            }
            d.ink(MUTED);
            d.text(M + 22.0, d.y + 8.5, Font::Regular, 8.0, l);
            d.ink(FG);
            d.y += 11.0;
        }
    }
}

/// A 16 pt wide sample of `symbol` from `x`, centred on `y`, as the chart draws it.
fn sample(c: &mut Content, symbol: Symbol, x: f32, y: f32, colors: &ResultColors) {
    match symbol {
        Symbol::Axis => {}
        Symbol::Shade => {
            c.save_state().set_parameters(Name(b"Shade"));
            ink(c, colors.accent);
            c.rect(x + 2.0, H - y - 4.5, 12.0, 9.0).fill_nonzero();
            c.restore_state();
        }
        Symbol::Bands => {
            c.save_state().set_dash_pattern([3.0, 2.0], 0.0);
            line(c, x + 8.0, y - 4.5, x + 8.0, y + 4.5, 0.8, colors.accent);
            c.restore_state();
        }
        Symbol::Ring => {
            stroke(c, colors.over);
            c.set_line_width(1.2);
            circle(c, x + 8.0, H - y, 4.6).stroke();
            ink(c, colors.dot);
            circle(c, x + 8.0, H - y, 2.6).fill_nonzero();
        }
        Symbol::Bar => {
            c.save_state().set_parameters(Name(b"Shade"));
            ink(c, colors.bar);
            c.rect(x, H - y - 2.5, 16.0, 5.0).fill_nonzero();
            c.restore_state();
            ink(c, colors.bar);
            c.rect(x, H - y - 2.5, 6.0, 5.0).fill_nonzero();
            line(c, x + 8.0, y - 4.5, x + 8.0, y + 4.5, 1.0, FG);
        }
    }
    ink(c, FG);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_names_that_do_not_fit_are_lifted_whole_and_kept_apart() {
        // SRS-2 bands on a T 0–100 axis: „mild“ and „moderat“ get 15 and 25 pt.
        let zones = [
            (218.0, 367.0, 40.0),
            (367.0, 382.0, 16.0),
            (382.0, 407.0, 30.0),
            (407.0, 469.0, 26.0),
        ];
        let placed = place(&zones, 218.0, 469.0);
        let lifted: Vec<bool> = placed.iter().map(|p| p.1).collect();
        assert_eq!(lifted, [false, true, true, false]);
        assert_eq!(placed[0].0, (218.0 + 367.0 - 40.0) / 2.0);
        // The lifted names keep a gap between them and stay over the axis.
        assert!(placed[1].0 + 16.0 + 6.0 <= placed[2].0);
        assert!(placed[1].0 >= 218.0 && placed[2].0 + 30.0 <= 469.0);
        // Crowded at the right end: pushed back left, still apart.
        let zones = [
            (400.0, 460.0, 20.0),
            (460.0, 465.0, 30.0),
            (465.0, 469.0, 30.0),
        ];
        let placed = place(&zones, 218.0, 469.0);
        assert_eq!(placed[2].0, 469.0 - 30.0);
        assert_eq!(placed[1].0, 469.0 - 30.0 - 6.0 - 30.0);
        assert!(!placed[0].1);
    }
}
