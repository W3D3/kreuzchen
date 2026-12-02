//! Printable A4 report of a graded questionnaire: header, a profile chart for normed scales and a
//! result table. In the app's light-theme colours unless the settings choose others, in the
//! standard PDF fonts (nothing embedded).
use kreuzchen_engine::schema::Norms;
use kreuzchen_engine::{Grading, NormValue, ResultRow, number};
use pdf_writer::{Content, Name};
use serde::Deserialize;
use serde_json::Value;
use table::table;
use typeset::*;

mod table;
mod typeset;

#[derive(Deserialize)]
pub struct Report {
    pub title: String,
    /// Date of the evaluation as shown, e.g. `17.11.2026 23:48`.
    pub date: String,
    pub grading: Grading,
    /// Norm tables of the definition, when it is at hand; they span the profile axis.
    pub norms: Option<Norms>,
    #[serde(default)]
    pub colors: ResultColors,
    /// Explain the charts below them; on unless the settings turn it off.
    #[serde(default = "on")]
    pub legend: bool,
}

fn on() -> bool {
    true
}

/// The colours the settings can change, as `0xrrggbb`; the screen derives its own from them.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(from = "Value")]
pub struct ResultColors {
    /// Typical range (the band that holds the mean, or mean ± 1 SD), its labels and the band borders.
    pub accent: u32,
    /// Profile markers.
    pub dot: u32,
    /// Line joining the markers.
    pub line: u32,
    /// Classification of a score over its cut-off, and its bar.
    pub over: u32,
    /// Bar of a score with a cut-off; its track is the same colour, shaded.
    pub bar: u32,
    /// Background of every other profile row.
    pub row: u32,
}

impl Default for ResultColors {
    fn default() -> Self {
        ResultColors {
            accent: ACCENT,
            dot: DANGER,
            line: MUTED,
            over: OVER,
            bar: BAR,
            row: ROW,
        }
    }
}

/// From the frontend: `#rrggbb` per key; a missing or malformed value keeps its default.
impl From<Value> for ResultColors {
    fn from(v: Value) -> Self {
        let d = ResultColors::default();
        let pick = |key: &str, default: u32| {
            v.get(key)
                .and_then(Value::as_str)
                .and_then(hex)
                .unwrap_or(default)
        };
        ResultColors {
            accent: pick("accent", d.accent),
            dot: pick("dot", d.dot),
            line: pick("line", d.line),
            over: pick("over", d.over),
            bar: pick("bar", d.bar),
            row: pick("row", d.row),
        }
    }
}

fn hex(s: &str) -> Option<u32> {
    let h = s.strip_prefix('#')?;
    let ok = h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| u32::from_str_radix(h, 16).expect("six hex digits"))
}

pub fn pdf(r: &Report) -> Vec<u8> {
    let g = &r.grading;
    let mut d = Doc {
        pages: vec![page()],
        y: M,
    };
    header(&mut d, r);
    verdict(&mut d, g, &r.colors);
    // An invalid result gets no profile: plotted norm values would read as a finding.
    let profile = Profile::new(r).filter(|_| g.invalid.is_empty());
    let rest: Vec<&ResultRow> = g
        .rows
        .iter()
        .filter(|row| {
            profile
                .as_ref()
                .is_none_or(|p| !p.rows.iter().any(|m| m.id == row_id(row)))
        })
        .collect();
    if let Some(p) = &profile {
        p.draw(&mut d, r.legend);
    }
    if !rest.is_empty() {
        // Beside a profile, the table holds what it leaves out.
        let title = match profile {
            Some(_) => "Weitere Skalen",
            None => "Ergebnisse",
        };
        table(&mut d, r, &rest, title);
    }

    let footer = match g.fields.iter().find(|f| f.id == "subject_id") {
        Some(k) => format!("{} · {}", r.title, k.value),
        None => r.title.clone(),
    };
    finish(d.pages, &r.title, &footer)
}

