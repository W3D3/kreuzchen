//! Renders the example definitions to PDF under `target/tmp/` for a look, and checks their content.
use kreuzchen_engine::{Input, schema::FieldValue};
use kreuzchen_lib::report::{Report, pdf};
use std::{collections::BTreeMap, fs};

fn example(name: &str, answers: &[(&str, usize)]) -> String {
    let yaml = fs::read_to_string(format!("../examples/definitions/{name}.yaml")).unwrap();
    let answers: Vec<_> = answers.iter().map(|&(k, v)| (k.to_string(), v)).collect();
    render(name, &yaml, answers)
}

/// `n` one-item scales with stanine tables and no bands, answered in a zigzag.
fn stanine(name: &str, n: usize) -> String {
    let mut yaml = String::from(
        "schema: 1\nid: stanine\nversion: \"1\"\ntitle: Profilbogen mit Stanine-Werten\n\
         answer_sets: { stufen: [\"1\", \"2\", \"3\", \"4\", \"5\", \"6\", \"7\", \"8\", \"9\"] }\n\
         keys: { k: [0, 1, 2, 3, 4, 5, 6, 7, 8] }\ndefault_answers: stufen\n\
         fields: [{ id: subject_id, label: Kennung, type: text }]\nscales:\n",
    );
    let ids: Vec<String> = (1..=n).map(|i| format!("s{i}")).collect();
    for (i, id) in ids.iter().enumerate() {
        // Every fourth name is long enough to wrap onto more lines.
        let more = if i % 4 == 3 {
            ", der über mehrere Zeilen umbricht"
        } else {
            ""
        };
        yaml += &format!("  - {{ id: {id}, label: \"Skala {id} mit längerem Namen{more}\" }}\n");
    }
    yaml += "sections:\n  - title: Fragen\n    items:\n";
    for (i, id) in ids.iter().enumerate() {
        yaml += &format!(
            "      - {{ n: {}, scale: {id}, key: k, text: \"Frage\" }}\n",
            i + 1
        );
    }
    yaml += &format!(
        "result: [{}]\nnorms:\n  name: Stanine\n  tables:\n",
        ids.join(", ")
    );
    for id in &ids {
        yaml += &format!("    {id}: {{ 0: 1, 1: 2, 2: 3, 3: 4, 4: 5, 5: 6, 6: 7, 7: 8, 8: 9 }}\n");
    }
    let answers = (1..=n)
        .map(|i| (i.to_string(), [4, 6, 3, 5, 8, 4, 1, 5, 7, 2][i % 10]))
        .collect();
    render(name, &yaml, answers)
}

/// Like the SRS-2: five scales of eight items, a total with severity bands and a `≥` rule.
/// Item 40 stays unanswered.
fn srs(name: &str) -> String {
    srs_with(name, serde_json::Value::Null)
}

fn srs_with(name: &str, colors: serde_json::Value) -> String {
    let (yaml, answers) = srs_yaml([4, 12, 16, 20, 18], |r| 38 + 2 * r);
    render_with(name, &yaml, answers, colors)
}

