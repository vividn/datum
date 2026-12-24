//! An occur dot's GLYPH (da-gzowt): per field, per state, or mapped from a
//! data key — in the dayview SVG and in `datum now`'s terminal band.
//!
//! Runs the real binary so both surfaces are read off stdout, as a person
//! reads them.

use datum_parse::time::{now_timestamp, TimestampExt};
use jiff::SignedDuration;

struct Env {
    tmp: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        Self {
            tmp: tempfile::tempdir().unwrap(),
        }
    }

    fn run(&self, args: &[&str]) -> String {
        let out = crate::common::datum()
            .env("DATUM_DB", self.tmp.path().join("g.db"))
            .env("HOME", self.tmp.path())
            .env("DATUM_HOME", self.tmp.path())
            .env("DATUM_CONFIG_HOME", self.tmp.path())
            .env("NO_COLOR", "1")
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "datum {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn fails(&self, args: &[&str]) -> String {
        let out = crate::common::datum()
            .env("DATUM_DB", self.tmp.path().join("g.db"))
            .env("HOME", self.tmp.path())
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "datum {args:?} should fail");
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    /// Each dot of `field` in the dayview of yesterday and today, oldest
    /// first, as the mark it draws: its glyph, or `●` for the circle.
    /// Two days, because the entries are minutes old and just after midnight
    /// some of them are yesterday's.
    ///
    /// da-qietq: every dot is its symbol alone — the disc under it stays
    /// the mark but is never painted, and a plain dot's circle is the
    /// disc's full size.
    fn svg_marks(&self, field: &str) -> Vec<String> {
        let svg = self.run(&["dayview", "-n", "2"]);
        let attr = format!(r#"data-field="{field}""#);
        let r = |tag: &str| {
            tag.split(r#" r=""#)
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string()
        };
        svg.split(r#"<circle class="point-bg""#)
            .skip(1)
            .filter(|dot| dot.split('>').next().unwrap().contains(&attr))
            .map(|dot| {
                let disc = dot.split('>').next().unwrap();
                assert!(
                    disc.contains(r#"fill-opacity="0""#),
                    "a painted disc: {disc}"
                );
                // The split cuts each piece at the next dot's disc, so a
                // piece holds this dot's own symbol and no other.
                assert_eq!(dot.matches(r#"class="point-fg""#).count(), 1, "{dot}");
                let fg = dot.split(r#"class="point-fg""#).nth(1).unwrap();
                if dot.contains(r#"<circle class="point-fg""#) {
                    assert_eq!(r(fg), r(disc), "a shrunken dot: {dot}");
                }
                match dot.contains(r#"<text class="point-fg""#) {
                    true => fg
                        .split('>')
                        .nth(1)
                        .unwrap()
                        .split('<')
                        .next()
                        .unwrap()
                        .to_string(),
                    false => "●".to_string(),
                }
            })
            .collect()
    }

    /// The marks `field`'s row of the terminal band draws, left to right.
    fn band_marks(&self, field: &str) -> String {
        band_row(&self.run(&["now"]), field)
            .chars()
            .filter(|c| !"░▞█│ ".contains(*c))
            .collect()
    }
}

/// `field`'s row of the terminal band in `now`, after its name column.
fn band_row<'a>(now: &'a str, field: &str) -> &'a str {
    now.lines()
        .find_map(|l| l.strip_prefix(&format!("{field} ")))
        .unwrap_or_else(|| panic!("no band row for {field}:\n{now}"))
        .trim_start_matches(' ')
}

#[test]
fn field_glyph_draws_in_svg_and_band_and_no_glyph_draws_the_circle() {
    let env = Env::new();
    env.run(&["occur", "mood", "-t", "-30"]);
    env.run(&["occur", "mood", "-t", "-20"]);
    assert_eq!(env.svg_marks("mood"), ["●", "●"]);
    assert_eq!(env.band_marks("mood"), "●●");

    env.run(&["setup", "mood", "--symbol", "▲"]);
    assert_eq!(env.svg_marks("mood"), ["▲", "▲"]);
    assert_eq!(env.band_marks("mood"), "▲▲");

    // An empty value clears it, back to the circle.
    env.run(&["setup", "mood", "--symbol", ""]);
    assert_eq!(env.svg_marks("mood"), ["●", "●"]);
}

/// `switch FIELD STATE -m` writes a POINT carrying the state — the dot the
/// state override exists for.
#[test]
fn state_glyph_draws_on_a_moment_switch_dot_and_other_dots_draw_the_field_glyph() {
    let env = Env::new();
    env.run(&["switch", "mood", "happy", "-t", "-40"]);
    env.run(&["switch", "mood", "sad", "-m", "-t", "-30"]);
    env.run(&["switch", "mood", "calm", "-m", "-t", "-20"]);
    env.run(&["setup", "mood", "--symbol", "▲"]);
    env.run(&[
        "setup",
        "mood",
        "--states",
        "sad",
        "--state-symbol",
        "sad=▼",
    ]);
    assert_eq!(env.svg_marks("mood"), ["▼", "▲"]);
    assert_eq!(env.band_marks("mood"), "▼▲");

    let shown = env
        .run(&["setup", "mood"])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        shown.contains("symbol ▲") && shown.contains("state sad ▼"),
        "{shown}"
    );
}

#[test]
fn glyph_by_maps_a_data_key_and_an_unmapped_value_draws_the_field_glyph() {
    let env = Env::new();
    env.run(&["occur", "coffee", "size=small", "-t", "-40"]);
    env.run(&["occur", "coffee", "size=medium", "-t", "-30"]);
    env.run(&["occur", "coffee", "-t", "-20"]);
    env.run(&[
        "setup",
        "coffee",
        "--symbol-by",
        "size",
        "--symbol-map",
        "small=•",
    ]);
    // No field glyph: an unmapped value, and no value, draw the circle.
    assert_eq!(env.svg_marks("coffee"), ["•", "●", "●"]);
    env.run(&["setup", "coffee", "--symbol", "◆"]);
    assert_eq!(env.svg_marks("coffee"), ["•", "◆", "◆"]);
    assert_eq!(env.band_marks("coffee"), "•◆◆");

    // `--symbol-map` alone adds to the map; `VALUE=` removes an entry.
    env.run(&["setup", "coffee", "--symbol-map", "medium=▪"]);
    env.run(&["setup", "coffee", "--symbol-map", "small="]);
    assert_eq!(env.svg_marks("coffee"), ["◆", "▪", "◆"]);
}

/// A two-column glyph draws as itself in the SVG and as `●` in the band,
/// which gives every slice of time one column (as `setup --help` says).
///
/// Its row is compared with a glyphless field's at the same instant in ONE
/// render: the band is anchored to the real clock, so two renders a moment
/// apart can differ in the axis label and the dot's column (da-idb2f).
#[test]
fn a_double_width_glyph_draws_the_dot_in_the_band_so_no_column_moves() {
    let env = Env::new();
    let at = (now_timestamp() - SignedDuration::from_mins(30)).to_rfc3339();
    env.run(&["occur", "coffee", "size=large", "-t", &at]);
    env.run(&["occur", "tea", "size=large", "-t", &at]);
    env.run(&[
        "setup",
        "coffee",
        "--symbol-by",
        "size",
        "--symbol-map",
        "large=☕",
    ]);
    assert_eq!(env.svg_marks("coffee"), ["☕"]);
    assert_eq!(env.band_marks("coffee"), "●");
    let now = env.run(&["now"]);
    assert_eq!(
        band_row(&now, "coffee"),
        band_row(&now, "tea"),
        "the glyphless row, byte for byte"
    );
}

#[test]
fn spec_json_round_trips_the_glyph_keys() {
    let env = Env::new();
    env.run(&["occur", "coffee", "-t", "-30"]);
    env.run(&[
        "setup",
        "coffee",
        "--symbol",
        "◆",
        "--state-symbol",
        "decaf=○",
        "--symbol-by",
        "size",
        "--symbol-map",
        "large=☕",
    ]);
    let json: serde_json::Value =
        serde_json::from_str(&env.run(&["setup", "coffee", "--json"])).unwrap();
    assert_eq!(json["symbol"], "◆");
    assert_eq!(json["state_symbols"]["decaf"], "○");
    assert_eq!(
        json["symbol_by"],
        serde_json::json!({"key": "size", "map": {"large": "☕"}})
    );

    env.run(&["setup", "coffee", "--from-json", &json.to_string()]);
    let again: serde_json::Value =
        serde_json::from_str(&env.run(&["setup", "coffee", "--json"])).unwrap();
    assert_eq!(again, json);
}

#[test]
fn a_glyph_is_one_printable_character() {
    let env = Env::new();
    for bad in ["ab", " ", "\u{301}"] {
        let err = env.fails(&["setup", "mood", "--verb", "occur", "--symbol", bad]);
        assert!(
            err.contains("--symbol expects one printable character"),
            "{bad:?}: {err}"
        );
    }
    let err = env.fails(&["setup", "mood", "--verb", "occur", "--symbol-map", "a=b"]);
    assert!(err.contains("--symbol-map needs --symbol-by"), "{err}");
}

/// da-c05v1: `--symbol-scale` multiplies a dot's radius and `--symbol-aspect`
/// stretches its mark along x about its centre; 1 is stored as unset, and
/// a block's picture does not move for either.
#[test]
fn symbol_scale_and_aspect_size_a_dot_and_leave_blocks_alone() {
    let env = Env::new();
    env.run(&["occur", "coffee", "-t", "-30"]);
    env.run(&["start", "work", "-t", "-60"]);
    env.run(&["stop", "work", "-t", "-10"]);
    let radii = || -> Vec<f64> {
        let layout: serde_json::Value =
            serde_json::from_str(&env.run(&["dayview", "-n", "2", "--show", "json"])).unwrap();
        layout["days"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|d| d["fields"].as_array().unwrap().clone())
            .filter(|f| f["field"] == "coffee")
            .flat_map(|f| f["points"].as_array().unwrap().clone())
            .map(|p| p["r"].as_f64().unwrap())
            .collect()
    };
    let work = || {
        let svg = env.run(&["dayview", "-n", "2"]);
        let group = svg.split(r#"data-field="work""#).nth(1).unwrap();
        group.split("</g>").next().unwrap().to_string()
    };
    let (r, blocks) = (radii(), work());
    assert_eq!(r.len(), 1);
    assert!(!env
        .run(&["dayview", "-n", "2"])
        .contains("transform=\"matrix("));

    env.run(&[
        "setup",
        "coffee",
        "--symbol-scale",
        "2",
        "--symbol-aspect",
        "1.5",
    ]);
    env.run(&[
        "setup",
        "work",
        "--symbol-scale",
        "3",
        "--symbol-aspect",
        "2",
    ]);
    let json: serde_json::Value =
        serde_json::from_str(&env.run(&["setup", "coffee", "--json"])).unwrap();
    assert_eq!(
        (
            json["symbol_scale"].as_f64(),
            json["symbol_aspect"].as_f64()
        ),
        (Some(2.0), Some(1.5))
    );
    let text = env
        .run(&["setup", "coffee"])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("symbol scale ×2") && text.contains("symbol aspect 1.5"),
        "{text}"
    );

    assert_eq!(radii(), [r[0] * 2.0]);
    let svg = env.run(&["dayview", "-n", "2"]);
    let fg = svg.split(r#"<circle class="point-fg""#).nth(1).unwrap();
    let cx: f64 = fg
        .split(r#"cx=""#)
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        fg.split('>')
            .next()
            .unwrap()
            .contains(&format!(r#"transform="matrix(1.5 0 0 1 {} 0)""#, cx * -0.5)),
        "stretched about its centre: {fg}"
    );
    assert_eq!(work(), blocks, "a block ignores both");

    env.run(&[
        "setup",
        "coffee",
        "--symbol-scale",
        "1",
        "--symbol-aspect",
        "1",
    ]);
    let json: serde_json::Value =
        serde_json::from_str(&env.run(&["setup", "coffee", "--json"])).unwrap();
    assert!(
        json.get("symbol_scale").is_none() && json.get("symbol_aspect").is_none(),
        "{json}"
    );
    assert_eq!(radii(), r);

    for bad in ["0", "-1", "x"] {
        let err = env.fails(&["setup", "coffee", "--symbol-scale", bad]);
        assert!(
            err.contains("--symbol-scale expects a number"),
            "{bad}: {err}"
        );
    }
    json_refuses(
        &env,
        r#"{"field":"coffee","verb":"occur","symbol_aspect":-2}"#,
    );
}

fn json_refuses(env: &Env, json: &str) {
    let err = env.fails(&["setup", "coffee", "--from-json", json]);
    assert!(
        err.contains("symbol_aspect must be a number above 0"),
        "{err}"
    );
}

/// da-c05v1 review: `--from-json` stores a factor of 1 as unset, as the
/// flag does.
#[test]
fn a_glyph_factor_of_one_from_json_is_stored_unset() {
    let env = Env::new();
    env.run(&["occur", "coffee", "-t", "-30"]);
    env.run(&[
        "setup",
        "coffee",
        "--from-json",
        r#"{"field":"coffee","verb":"occur","symbol_scale":1,"symbol_aspect":1}"#,
    ]);
    let json: serde_json::Value =
        serde_json::from_str(&env.run(&["setup", "coffee", "--json"])).unwrap();
    assert!(
        json.get("symbol_scale").is_none() && json.get("symbol_aspect").is_none(),
        "{json}"
    );
}

/// da-ijjjn: a dot is one standard size, two thirds of the height of a
/// lane with no `--height` (0.08 of the day, da-sjhuj, da-a87dh), however tall or thin its own lane — a thin
/// lane's dot passes its edges — and `--symbol-scale` multiplies it: a
/// fraction of the day and not pixels (da-c1b6m), the same in the dayview
/// and the nowview, at a short band and a tall one.
#[test]
fn a_dot_is_the_standard_size_whatever_its_lane_and_scaled() {
    let env = Env::new();
    let at = "2026-04-27T12:00+00:00";
    for f in ["tall", "plain", "thin", "double"] {
        env.run(&["occur", f, "-t", at]);
    }
    env.run(&["setup", "tall", "--y", "0.5", "--height", "0.4"]);
    env.run(&["setup", "thin", "--y", "0.1", "--height", "0.05"]);
    env.run(&["setup", "double", "--symbol-scale", "2"]);
    let tall = |svg: &str, field: &str| -> f64 {
        let group = svg
            .split(&format!(r#"<g class="field" data-field="{field}">"#))
            .nth(1)
            .unwrap_or_else(|| panic!("no {field} in {svg}"));
        let fg = group.split(r#"<circle class="point-fg""#).nth(1).unwrap();
        let r = fg.split(r#" r=""#).nth(1).unwrap();
        2.0 * r.split('"').next().unwrap().parse::<f64>().unwrap()
    };
    let bare = ["--margin", "0", "--time-axis-height", "0"];
    for h in ["60", "200"] {
        let dayview = env.run(
            &[
                &["dayview", "--width", "300", "--day-height", h],
                &bare[..],
                &["--label-width", "0", "--end-date", "2026-04-27"],
            ]
            .concat(),
        );
        let nowview = env.run(
            &[
                &["nowview", "--height", h],
                &bare[..],
                &["--context", "1h", "-t", at, "-o", "-"],
            ]
            .concat(),
        );
        let h: f64 = h.parse().unwrap();
        for (view, svg) in [("dayview", &dayview), ("nowview", &nowview)] {
            for (field, frac) in [
                ("plain", 0.08),
                ("tall", 0.08),
                ("thin", 0.08),
                ("double", 0.16),
            ] {
                let got = tall(svg, field);
                assert!(
                    (got - frac * h).abs() < 0.5,
                    "{view} at {h}px draws {field}'s dot {got}px tall, not {frac} of the band"
                );
            }
        }
    }
}

/// da-lqo7x: a state change at an instant (`switch … -m`) in a tall lane
/// is a dotted line the lane's height, in the dayview and the nowview, its
/// mark titled as a dot's is; an occur in the same picture is still a dot.
#[test]
fn a_moment_is_a_dotted_line_its_lane_tall_and_an_occur_is_a_dot() {
    let env = Env::new();
    let at = "2026-04-27T12:00+00:00";
    let earlier = "2026-04-27T11:30+00:00";
    env.run(&["switch", "body", "rest", "-t", earlier]);
    env.run(&["switch", "body", "run", "-m", "distanceKm=5", "-t", at]);
    env.run(&["occur", "coffee", "-t", at]);
    env.run(&["setup", "body", "--y", "0.6", "--height", "0.4"]);
    let bare = ["--margin", "0", "--time-axis-height", "0"];
    let dayview = env.run(
        &[
            &["dayview", "--width", "300", "--day-height", "200"],
            &bare[..],
            &["--label-width", "0", "--end-date", "2026-04-27"],
        ]
        .concat(),
    );
    let nowview = env.run(
        &[
            &["nowview", "--height", "200"],
            &bare[..],
            &["--context", "1h", "-t", at, "-o", "-"],
        ]
        .concat(),
    );
    let num = |tag: &str, k: &str| -> f64 {
        let v = tag.split(&format!(r#" {k}=""#)).nth(1).unwrap();
        v[..v.find('"').unwrap()].parse().unwrap()
    };
    for (view, svg) in [("dayview", &dayview), ("nowview", &nowview)] {
        let body = svg
            .split(r#"<g class="field" data-field="body">"#)
            .nth(1)
            .unwrap_or_else(|| panic!("{view}: no body lane\n{svg}"));
        let body = &body[..body.find("</g>").unwrap()];
        assert!(!body.contains("<circle"), "{view}: {body}");
        assert!(body.contains("<title>body: run</title>"), "{view}: {body}");
        let line = body
            .split(r#"<line class="point-fg moment""#)
            .nth(1)
            .unwrap_or_else(|| panic!("{view}: no dotted line\n{body}"));
        assert!(line.contains("stroke-dasharray"), "{view}: {line}");
        let tall = (num(line, "y2") - num(line, "y1")).abs();
        assert!(
            (tall - 80.0).abs() < 1.0,
            "{view}: the line is {tall}px, not 80"
        );

        let coffee = svg
            .split(r#"<g class="field" data-field="coffee">"#)
            .nth(1)
            .unwrap_or_else(|| panic!("{view}: no coffee lane\n{svg}"));
        let coffee = &coffee[..coffee.find("</g>").unwrap()];
        assert!(
            coffee.contains(r#"<circle class="point-fg""#),
            "{view}: {coffee}"
        );
        assert!(!coffee.contains("moment"), "{view}: {coffee}");
    }
}

/// da-xo58u: a moment is a dotted line where the field holds an active state
/// at its instant, whatever the moment itself says, and a dot, as an occur
/// is, where it holds `false`, TRACKED, IGNORED or nothing yet. Asks the day
/// and the now view the same, as the view's own SVG answers it.
#[test]
fn a_moment_asks_the_state_the_field_holds_at_its_instant() {
    let env = Env::new();
    let at = |clock: &str| format!("2026-04-27T{clock}+00:00");
    let log = |args: &[&str], clock: &str| {
        let t = at(clock);
        env.run(&[args, &["-t", &t]].concat());
    };
    let moment = |field: &str, state: &str, clock: &str| {
        log(&["switch", field, state, "-m"], clock);
    };

    log(&["switch", "rest", "rest"], "08:00");
    moment("rest", "run", "09:00");
    log(&["switch", "off", "false"], "10:00");
    moment("off", "run", "11:00");
    log(&["switch", "ignored", "IGNORED"], "13:00");
    moment("ignored", "run", "14:00");
    log(&["switch", "tracked", "TRACKED"], "13:00");
    moment("tracked", "run", "14:00");
    log(&["switch", "offmoment", "rest"], "08:00");
    moment("offmoment", "false", "09:00");
    moment("first", "run", "09:00");
    // The state from that instant on, either way across a transition. One
    // field holds one row at an instant, so the transition is a block's edge.
    log(&["switch", "rising", "false"], "08:00");
    log(&["start", "rising", "1h"], "10:00");
    moment("rising", "x", "09:00");
    log(&["switch", "falling", "run"], "08:00");
    log(&["end", "falling", "1h"], "10:00");
    moment("falling", "x", "09:00");
    // A block is the state it holds, and hands the field back as it ends.
    log(&["switch", "inblock", "false"], "08:00");
    log(&["start", "inblock", "2h"], "11:00");
    moment("inblock", "x", "10:00");
    log(&["switch", "pastblock", "false"], "08:00");
    log(&["start", "pastblock", "2h"], "11:00");
    moment("pastblock", "x", "11:01");
    // An occur is no moment, inside an active state too.
    log(&["switch", "coffee", "run"], "08:00");
    log(&["occur", "coffee"], "09:00");

    let day = [
        "dayview",
        "--width",
        "300",
        "--day-height",
        "200",
        "--end-date",
        "2026-04-27",
    ];
    let end = at("16:00");
    let now = [
        "nowview",
        "--height",
        "200",
        "--context",
        "24h",
        "-t",
        &end,
        "-o",
        "-",
    ];
    let wanted = [
        ("rest", true),
        ("off", false),
        ("ignored", false),
        ("tracked", false),
        ("offmoment", true),
        ("first", false),
        ("rising", true),
        ("falling", false),
        ("inblock", true),
        ("pastblock", false),
        ("coffee", false),
    ];
    for args in [&day[..], &now[..]] {
        let svg = env.run(args);
        let drawn = wanted.map(|(field, _)| {
            let lane = svg
                .split(&format!(r#"<g class="field" data-field="{field}">"#))
                .nth(1)
                .unwrap_or_else(|| panic!("{args:?}: no {field} lane\n{svg}"));
            let lane = &lane[..lane.find("</g>").unwrap()];
            let line = lane.contains(r#"<line class="point-fg moment""#);
            // A dot is the field's kind glyph (da_2phqitig), a moment field's the circle.
            let dot = lane.contains(r#"<circle class="point-fg""#)
                || lane.contains(r#"<text class="point-fg""#);
            assert_ne!(line, dot, "{args:?} {field}: {lane}");
            (field, line)
        });
        assert_eq!(drawn, wanted, "{args:?}");
    }
}

/// da-yc5vi: the symbol was the glyph. An old flag is refused, naming the
/// new one; a spec given an old key reads it as the new, and is stored and
/// shown with the new alone.
#[test]
fn the_glyph_flags_are_refused_and_the_keys_read_as_symbol() {
    let env = Env::new();
    for (old, value) in [
        ("glyph", "▲"),
        ("state-glyph", "s=▲"),
        ("glyph-by", "size"),
        ("glyph-map", "big=☕"),
        ("glyph-scale", "2"),
        ("glyph-aspect", "2"),
    ] {
        let err = env.fails(&[
            "setup",
            "coffee",
            "--verb",
            "occur",
            &format!("--{old}"),
            value,
        ]);
        let new = old.replace("glyph", "symbol");
        assert!(err.contains(&format!("--{old} is now --{new}")), "{err}");
    }
    env.run(&[
        "setup",
        "coffee",
        "--from-json",
        r#"{"verb":"occur","glyph":"▲","glyph_by":{"key":"size","map":{"big":"☕"}},"glyph_scale":2}"#,
    ]);
    let shown: serde_json::Value =
        serde_json::from_str(&env.run(&["setup", "coffee", "--json"])).unwrap();
    assert_eq!(shown["symbol"], "▲", "{shown}");
    assert_eq!(shown["symbol_by"]["map"]["big"], "☕", "{shown}");
    assert_eq!(shown["symbol_scale"], 2.0, "{shown}");
    let stored = env.run(&["get", "spec:coffee"]);
    assert!(!stored.contains("glyph"), "{stored}");
    assert!(stored.contains(r#"symbol: "▲""#), "{stored}");
    env.run(&["occur", "coffee", "size=big"]);
    env.run(&["occur", "coffee"]);
    assert_eq!(env.svg_marks("coffee"), ["☕", "▲"]);
}

/// da-ro5xm, da-cepjy: a spec that named `key_above` / `key_below` draws its
/// dot's keys over it and under it as before, in the dayview and the nowview
/// alike, and is saved as two labels; an entry without the key prints
/// nothing there, and a long value is cut.
#[test]
fn an_old_spec_prints_its_keys_over_and_under_and_saves_as_labels() {
    let env = Env::new();
    env.run(&[
        "occur",
        "weight",
        "-t",
        "-30",
        "weight=75.2",
        "note=after the long run",
    ]);
    env.run(&["occur", "weight", "-t", "-20", "note=ok"]);
    env.run(&[
        "setup",
        "weight",
        "--from-json",
        r#"{"field":"weight","verb":"occur","key_above":"weight","key_below":"note"}"#,
    ]);
    let labels = |svg: &str| -> Vec<(String, String)> {
        svg.split(r#"<text class="point-label "#)
            .skip(1)
            .map(|t| {
                let side = t.split('"').next().unwrap().to_string();
                let text = t.split('>').nth(1).unwrap().split('<').next().unwrap();
                (side, text.to_string())
            })
            .collect()
    };
    let want = |a: &str, b: &str| (a.to_string(), b.to_string());
    let want = vec![
        want("over", "75.2"),
        want("under", "after the…"),
        want("under", "ok"),
    ];
    assert_eq!(labels(&env.run(&["dayview", "-n", "2"])), want);
    assert_eq!(labels(&env.run(&["nowview", "--context", "1h"])), want);
    let shown = env.run(&["setup", "weight"]);
    assert!(
        shown.contains("labels  weight over · note under"),
        "{shown}"
    );
    let stored = env.run(&["setup", "weight", "--json"]);
    let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(
        stored["labels"],
        serde_json::json!([
            {"show": "weight", "at": "over"},
            {"show": "note", "at": "under"},
        ])
    );
    assert!(stored.get("key_above").is_none(), "{stored}");
}

/// da-cepjy: a bar prints its labels too, each showing a key, the field,
/// the entry's time or its state; a position no label has is refused.
#[test]
fn a_bar_prints_its_field_time_state_and_keys() {
    let env = Env::new();
    env.run(&["switch", "mood", "calm", "-y", "-t", "09:00", "why=tea"]);
    env.run(&["switch", "mood", "busy", "-y", "-t", "11:00"]);
    let json = serde_json::json!({"field": "mood", "verb": "switch", "labels": [
        {"show": "why", "at": "inside-start"},
        {"show": "field", "at": "over-start"},
        {"show": "at", "at": "under-end"},
        {"show": "state", "at": "outside-end"},
    ]});
    env.run(&["setup", "mood", "--from-json", &json.to_string()]);
    let svg = env.run(&["dayview", "-n", "2"]);
    let labels: Vec<(String, String)> = (svg.split(r#"<text class="point-label "#).skip(1))
        .map(|t| {
            let at = t.split('"').next().unwrap().to_string();
            let text = t.split('>').nth(1).unwrap().split('<').next().unwrap();
            (at, text.to_string())
        })
        .collect();
    let has = |at: &str, text: &str| labels.contains(&(at.to_string(), text.to_string()));
    assert!(
        has("inside-start", "tea") && has("over-start", "mood"),
        "{labels:?}"
    );
    assert!(
        has("under-end", "09:00") && has("outside-end", "calm"),
        "{labels:?}"
    );
    assert!(
        has("under-end", "11:00") && has("outside-end", "busy"),
        "{labels:?}"
    );
    assert_eq!(
        labels.iter().filter(|(_, t)| t == "tea").count(),
        1,
        "{labels:?}"
    );

    let bad = serde_json::json!({"field": "mood", "verb": "switch", "labels": [{"show": "why", "at": "above"}]});
    let refused = env.fails(&["setup", "mood", "--from-json", &bad.to_string()]);
    assert!(refused.contains("no label position 'above'"), "{refused}");
}