/// Title, then the date and session fields as a label/value grid.
fn header(d: &mut Doc, r: &Report) {
    let g = &r.grading;
    for line in wrap(&r.title, Font::Bold, 18.0, W - 2.0 * M) {
        d.y += 18.0;
        d.text(M, d.y, Font::Bold, 18.0, &line);
        d.y += 4.0;
    }
    d.y += 8.0;
    let mut meta = vec![("Datum der Auswertung", r.date.as_str())];
    meta.extend(
        g.fields
            .iter()
            .map(|f| (f.label.as_str(), f.value.as_str())),
    );
    if let Some(k) = g.fields.iter().position(|f| f.id == "subject_id") {
        meta.swap(0, k + 1);
    }
    let col = (W - 2.0 * M) / 3.0;
    for row in meta.chunks(3) {
        for (i, (label, value)) in row.iter().enumerate() {
            let x = M + i as f32 * col;
            d.ink(MUTED);
            d.text(
                x,
                d.y + 9.0,
                Font::Regular,
                8.0,
                &fit(label, Font::Regular, 8.0, col - 10.0),
            );
            d.ink(FG);
            d.text(
                x,
                d.y + 22.0,
                Font::Bold,
                11.0,
                &fit(value, Font::Bold, 11.0, col - 10.0),
            );
        }
        d.y += 30.0;
    }
    d.y += 4.0;
    d.line(M, d.y, W - M, d.y, 0.8, FG);
    d.y += 8.0;
}

/// Warnings, then the verdict or why there is none, rules and missing answers. A verdict from a
/// met rule takes the „auffällig“ colour, as on screen.
fn verdict(d: &mut Doc, g: &Grading, colors: &ResultColors) {
    if !g.caveats.is_empty() {
        label(d, OVER, "WARNUNGEN");
        bullets(d, Font::Regular, FG, &g.caveats);
        d.y += 8.0;
    }
    if !g.invalid.is_empty() {
        label(d, DANGER, "NICHT AUSWERTBAR");
        bullets(d, Font::Bold, DANGER, &g.invalid);
        let note = "Die Werte unten sind nicht interpretierbar.";
        d.room(15.0);
        d.text(M, d.y + 11.0, Font::Regular, 10.0, note);
        d.y += 21.0;
    } else if let Some(v) = &g.verdict {
        d.ink(MUTED);
        d.text(M, d.y + 10.0, Font::Regular, 8.0, "ERGEBNIS");
        d.ink(match g.rules.iter().any(|rule| rule.met) {
            true => colors.over,
            false => FG,
        });
        d.text(
            M,
            d.y + 27.0,
            Font::Bold,
            16.0,
            &fit(v, Font::Bold, 16.0, W - 2.0 * M),
        );
        d.ink(FG);
        d.y += 34.0;
    }
    for rule in &g.rules {
        d.room(15.0);
        let f = if rule.met && g.invalid.is_empty() {
            Font::Bold
        } else {
            Font::Regular
        };
        let state = if rule.met {
            "erfüllt"
        } else {
            "nicht erfüllt"
        };
        d.text(M, d.y + 11.0, f, 10.0, &format!("{}: {state}", rule.label));
        d.y += 15.0;
    }
    if g.missing == 0 {
        return;
    }
    let missing = format!(
        "Fehlende Antworten: {} (Fragen {})",
        g.missing,
        g.missing_items.join(", ")
    );
    for l in wrap(&missing, Font::Regular, 10.0, W - 2.0 * M) {
        d.room(14.0);
        d.text(M, d.y + 11.0, Font::Regular, 10.0, &l);
        d.y += 14.0;
    }
}

/// A small caps label like „ERGEBNIS“, in `color`.
fn label(d: &mut Doc, color: u32, s: &str) {
    d.room(30.0);
    d.ink(color);
    d.text(M, d.y + 10.0, Font::Bold, 8.0, s);
    d.ink(FG);
    d.y += 14.0;
}

/// Wrapped bullet points in `color`.
fn bullets(d: &mut Doc, font: Font, color: u32, items: &[String]) {
    for c in items {
        for (i, l) in wrap(c, font, 10.0, W - 2.0 * M - 12.0).iter().enumerate() {
            d.room(14.0);
            d.ink(color);
            if i == 0 {
                d.text(M, d.y + 11.0, font, 10.0, "•");
            }
            d.text(M + 12.0, d.y + 11.0, font, 10.0, l);
            d.ink(FG);
            d.y += 14.0;
        }
    }
}