/// The SRS-like definition with the scales' raw scores `raws` (0–24) and the T value `t` of each
/// raw score (the total's raw score is five times as high).
fn srs_yaml(raws: [i64; 5], t: fn(i64) -> i64) -> (String, Vec<(String, usize)>) {
    let labels = [
        "Soziale Wahrnehmung",
        "Soziale Kognition",
        "Soziale Kommunikation",
        "Soziale Motivation",
        "Restriktive Interessen und repetitives Verhalten",
    ];
    let scales: Vec<(&str, &str, i64)> = ["A", "B", "C", "D", "E"]
        .into_iter()
        .zip(labels)
        .zip(raws)
        .map(|((id, label), raw)| (id, label, raw))
        .collect();
    let mut yaml = String::from(
        "schema: 1\nid: srs\nversion: \"1\"\ntitle: Skala zur Erfassung sozialer Reaktivität\n\
         cutoff_compare: \">=\"\n\
         answer_sets: { haeufigkeit: [nie, manchmal, oft, immer] }\n\
         keys: { k: [0, 1, 2, 3] }\ndefault_answers: haeufigkeit\n\
         fields: [{ id: subject_id, label: Kennung, type: text }]\nscales:\n",
    );
    for (id, label, _) in &scales {
        yaml += &format!("  - {{ id: {id}, label: \"{label}\" }}\n");
    }
    yaml += "derived:\n  - { id: gesamt, label: Gesamtrohwert, value: A + B + C + D + E, cutoff: 70 }\n\
             rules:\n  - { id: ass, label: \"ASS-Screening: Gesamtrohwert ≥ 70\", when: gesamt >= 70 }\n\
             verdict:\n  - { when: ass, text: \"Hinweis auf eine Autismus-Spektrum-Störung\" }\n  - { else: \"Unauffällig\" }\n\
             sections:\n  - title: Fragen\n    items:\n";
    let mut answers = Vec::new();
    for (s, (id, _, raw)) in scales.iter().enumerate() {
        for i in 0..8 {
            let n = s * 8 + i + 1;
            yaml += &format!("      - {{ n: {n}, scale: {id}, key: k, text: \"Frage\" }}\n");
            if n < 40 {
                answers.push((n.to_string(), (raw - 3 * i as i64).clamp(0, 3) as usize));
            }
        }
    }
    yaml += "result: [gesamt, A, B, C, D, E]\nnorms:\n  name: T\n  bands:\n\
             \x20   - { from: 0, label: unauffällig }\n    - { from: 60, label: mild }\n\
             \x20   - { from: 66, label: moderat }\n    - { from: 76, label: schwer }\n  tables:\n";
    for (id, _, _) in &scales {
        let t: Vec<String> = (0..=24).map(|r| format!("{r}: {}", t(r))).collect();
        yaml += &format!("    {id}: {{ {} }}\n", t.join(", "));
    }
    let t: Vec<String> = (0..=24).map(|r| format!("{}: {}", 5 * r, t(r))).collect();
    yaml += &format!("    gesamt: {{ {} }}\n", t.join(", "));
    (yaml, answers)
}

/// Like the MBAS: cut-offs, no norms. Two scales reach their cut-off exactly, one stays under it,
/// one has none.
fn cutoffs(name: &str, compare: &str) -> String {
    let (yaml, answers) = cutoffs_yaml(compare);
    render(name, &yaml, answers)
}

fn cutoffs_yaml(compare: &str) -> (String, Vec<(String, usize)>) {
    let scales = [
        ("A", "Unzufriedenheit mit der Figur", Some(4), 4),
        ("B", "Unzufriedenheit mit dem Gewicht", Some(6), 6),
        ("C", "Muskelbezogene Sorgen", Some(5), 2),
        ("D", "Körperbezogene Gedanken", None, 5),
    ];
    let mut yaml = format!(
        "schema: 1\nid: koerperbild\nversion: \"1\"\ntitle: Körperbild-Fragebogen (fiktiv)\n\
         cutoff_compare: \"{compare}\"\n\
         answer_sets: {{ stufen: [nie, selten, oft, immer] }}\n\
         keys: {{ k: [0, 1, 2, 3] }}\ndefault_answers: stufen\n\
         fields: [{{ id: subject_id, label: Kennung, type: text }}]\nscales:\n"
    );
    for (id, label, cutoff, _) in scales {
        let cutoff = cutoff.map_or(String::new(), |c| format!(", cutoff: {c}"));
        yaml += &format!("  - {{ id: {id}, label: \"{label}\"{cutoff} }}\n");
    }
    yaml += "sections:\n  - title: Fragen\n    items:\n";
    let mut answers = Vec::new();
    for (s, (id, _, _, raw)) in scales.iter().enumerate() {
        for i in 0..3 {
            let n = s * 3 + i + 1;
            yaml += &format!("      - {{ n: {n}, scale: {id}, key: k, text: \"Frage\" }}\n");
            answers.push((n.to_string(), (raw - 3 * i as i64).clamp(0, 3) as usize));
        }
    }
    yaml += "result: [A, B, C, D]\n";
    (yaml, answers)
}