fn heading(d: &mut Doc, s: &str) {
    d.y += 16.0;
    d.room(60.0);
    d.text(M, d.y + 12.0, Font::Bold, 12.0, s);
    d.y += 20.0;
}

/// The normed result rows as a profile sheet: one tall row per scale with its name and values
/// beside a shared norm axis, a marker at each norm value and the markers joined top to bottom.
/// The typical range is shaded; the norm bands are labelled above the axis.
struct Profile<'a> {
    name: String,
    rows: Vec<Mark<'a>>,
    axis: Axis,
    middle: Option<[i64; 3]>,
    /// The norm bands clipped to the axis, as `(lo, hi, label)` with both ends inclusive.
    bands: Vec<(i64, i64, &'a str)>,
    /// The shaded range: the band that holds the mean, or else mean ± 1 SD.
    shade: Option<(i64, i64)>,
    /// Label of the band that holds the scale mean; see [`class`].
    typical: Option<&'a str>,
    /// Whether any row has a band or is over its cut-off, i.e. needs the „Einordnung“ column.
    classified: bool,
    colors: ResultColors,
}

/// A profile row; `norm` is `None` when the raw score is below the table.
struct Mark<'a> {
    id: &'a str,
    label: &'a str,
    value: f64,
    cutoff: Option<i64>,
    over: bool,
    norm: Option<&'a NormValue>,
}

fn row_id(row: &ResultRow) -> &str {
    match row {
        ResultRow::Sum { id, .. } | ResultRow::Answer { id, .. } => id,
    }
}

// Profile columns: wrapped label, values (norm value over raw score), axis, classification.
const P_LABEL: f32 = 116.0;
const P_VALUE: f32 = 204.0;
const P_AXIS: f32 = 218.0;
const P_CLASS: f32 = 62.0;
const P_ROW: f32 = 26.0;
const P_HEAD: f32 = 26.0;
const P_LEADING: f32 = 10.5;
/// Extra head room for band names lifted above their zone, see [`place`].
const P_LIFT: f32 = 11.0;

/// Height of a profile or table row whose tallest cell has `lines` lines.
fn row_height(lines: usize) -> f32 {
    P_ROW.max(lines as f32 * P_LEADING + 9.0)
}

/// Baseline of the first of `lines` lines in `size` pt, the block centred on `mid`.
fn first_baseline(mid: f32, lines: usize, size: f32) -> f32 {
    mid - lines as f32 * P_LEADING / 2.0 + size * 0.8 + 0.5
}

/// What a legend line explains, drawn as a small sample before it; `legend` in `src/lib/profile.ts`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Symbol {
    Axis,
    Shade,
    Bands,
    Ring,
    Bar,
}

const BAR_LEGEND: &str = "Balken: Rohwert im Verhältnis zum Cut-off (senkrechter Strich)";

/// A band name above the axis: drawn from `x`, `w` wide, over the zone centred at `centre`.
struct BandLabel<'a> {
    text: &'a str,
    font: Font,
    color: u32,
    x: f32,
    w: f32,
    centre: f32,
    lifted: bool,
}

/// A profile row laid out: wrapped label and classification, and the row height.
struct Laid<'a> {
    mark: &'a Mark<'a>,
    label: Vec<String>,
    class: Vec<String>,
    h: f32,
}