/// The line after each `rg` fill of `color` (`"1 0 0"`), i.e. what is painted in it.
fn filled_with<'a>(pdf: &'a str, color: &str) -> Vec<&'a str> {
    pdf.split(&format!("{color} rg\n"))
        .skip(1)
        .filter_map(|rest| rest.lines().next())
        .collect()
}

fn render(name: &str, yaml: &str, answers: Vec<(String, usize)>) -> String {
    render_with(name, yaml, answers, serde_json::Value::Null)
}

fn render_with(
    name: &str,
    yaml: &str,
    answers: Vec<(String, usize)>,
    colors: serde_json::Value,
) -> String {
    render_report(name, yaml, answers, serde_json::json!({ "colors": colors }))
}

/// Renders with `extra` report fields, e.g. `{"legend": false}`.
fn render_report(
    name: &str,
    yaml: &str,
    answers: Vec<(String, usize)>,
    extra: serde_json::Value,
) -> String {
    let q = kreuzchen_engine::load(yaml).unwrap();
    let input = Input {
        fields: BTreeMap::from([(
            "subject_id".to_string(),
            FieldValue::Text("Muster 0815".into()),
        )]),
        answers: answers.into_iter().collect(),
    };
    // Through JSON as from the frontend, where norm table keys are strings.
    let mut report = serde_json::json!({
        "title": q.def.title,
        "date": "17.11.2026 14:30",
        "grading": q.grade(&input).unwrap(),
        "norms": q.def.norms,
    });
    report
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let report: Report = serde_json::from_value(report).unwrap();
    let bytes = pdf(&report);
    fs::write(
        format!("{}/{name}.pdf", env!("CARGO_TARGET_TMPDIR")),
        &bytes,
    )
    .unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    // Content streams are uncompressed, so shown strings are plain in the file.
    String::from_utf8_lossy(&bytes).into_owned()
}

/// How often `pdf` shows exactly the string `s`, as a whole shown string.
fn count(pdf: &str, s: &str) -> usize {
    let hex: String = s.chars().map(|c| format!("{:02X}", c as u32)).collect();
    pdf.matches(&format!("({s}) Tj")).count() + pdf.matches(&format!("<{hex}> Tj")).count()
}

/// Where `pdf` shows `s`, as is or hex-encoded.
fn find(pdf: &str, s: &str) -> usize {
    let hex: String = s.chars().map(|c| format!("{:02X}", c as u32)).collect();
    pdf.find(&format!("({s})"))
        .or_else(|| pdf.find(&format!("<{hex}>")))
        .unwrap_or_else(|| panic!("{s} not shown"))
}

/// Whether `pdf` shows `s`: as is, or hex-encoded when the string has non-ASCII bytes.
fn shows(pdf: &str, s: &str) -> bool {
    let hex: String = s.chars().map(|c| format!("{:02X}", c as u32)).collect();
    pdf.contains(s) || pdf.contains(&hex)
}

#[test]
fn normed_definition_gets_profile_chart() {
    let pdf = example(
        "beispiel_normen",
        &[("1", 3), ("2", 0), ("3", 2), ("4", 1), ("5", 1)],
    );
    assert!(shows(&pdf, "(Profil (T-Werte))"));
    // T axis from the lowest to the highest table value, middle range labelled above it.
    assert!(pdf.contains("(25) Tj") && pdf.contains("(80) Tj"));
    for label in ["(-s) Tj", "(m) Tj", "(+s) Tj"] {
        assert!(pdf.contains(label), "{label}");
    }
    assert!(pdf.contains("(Muster 0815)"));
    assert!(pdf.contains("/BaseFont /Helvetica-Bold"));
}

#[test]
fn definition_without_norms_gets_table_only() {
    let pdf = example(
        "beispiel",
        &[("1", 3), ("2", 0), ("3", 3), ("4", 2), ("zusatz", 1)],
    );
    assert!(!pdf.contains("Profil"));
    assert!(pdf.contains("(Ergebnisse)"));
}

#[test]
fn stanine_profile_marks_the_middle_range() {
    let pdf = stanine("stanine", 14);
    assert!(pdf.contains("(Profil (Stanine-Werte))"));
    assert!(pdf.contains("(+s) Tj"));
    assert!(pdf.contains("(Seite 1 von 1)"));
}

#[test]
fn long_profile_continues_on_the_next_page() {
    let pdf = stanine("stanine_lang", 45);
    assert!(pdf.contains("(Seite 2 von "));
}

#[test]
fn srs_report_shows_signs_degrees_and_the_missing_answer() {
    let pdf = srs("srs");
    assert!(pdf.contains("(ERGEBNIS)"));
    // „≥“ is drawn from the embedded signs font, not replaced by „?“.
    assert!(pdf.contains("/BaseFont /KRZCHN+DejaVuSans"));
    assert!(
        pdf.contains("/F3 10 Tf\n(\\000\\005) Tj"),
        "≥ in the signs font"
    );
    assert!(!pdf.contains("Gesamtrohwert ?"));
    // The profile column wraps „milde Ausprägung“ onto two lines; the mean's band stays as is.
    for band in ["(milde) Tj", "(moderate) Tj", "(schwere) Tj"] {
        assert!(pdf.contains(band), "{band}");
    }
    assert!(shows(&pdf, "Ausprägung") && shows(&pdf, "unauffällig"));
    assert!(!shows(&pdf, "unauffällige"));
    assert!(pdf.contains("(RW 12)"));
    // The total has a cut-off, shown beside its raw score as in the table.
    assert!(pdf.contains("(RW 70 / 70)"));
    assert!(shows(&pdf, "Fehlende Antworten: 1 (Fragen 40)"));
}

#[test]
fn no_missing_answers_line_when_all_are_answered() {
    let pdf = example(
        "beispiel_normen",
        &[("1", 3), ("2", 0), ("3", 2), ("4", 1), ("5", 1), ("6", 0)],
    );
    assert!(!pdf.contains("Fehlende Antworten"));
}

/// `beispiel_normen` with scale A required complete; its caveats warn about missing answers.
fn validity(name: &str, answers: &[(&str, usize)]) -> String {
    let yaml = fs::read_to_string("../examples/definitions/beispiel_normen.yaml")
        .unwrap()
        .replacen("min_app: \"0.5.0\"", "min_app: \"0.7.0\"", 1)
        .replacen(
            "verdict:\n",
            "validity:\n  - { require: A.missing == 0, invalid: \"Skala A unvollständig.\" }\nverdict:\n",
            1,
        );
    let answers = answers.iter().map(|&(k, v)| (k.to_string(), v)).collect();
    render(name, &yaml, answers)
}

#[test]
fn warnings_come_before_the_verdict() {
    // Items 5 and 6 (scale B) missing: still valid, but the „more than 1 missing“ caveat fires.
    let pdf = validity("warnung", &[("1", 3), ("2", 0), ("3", 2), ("4", 1)]);
    let warn = pdf.find("(WARNUNGEN)").expect("warnings");
    let verdict = pdf.find("(ERGEBNIS)").expect("verdict");
    assert!(warn < verdict);
    assert!(!pdf.contains("(NICHT AUSWERTBAR)"));
    assert!(shows(&pdf, "Mehr als 1 fehlende Antwort."));
    assert!(pdf.contains("(Profil (T-Werte))"));
}

#[test]
fn invalid_result_names_why_and_has_no_verdict_or_profile() {
    let pdf = validity(
        "ungueltig",
        &[("1", 3), ("3", 2), ("4", 1), ("5", 1), ("6", 0)],
    );
    assert!(pdf.contains("(NICHT AUSWERTBAR)"));
    assert!(shows(&pdf, "Skala A unvollständig."));
    assert!(pdf.contains("(Die Werte unten sind nicht interpretierbar.)"));
    assert!(pdf.find("(WARNUNGEN)").unwrap() < pdf.find("(NICHT AUSWERTBAR)").unwrap());
    assert!(!pdf.contains("(ERGEBNIS)"));
    assert!(!pdf.contains("Profil"));
    // gesamt is 10, at its cut-off 10, but nothing is marked as over it.
    assert!(pdf.contains("(10) Tj"));
    assert!(!shows(&pdf, "über Cut-off"));
    assert!(pdf.contains("(Ergebnisse)"));
}