impl<'a> Profile<'a> {
    fn new(r: &'a Report) -> Option<Self> {
        // With the tables, every scale that has one; without, the rows that carry a norm value.
        let rows: Vec<Mark> = r
            .grading
            .rows
            .iter()
            .filter_map(|row| match row {
                ResultRow::Sum {
                    id,
                    label,
                    value,
                    cutoff,
                    over,
                    norm,
                } => {
                    let normed = r
                        .norms
                        .as_ref()
                        .map_or(norm.is_some(), |n| n.tables.contains_key(id));
                    normed.then_some(Mark {
                        id,
                        label,
                        value: *value,
                        cutoff: *cutoff,
                        over: *over,
                        norm: norm.as_ref(),
                    })
                }
                ResultRow::Answer { .. } => None,
            })
            .collect();
        let name = match &r.norms {
            Some(n) => n.name.clone(),
            None => rows.iter().find_map(|m| m.norm.map(|n| n.name.clone()))?,
        };
        let middle = middle(&name);
        let mut values: Vec<i64> = rows
            .iter()
            .filter_map(|m| m.norm.map(|n| n.value))
            .collect();
        match &r.norms {
            Some(n) => {
                // Table ends far from the mean (SRS-2: T 0–96) would squeeze the bands; the
                // scores themselves always stay on the axis.
                let near = |v: &i64| {
                    middle
                        .is_none_or(|[lo, m, _]| (m - 3 * (m - lo)..=m + 4 * (m - lo)).contains(v))
                };
                let tables = rows.iter().filter_map(|m| n.tables.get(m.id));
                values.extend(tables.flat_map(|t| t.values().copied()).filter(near));
            }
            // Saved result whose definition is gone or changed: the values and the middle range.
            None => values.extend(middle.iter().flatten().copied()),
        }
        let axis = axis(values)?;
        let typical = typical(r.norms.as_ref());
        let clip = |lo: i64, hi: i64| {
            let (lo, hi) = (lo.max(axis.lo), hi.min(axis.hi));
            (lo <= hi).then_some((lo, hi))
        };
        let bands: Vec<(i64, i64, &str)> = r
            .norms
            .iter()
            .flat_map(|n| {
                n.bands.iter().enumerate().filter_map(|(i, b)| {
                    let next = n.bands.get(i + 1).map_or(i64::MAX, |next| next.from - 1);
                    clip(b.from, next).map(|(lo, hi)| (lo, hi, b.label.as_str()))
                })
            })
            .collect();
        let shade = bands
            .iter()
            .find(|b| Some(b.2) == typical)
            .map(|b| (b.0, b.1))
            .or_else(|| middle.and_then(|m| clip(m[0], m[2])));
        let classified = rows
            .iter()
            .any(|m| !class(m.norm, m.over, typical).is_empty());
        Some(Profile {
            name,
            rows,
            axis,
            middle,
            bands,
            shade,
            typical,
            classified,
            colors: r.colors,
        })
    }

    fn axis_end(&self) -> f32 {
        if self.classified {
            W - M - P_CLASS - 14.0
        } else {
            W - M
        }
    }

    /// Height of the column titles and axis labels; band names take a line of their own, and
    /// one more when some are lifted.
    fn head(&self) -> f32 {
        match (
            self.bands.is_empty(),
            self.band_labels().iter().any(|b| b.lifted),
        ) {
            (true, _) => P_HEAD,
            (false, false) => P_HEAD + 12.0,
            (false, true) => P_HEAD + 12.0 + P_LIFT,
        }
    }

    /// The band names, the typical one regular and muted, the others bold.
    fn band_labels(&self) -> Vec<BandLabel<'a>> {
        let half = self.half();
        let labels: Vec<_> = self
            .bands
            .iter()
            .map(|&(lo, hi, text)| {
                let (font, color) = match Some(text) == self.typical {
                    true => (Font::Regular, MUTED),
                    false => (Font::Bold, FG),
                };
                let zone = (self.x(lo) - half, self.x(hi) + half);
                (text, font, color, zone, width(text, font, 7.5))
            })
            .collect();
        let zones: Vec<_> = labels.iter().map(|l| (l.3.0, l.3.1, l.4)).collect();
        labels
            .iter()
            .zip(place(&zones, P_AXIS, self.axis_end()))
            .map(|(&(text, font, color, (l, r), w), (x, lifted))| BandLabel {
                text,
                font,
                color,
                x,
                w,
                centre: (l + r) / 2.0,
                lifted,
            })
            .collect()
    }

    /// The legend lines that apply to this profile.
    fn legend(&self) -> Vec<(Symbol, String)> {
        let axis = match self.middle {
            Some([lo, m, _]) => format!(
                "Achse: {}-Werte (Mittelwert m = {m}, Standardabweichung s = {})",
                self.name,
                m - lo
            ),
            None => format!("Achse: {}-Werte", self.name),
        };
        let mut lines = vec![(Symbol::Axis, axis)];
        if self.shade.is_some() {
            let range = match self
                .typical
                .filter(|t| self.bands.iter().any(|b| b.2 == *t))
            {
                Some(t) => format!("Normbereich „{t}“"),
                None => "-s bis +s".into(),
            };
            lines.push((
                Symbol::Shade,
                format!("Schattiert: typischer Bereich ({range})"),
            ));
        }
        if self.bands.len() > 1 {
            let names: Vec<&str> = self.bands.iter().map(|b| b.2).collect();
            lines.push((
                Symbol::Bands,
                format!(
                    "Gestrichelt: Grenzen der Normbereiche ({})",
                    names.join(", ")
                ),
            ));
        }
        if self.rows.iter().any(|m| m.over && m.norm.is_some()) {
            lines.push((Symbol::Ring, "Ring: über dem Cut-off".into()));
        }
        lines
    }

    /// Half the width of one norm value's cell.
    fn half(&self) -> f32 {
        (self.axis_end() - P_AXIS) / (self.axis.hi - self.axis.lo + 1) as f32 / 2.0
    }

    fn x(&self, v: i64) -> f32 {
        P_AXIS + (v - self.axis.lo) as f32 * 2.0 * self.half() + self.half()
    }

    fn draw(&self, d: &mut Doc, legend: bool) {
        heading(d, &format!("Profil ({}-Werte)", self.name));
        let laid: Vec<Laid> = self
            .rows
            .iter()
            .map(|mark| {
                let label = wrap(mark.label, Font::Regular, 9.0, P_LABEL);
                let class = match self.classified {
                    true => wrap(
                        &class(mark.norm, mark.over, self.typical),
                        Font::Regular,
                        8.0,
                        P_CLASS,
                    ),
                    false => vec![],
                };
                let h = row_height(label.len().max(class.len()));
                Laid {
                    mark,
                    label,
                    class,
                    h,
                }
            })
            .collect();
        let mut rest = &laid[..];
        while !rest.is_empty() {
            d.room(self.head() + rest[0].h);
            let top = d.y + self.head();
            let (mut n, mut bottom) = (0, top);
            while n < rest.len() && (n == 0 || bottom + rest[n].h <= BOTTOM) {
                bottom += rest[n].h;
                n += 1;
            }
            let (part, next) = rest.split_at(n);
            rest = next;
            self.segment(d.c(), part, top, bottom);
            d.y = bottom;
            if !rest.is_empty() {
                d.new_page();
            }
        }
        if legend {
            legend_block(d, &self.legend(), &self.colors);
        }
    }

    /// Rows `top`..`bottom` of one page, with the column titles and axis labels above them.
    fn segment(&self, c: &mut Content, rows: &[Laid], top: f32, bottom: f32) {
        let half = self.half();
        let ticks = (self.axis.lo..=self.axis.hi).step_by(self.axis.step as usize);

        // Alternating row backgrounds under everything else.
        let mut y = top;
        for (i, row) in rows.iter().enumerate() {
            if i % 2 == 1 {
                ink(c, self.colors.row);
                c.rect(M, H - y - row.h, W - 2.0 * M, row.h).fill_nonzero();
            }
            y += row.h;
        }

        // Typical range, translucent so the stripes show through.
        if let Some((lo, hi)) = self.shade {
            c.save_state().set_parameters(Name(b"Shade"));
            ink(c, self.colors.accent);
            c.rect(
                self.x(lo) - half,
                H - bottom,
                self.x(hi) - self.x(lo) + 2.0 * half,
                bottom - top,
            )
            .fill_nonzero();
            c.restore_state();
        }

        // Band borders dashed; each band named above its range, or lifted with a leader.
        for &(lo, _, _) in self.bands.iter().skip(1) {
            let l = self.x(lo) - half;
            c.save_state().set_dash_pattern([3.0, 2.0], 0.0);
            line(c, l, top, l, bottom, 0.8, self.colors.accent);
            c.restore_state();
        }
        let row = top - 27.0;
        for b in self.band_labels() {
            ink(c, b.color);
            if b.lifted {
                text(c, b.x, row - P_LIFT, b.font, 7.5, b.text);
                let from = (b.x + b.w / 2.0, row - P_LIFT + 2.5);
                line(c, from.0, from.1, b.centre, row - 1.5, 0.5, MUTED);
            } else {
                text(c, b.x, row, b.font, 7.5, b.text);
            }
        }

        // Mean ± 1 SD labelled above the axis, the mean as a line.
        if let Some(mid) = self.middle {
            ink(c, self.colors.accent);
            for (v, s) in mid.iter().zip(["-s", "m", "+s"]) {
                if (self.axis.lo..=self.axis.hi).contains(v) {
                    let x = self.x(*v) - width(s, Font::Bold, 8.0) / 2.0;
                    text(c, x, top - 15.0, Font::Bold, 8.0, s);
                }
            }
            if (self.axis.lo..=self.axis.hi).contains(&mid[1]) {
                line(
                    c,
                    self.x(mid[1]),
                    top,
                    self.x(mid[1]),
                    bottom,
                    0.8,
                    self.colors.accent,
                );
            }
        }

        // Grid, frame, titles.
        for v in ticks.clone() {
            if Some(v) != self.middle.map(|m| m[1]) {
                line(c, self.x(v), top, self.x(v), bottom, 0.5, LINE);
            }
        }
        ink(c, MUTED);
        for v in ticks {
            let s = v.to_string();
            text(
                c,
                self.x(v) - width(&s, Font::Regular, 7.5) / 2.0,
                top - 4.0,
                Font::Regular,
                7.5,
                &s,
            );
        }
        text(c, M, top - 4.0, Font::Bold, 8.0, "Skala");
        right(
            c,
            P_VALUE,
            top - 4.0,
            Font::Bold,
            8.0,
            &fit(&self.name, Font::Bold, 8.0, P_VALUE - M - P_LABEL - 4.0),
        );
        if self.classified {
            text(c, W - M - P_CLASS, top - 4.0, Font::Bold, 8.0, "Einordnung");
        }
        line(c, M, top, W - M, top, 0.8, FG);
        line(c, M, bottom, W - M, bottom, 0.8, FG);

        // Row content; each block is centred vertically in its row.
        let mut points = Vec::new();
        let mut y = top;
        for row in rows {
            let mid = y + row.h / 2.0;
            let first = |lines: usize, size: f32| first_baseline(mid, lines, size);
            ink(c, FG);
            for (j, l) in row.label.iter().enumerate() {
                text(
                    c,
                    M,
                    first(row.label.len(), 9.0) + j as f32 * P_LEADING,
                    Font::Regular,
                    9.0,
                    l,
                );
            }
            let m = row.mark;
            match m.norm {
                Some(n) => {
                    right(c, P_VALUE, mid, Font::Bold, 10.5, &n.value.to_string());
                    points.push(Some((
                        self.x(n.value.clamp(self.axis.lo, self.axis.hi)),
                        mid,
                        m.over,
                    )));
                }
                None => {
                    right(c, P_VALUE, mid, Font::Regular, 10.5, "–");
                    points.push(None);
                }
            }
            ink(c, MUTED);
            right(
                c,
                P_VALUE,
                mid + 9.5,
                Font::Regular,
                7.5,
                &match m.cutoff {
                    Some(c) => format!("RW {} / {c}", number(m.value)),
                    None => format!("RW {}", number(m.value)),
                },
            );
            let (font, color) = if m.over {
                (Font::Bold, self.colors.over)
            } else {
                (Font::Regular, FG)
            };
            ink(c, color);
            for (j, l) in row.class.iter().enumerate() {
                text(
                    c,
                    W - M - P_CLASS,
                    first(row.class.len(), 8.0) + j as f32 * P_LEADING,
                    font,
                    8.0,
                    l,
                );
            }
            y += row.h;
        }

        // The profile line, then the markers on top.
        stroke(c, self.colors.line);
        c.set_line_width(1.2);
        for pair in points.windows(2) {
            if let [Some(a), Some(b)] = pair {
                c.move_to(a.0, H - a.1).line_to(b.0, H - b.1).stroke();
            }
        }
        // A score over its cut-off gets a ring and a larger marker, not only another colour.
        stroke(c, self.colors.over);
        c.set_line_width(1.4);
        for &(x, y, _) in points.iter().flatten().filter(|p| p.2) {
            circle(c, x, H - y, 7.0).stroke();
        }
        ink(c, self.colors.dot);
        stroke(c, WHITE);
        c.set_line_width(0.9);
        for &(x, y, over) in points.iter().flatten() {
            circle(c, x, H - y, if over { 4.4 } else { 3.8 }).fill_nonzero_and_stroke();
        }
        ink(c, FG);
    }
}