#[test]
fn cutoff_scales_without_norms_read_auffaellig_or_unauffaellig() {
    // Two scores equal their cut-off: „auffällig“ with `>=`, not with `>`.
    for (name, compare, auffaellig, unauffaellig) in [
        ("koerperbild_ge", ">=", 2, 1),
        ("koerperbild_gt", ">", 0, 3),
    ] {
        let pdf = cutoffs(name, compare);
        assert_eq!(count(&pdf, "auffällig"), auffaellig, "{compare}");
        assert_eq!(count(&pdf, "unauffällig"), unauffaellig, "{compare}");
        // Three of the four scales have a cut-off; the wording for normed scales stays out.
        assert!(!shows(&pdf, "über Cut-off"));
    }
    // An invalid result has no Einordnung at all.
    let yaml = fs::read_to_string("../examples/definitions/beispiel.yaml")
        .unwrap()
        .replacen("min_app: \"0.5.0\"", "min_app: \"0.7.0\"", 1)
        .replacen(
            "verdict:\n",
            "validity:\n  - { require: missing == 0, invalid: \"Unvollständig.\" }\nverdict:\n",
            1,
        );
    let answers = [("1", 3), ("2", 0), ("3", 3)].map(|(k, v)| (k.to_string(), v));
    let pdf = render("beispiel_ungueltig", &yaml, answers.to_vec());
    assert!(pdf.contains("(NICHT AUSWERTBAR)"));
    assert_eq!(count(&pdf, "auffällig") + count(&pdf, "unauffällig"), 0);
}

#[test]
fn chosen_colours_reach_the_pdf_and_bad_ones_fall_back() {
    let yaml = fs::read_to_string("../examples/definitions/beispiel_normen.yaml").unwrap();
    let answers = || {
        [("1", 3), ("2", 0), ("3", 2), ("4", 1), ("5", 1)]
            .map(|(k, v)| (k.to_string(), v))
            .to_vec()
    };
    let default = render("farben_standard", &yaml, answers());
    let custom = render_with(
        "farben",
        &yaml,
        answers(),
        serde_json::json!({ "accent": "#00FF00", "dot": "#ff00ff", "line": "#0000ff", "row": "#ffff00", "over": 7, "bar": "#00ffff" }),
    );
    for rgb in ["0 1 0 rg", "1 0 1 rg", "0 0 1 RG", "1 1 0 rg"] {
        assert!(custom.contains(rgb), "{rgb}");
        assert!(!default.contains(rgb), "{rgb}");
    }
    // Malformed values keep the default colours.
    let bad = render_with(
        "farben_falsch",
        &yaml,
        answers(),
        serde_json::json!({ "accent": "lime", "dot": "#ff00f", "line": "#0000fg", "row": null }),
    );
    assert_eq!(bad, default);
}

#[test]
fn profile_names_the_bands_and_rings_scores_over_their_cutoff() {
    let (yaml, answers) = srs_yaml([4, 12, 16, 20, 18], |r| 38 + 2 * r);
    let settings = serde_json::json!({ "colors": { "over": "#ff0000" }, "legend": false });
    let pdf = render_report("srs_farben", &yaml, answers, settings);
    // Band names above the axis, besides the degrees in the „Einordnung“ column.
    for band in ["(mild) Tj", "(moderat) Tj", "(schwer) Tj"] {
        assert!(pdf.contains(band), "{band}");
    }
    assert!(shows(&pdf, "unauffällig"));
    // The total is over its cut-off: one ring, stroked in the „auffällig“ colour.
    assert_eq!(pdf.matches("1 0 0 RG").count(), 1);
}

#[test]
fn cutoff_scores_get_a_bar_and_over_ones_take_the_auffaellig_colour() {
    let (yaml, answers) = cutoffs_yaml(">=");
    let colors = serde_json::json!({ "bar": "#00ff00", "over": "#ff0000" });
    let pdf = render_with("koerperbild_balken", &yaml, answers, colors);
    // Three scales with a cut-off: a shaded track and a bar each, 7 pt high.
    let green = filled_with(&pdf, "0 1 0");
    assert_eq!(green.iter().filter(|l| l.ends_with(" 7 re")).count(), 4);
    // Two of them reach their cut-off: bars in the „auffällig“ colour, half the track long.
    let red_bars: Vec<_> = filled_with(&pdf, "1 0 0")
        .into_iter()
        .filter(|l| l.ends_with(" 7 re"))
        .collect();
    assert_eq!(red_bars.len(), 2, "{red_bars:?}");
    assert!(red_bars.iter().all(|l| l.contains(" 32 7 re")));
}