/// Where the band names go, as `(x, lifted)`, given each zone's `(left, right, label width)`. A
/// name that fits its zone is centred in it. The others move to a row above, each centred over its
/// zone as far as its lifted neighbours and the axis ends `lo`..`hi` allow, with a leader down to
/// the zone; none is cut. `placeLabels` in `src/lib/profile.ts`.
fn place(zones: &[(f32, f32, f32)], lo: f32, hi: f32) -> Vec<(f32, bool)> {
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
fn legend_block(d: &mut Doc, lines: &[(Symbol, String)], colors: &ResultColors) {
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

/// The „Einordnung“ column: the norm band and whether the score is over its cut-off. Bands
/// other than the `typical` one read as a degree of expression.
fn class(norm: Option<&NormValue>, over: bool, typical: Option<&str>) -> String {
    let mut parts: Vec<String> = norm
        .and_then(|n| n.band.as_deref())
        .map(|b| match typical {
            Some(t) if t != b => degree(b),
            _ => b.to_string(),
        })
        .into_iter()
        .collect();
    if over {
        parts.push("über Cut-off".into());
    }
    parts.join(", ")
}

/// Label of the norm band that holds the scale mean, when the bands and the mean are known.
fn typical(norms: Option<&Norms>) -> Option<&str> {
    let n = norms?;
    let [_, mean, _] = middle(&n.name)?;
    let band = n.bands.iter().rev().find(|b| mean >= b.from)?;
    Some(&band.label)
}

/// A band label as a degree of expression: „mild“ → „milde Ausprägung“.
fn degree(label: &str) -> String {
    let stem = match label.strip_suffix("hoch") {
        Some(head) => format!("{head}hoh"),
        None => label.to_string(),
    };
    let e = if stem.ends_with('e') { "" } else { "e" };
    format!("{stem}{e} Ausprägung")
}

/// Norm axis from `lo` to `hi` with a tick every `step`; both ends are multiples of `step`.
#[derive(Debug, PartialEq)]
struct Axis {
    lo: i64,
    hi: i64,
    step: i64,
}

/// The smallest 1-2-5 step that labels the value range with at most 12 ticks.
fn axis(values: impl IntoIterator<Item = i64>) -> Option<Axis> {
    let (lo, hi) = values.into_iter().fold(None, |acc, v| match acc {
        None => Some((v, v)),
        Some((lo, hi)) => Some((v.min(lo), v.max(hi))),
    })?;
    let floor = |v: i64, s: i64| v.div_euclid(s) * s;
    let ceil = |v: i64, s: i64| -floor(-v, s);
    let step = (0..)
        .flat_map(|e| [1, 2, 5].map(|m| m * 10i64.pow(e)))
        .find(|&s| (ceil(hi, s) - floor(lo, s)) / s < 12)
        .expect("a large enough step exists");
    Some(Axis {
        lo: floor(lo, step),
        hi: ceil(hi, step),
        step,
    })
}

/// Mean ± 1 SD as `[-s, m, +s]`, for the norm scales whose mean and SD are fixed.
fn middle(name: &str) -> Option<[i64; 3]> {
    let (mean, sd) = match name {
        "T" => (50, 10),
        "Stanine" => (5, 2),
        _ => return None,
    };
    Some([mean - sd, mean, mean + sd])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_covers_values_with_round_ends_and_few_ticks() {
        assert_eq!(
            axis([1, 9]),
            Some(Axis {
                lo: 1,
                hi: 9,
                step: 1
            })
        );
        assert_eq!(
            axis([25, 80, 31]),
            Some(Axis {
                lo: 25,
                hi: 80,
                step: 5
            })
        );
        assert_eq!(
            axis([1, 99]),
            Some(Axis {
                lo: 0,
                hi: 100,
                step: 10
            })
        );
        assert_eq!(
            axis([55, 145]),
            Some(Axis {
                lo: 50,
                hi: 150,
                step: 10
            })
        );
        assert_eq!(
            axis([-3, 3]),
            Some(Axis {
                lo: -3,
                hi: 3,
                step: 1
            })
        );
        assert_eq!(
            axis([50]),
            Some(Axis {
                lo: 50,
                hi: 50,
                step: 1
            })
        );
        assert_eq!(axis([]), None);
    }

    #[test]
    fn bands_away_from_the_mean_read_as_a_degree_of_expression() {
        for (band, want) in [
            ("mild", "milde Ausprägung"),
            ("moderat", "moderate Ausprägung"),
            ("schwer", "schwere Ausprägung"),
            ("niedrig", "niedrige Ausprägung"),
            ("sehr hoch", "sehr hohe Ausprägung"),
            ("leichte", "leichte Ausprägung"),
        ] {
            assert_eq!(degree(band), want);
        }
        let norms: Norms = serde_json::from_value(serde_json::json!({
            "name": "T",
            "bands": [
                { "from": 0, "label": "unauffällig" },
                { "from": 60, "label": "mild" },
                { "from": 66, "label": "moderat" },
            ],
            "tables": {},
        }))
        .unwrap();
        let typical = typical(Some(&norms));
        assert_eq!(typical, Some("unauffällig"));
        let t = |band: &str| NormValue {
            name: "T".into(),
            value: 0,
            band: Some(band.into()),
        };
        assert_eq!(
            class(Some(&t("unauffällig")), false, typical),
            "unauffällig"
        );
        assert_eq!(
            class(Some(&t("moderat")), true, typical),
            "moderate Ausprägung, über Cut-off"
        );
        // Without the bands, the mean's band is unknown and labels stay as they are.
        assert_eq!(class(Some(&t("mild")), false, None), "mild");
    }

    /// `fixtures/profile.json` is shared with `src/lib/profile.test.ts`, so the screen's profile
    /// and the PDF's pick the same scales, axis, shade and bands.
    #[test]
    fn profile_matches_the_shared_fixture() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../fixtures/profile.json")).unwrap();
        for case in cases {
            let name = &case["name"];
            let r: Report = serde_json::from_value(serde_json::json!({
                "title": "", "date": "", "grading": case["grading"], "norms": case["norms"],
            }))
            .unwrap();
            let p = Profile::new(&r).unwrap();
            let got = serde_json::json!({
                "rows": p.rows.iter().map(|m| m.id).collect::<Vec<_>>(),
                "axis": [p.axis.lo, p.axis.hi, p.axis.step],
                "shade": p.shade.map(|(lo, hi)| [lo, hi]),
                "bands": p.bands,
                "legend": p.legend().iter().map(|(symbol, text)| {
                    serde_json::json!([format!("{symbol:?}").to_lowercase(), text])
                }).collect::<Vec<_>>(),
            });
            assert_eq!(got, case["expect"], "{name}");
        }
    }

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

    #[test]
    fn middle_range_is_mean_plus_minus_one_sd() {
        assert_eq!(middle("T"), Some([40, 50, 60]));
        assert_eq!(middle("Stanine"), Some([3, 5, 7]));
        assert_eq!(middle("Prozentrang"), None);
    }
}