#[test]
fn count_score_with_a_cutoff_gets_a_bar_too() {
    let (yaml, answers) = cutoffs_yaml(">=");
    let yaml = yaml
        .replacen(
            "sections:",
            "derived:\n  - { id: anzahl, label: Auffällige Bereiche, value: \"count(A.over, B.over, C.over)\", cutoff: 2 }\nsections:",
            1,
        )
        .replacen("result: [A, B, C, D]", "result: [anzahl, A, B, C, D]", 1)
        .replacen("schema: 1\n", "schema: 1\nmin_app: \"0.6.0\"\n", 1);
    let colors = serde_json::json!({ "over": "#ff0000" });
    // In the default colours for a look, then in telltale ones.
    render("anzahl", &yaml, answers.clone());
    let pdf = render_with("anzahl_farben", &yaml, answers, colors);
    assert!(shows(&pdf, "Auffällige Bereiche"));
    // Two of three areas at their cut-off reach the count's cut-off of 2: a third red bar.
    let red_bars = filled_with(&pdf, "1 0 0");
    assert_eq!(red_bars.iter().filter(|l| l.ends_with(" 7 re")).count(), 3);
}

#[test]
fn invalid_result_gets_no_bars() {
    let pdf = validity(
        "ungueltig_balken",
        &[("1", 3), ("3", 2), ("4", 1), ("5", 1), ("6", 0)],
    );
    assert!(pdf.contains("(NICHT AUSWERTBAR)"));
    assert!(!pdf.contains(" 7 re"));
}

#[test]
fn results_table_stripes_every_other_row_like_the_profile() {
    let (yaml, answers) = cutoffs_yaml(">=");
    let colors = serde_json::json!({ "row": "#ffff00" });
    let pdf = render_with("koerperbild_streifen", &yaml, answers, colors);
    // Four scales: the second and the fourth row get the row colour, full width.
    let stripes: Vec<_> = filled_with(&pdf, "1 1 0")
        .into_iter()
        .filter(|l| l.ends_with(" re"))
        .collect();
    assert_eq!(stripes.len(), 2, "{stripes:?}");
    assert!(stripes.iter().all(|l| l.contains(" 495 ")), "{stripes:?}");
}

/// The T value of an SRS-2 raw score 0–24, spanning T 0–96 as the real tables do.
fn wide(r: i64) -> i64 {
    4 * r
}

#[test]
fn band_names_stay_whole_on_a_t_0_to_100_table() {
    // Table ends past mean − 3 SD / + 4 SD stay off the axis, so every band name fits its zone.
    let (yaml, answers) = srs_yaml([4, 12, 16, 20, 18], wide);
    let pdf = render("srs_t0_100", &yaml, answers);
    for band in ["(mild) Tj", "(moderat) Tj", "(schwer) Tj"] {
        assert!(pdf.contains(band), "{band}");
    }
    assert!(pdf.contains("(10) Tj") && pdf.contains("(90) Tj"));
    assert!(!pdf.contains("(0) Tj") && !pdf.contains("(100) Tj"));
    // Scores at both table ends stretch the axis to 0–100: the narrow bands' names are lifted
    // above their zones, still whole.
    let (yaml, answers) = srs_yaml([0, 12, 16, 24, 18], wide);
    let pdf = render("srs_t0_100_extrem", &yaml, answers);
    assert!(pdf.contains("(0) Tj") && pdf.contains("(100) Tj"));
    for band in ["(mild) Tj", "(moderat) Tj", "(schwer) Tj"] {
        assert!(pdf.contains(band), "{band}");
    }
}

#[test]
fn verdict_of_a_met_rule_takes_the_auffaellig_colour_from_the_settings() {
    let colors = serde_json::json!({ "over": "#ff0000" });
    let pdf = srs_with("srs_urteil", colors.clone());
    let at = find(&pdf, "Hinweis auf eine Autismus-Spektrum-Störung");
    let fill = pdf[..at].rfind(" rg\n").unwrap();
    assert_eq!(
        &pdf[fill - 5..fill],
        "1 0 0",
        "verdict filled in the chosen colour"
    );
    // Nothing met: the verdict stays in the text colour.
    let (yaml, answers) = srs_yaml([0, 0, 0, 0, 0], |r| 38 + 2 * r);
    let pdf = render_with("srs_urteil_unauffaellig", &yaml, answers, colors);
    let at = find(&pdf, "Unauffällig");
    let fill = pdf[..at].rfind(" rg\n").unwrap();
    assert_ne!(&pdf[fill - 5..fill], "1 0 0");
}

#[test]
fn legend_explains_what_the_result_shows_unless_turned_off() {
    let pdf = srs("srs_legende");
    for line in [
        "Achse: T-Werte (Mittelwert m = 50, Standardabweichung s = 10)",
        // „“ are CP1252 bytes, which `shows` does not map.
        "Schattiert: typischer Bereich (Normbereich ",
        "Gestrichelt: Grenzen der Normbereiche (unauffällig, mild, moderat, schwer)",
        "Ring: über dem Cut-off",
    ] {
        assert!(shows(&pdf, line), "{line}");
    }
    // All scales are in the profile: no bars, so no bar legend.
    assert!(!pdf.contains("Balken"));
    let (yaml, answers) = srs_yaml([4, 12, 16, 20, 18], |r| 38 + 2 * r);
    let off = render_report(
        "srs_ohne_legende",
        &yaml,
        answers,
        serde_json::json!({ "legend": false }),
    );
    assert!(!off.contains("Achse") && !off.contains("Schattiert") && !off.contains("Ring"));

    // Stanine without bands or cut-offs: the axis and the middle range only.
    let pdf = stanine("stanine_legende", 6);
    assert!(shows(
        &pdf,
        "Achse: Stanine-Werte (Mittelwert m = 5, Standardabweichung s = 2)"
    ));
    assert!(shows(&pdf, "Schattiert: typischer Bereich (-s bis +s)"));
    assert!(!pdf.contains("Gestrichelt") && !pdf.contains("Ring"));

    // Bars: their own line, also left out when off.
    let (yaml, answers) = cutoffs_yaml(">=");
    let pdf = render("koerperbild_legende", &yaml, answers.clone());
    assert!(shows(
        &pdf,
        "Balken: Rohwert im Verhältnis zum Cut-off (senkrechter Strich)"
    ));
    assert!(!pdf.contains("Achse"));
    let off = render_report(
        "koerperbild_ohne_legende",
        &yaml,
        answers,
        serde_json::json!({ "legend": false }),
    );
    assert!(!off.contains("Balken"));
}

/// Cut-off scales of which A and B also have T tables.
fn mixed_yaml() -> (String, Vec<(String, usize)>) {
    let (yaml, answers) = cutoffs_yaml(">=");
    let t = (0..=9)
        .map(|r| format!("{r}: {}", 40 + 4 * r))
        .collect::<Vec<_>>()
        .join(", ");
    let yaml =
        yaml + &format!("norms:\n  name: T\n  tables:\n    A: {{ {t} }}\n    B: {{ {t} }}\n");
    (yaml, answers)
}

#[test]
fn mixed_results_separate_the_profile_from_the_other_scales() {
    let (yaml, answers) = mixed_yaml();
    for (name, legend) in [("gemischt", true), ("gemischt_ohne_legende", false)] {
        let pdf = render_report(
            name,
            &yaml,
            answers.clone(),
            serde_json::json!({ "legend": legend }),
        );
        let profile = pdf.find("(Profil (T-Werte)) Tj").expect("profile heading");
        let rest = pdf.find("(Weitere Skalen) Tj").expect("table heading");
        assert!(profile < rest);
        assert!(!pdf.contains("(Ergebnisse)"));
        assert_eq!(shows(&pdf, "Balken: Rohwert"), legend, "{name}");
    }
}
