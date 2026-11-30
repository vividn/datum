//! Pure-Rust SVG renderer for [`DayviewLayout`].
//!
//! Produces a self-contained SVG document string. No external CSS/JS,
//! no popover (per bead da-vp7 — the SvelteKit frontend handles
//! interactivity). Each mark carries what it is as data attributes and a
//! `<title>`, so any SVG viewer names it on hover (da-s5da), and each day
//! says which span of time its axis covers, for a viewer that maps a
//! pointer to an instant.
//!
//! Visual style mirrors datum's TypeScript dayview output:
//! - Black background.
//! - Hourly gridlines (40% opacity every 3rd hour, 10% otherwise).
//! - Per-day stack with date labels on the side adjacent to the data area
//!   (left for horizontal, top for vertical — see bead da-tbe).
//! - Per-field band rendering: solid blocks, multi-state diagonal stripes,
//!   point markers, each its coloured symbol alone (da-qietq).
//! - Yellow dashed "now" line on today's row only.
//! - A day the clock jumped in (da-1v9gp): the times that never happened
//!   hatched grey, the times that happened twice a lane each, and the UTC
//!   offset written at each end.
//! - Warning icon next to date labels for days with integrity findings,
//!   and a red dotted line across the day at each one (da-0lful).
//! - Time-axis strip on the side opposite the date labels (bottom for
//!   horizontal, left for vertical).

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::dayview::{
    BlockFill, DayviewAxisTick, DayviewLayout, LabelAt, MarkLabel, Orientation, RenderedBlock,
    RenderedDay, RenderedField, RenderedPoint, RenderedSpan, STANDARD_DOT,
};

pub(crate) const NOW_LINE_COLOR: &str = "#ffcc00";
const BG_COLOR: &str = "black";
const TEXT_COLOR: &str = "white";
const AXIS_COLOR: &str = "white";
const ERROR_COLOR: &str = "#ff0000";
/// Per-stripe width (px) in multi-state diagonal patterns. Matches the
/// original TS `stripeWidth = 8`.
const STRIPE_WIDTH_PX: f64 = 8.0;
/// A moment's dotted line (da-lqo7x), and the width of the strip under it
/// that takes the pointer.
const MOMENT_STROKE_PX: f64 = 2.0;
const MOMENT_HIT_PX: f64 = 8.0;

/// Advance width of one character as a fraction of the font size. The
/// renderer has no font engine, so axis-label placement (and the geometry
/// tests that check it) estimate text extents with this ratio.
///
/// Calibrated for a MONOSPACED face (0.6 is its standard advance), which is
/// what everything but the date labels and the hour axis still draws in.
/// Those two are proportional (da-l3tzj) and stay under it for the strings
/// they carry, measured once in each face named below: the hours are
/// digits, 0.556 em in Arial and its metric twins, and the date labels a
/// closed set (`Wed`, `May 22`, `2026`) whose widest is 3.08 em in Times
/// against the 4 em strip they are given. Those numbers were measured
/// outside the renderer (fontTools, against the closed label alphabet):
/// `svg_text_geometry.rs` estimates with this same ratio, so it cannot
/// check it.
pub const CHAR_ADVANCE_RATIO: f64 = 0.6;

/// The date labels' face: v2's, which set none and so took librsvg's
/// default. Named before the generic family because a PNG maps every
/// generic family to the first face it finds.
const DATE_LABEL_FONT: &str = "'Times New Roman', 'Liberation Serif', serif";
/// The hour axis's face, as v2's (d3's `sans-serif`), named for the same
/// reason. Its labels are stroked as v2's are, which thickens the ink
/// without moving the advance [`text_width`] estimates, as bold would.
pub(crate) const AXIS_LABEL_FONT: &str = "Arial, 'Liberation Sans', Helvetica, sans-serif";
/// A digit's height as a fraction of the font size (0.716 in Arial).
const DIGIT_HEIGHT_RATIO: f64 = 0.72;
/// How far a tick, and each of the axis's end hooks, reaches out of the
/// axis line: d3's `tickSize`, as v2 drew it.
pub const TICK_LENGTH: f64 = 6.0;

/// Estimated rendered width (px) of `label` at `font_size`.
pub fn text_width(label: &str, font_size: f64) -> f64 {
    label.chars().count() as f64 * font_size * CHAR_ADVANCE_RATIO
}

/// The largest a time axis's labels grow (da-a2cxp): the size dayview's
/// default 15px strip draws its hour digits at, which reads as a label, as
/// a chart axis's 10-12px does. Past it a strip only gains room: nowview's
/// 22px one drew 21px digits, «way too big». A vertical strip's
/// `time_axis_height` is its WIDTH, which holds the text rather than sets
/// its size (da-78evn).
pub const AXIS_LABEL_MAX: f64 = (15.0 - TICK_LENGTH - 1.0) / DIGIT_HEIGHT_RATIO;

/// The time axis's label font size: in a horizontal strip the digits fill
/// it from a pixel past the ticks to its bottom edge (da-l3tzj), and in a
/// vertical one it is the strip less a little air, either no larger than
/// [`AXIS_LABEL_MAX`]. `0` — a strip too thin for text — draws no labels.
pub fn axis_label_size(orientation: Orientation, time_axis_height: f64) -> f64 {
    if time_axis_height <= 6.0 {
        return 0.0;
    }
    let size = match orientation {
        Orientation::Horizontal => (time_axis_height - TICK_LENGTH - 1.0) / DIGIT_HEIGHT_RATIO,
        Orientation::Vertical => time_axis_height - 6.0,
    };
    size.clamp(6.0, AXIS_LABEL_MAX)
}

/// How far a vertical axis's labels sit left of its baseline: their
/// right-hand end, which is what a strip wide enough for them must clear.
pub const VERTICAL_AXIS_LABEL_INSET: f64 = 6.0;

/// Minimum blank space (px) between two adjacent axis labels, and between
/// a label and whatever an overlay reserves at the end of the axis.
pub(crate) const AXIS_LABEL_GAP: f64 = 4.0;

/// The space between now and the line beside it, and between the now chunk
/// and a future drawn past it (da-9g3bf): the past stops short of the line,
/// so it never reads as more time spent in a state than there was. Wide
/// enough to tell the strip from the timeline at a glance (da-6csum,
/// vividn: «Increase the gap between the timeline and the now section»).
pub(crate) const NOW_GAP: f64 = 6.0;

/// Where a day's now strip puts its chunk along the time axis.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NowChunk {
    /// Now: where the past ends.
    pub now: f64,
    /// The chunk's ends: a gap past now, and the strip's far edge — or a
    /// gap short of it, when the future is drawn on beyond.
    pub from: f64,
    pub to: f64,
    pub future: bool,
}

/// How far along the time axis anything is drawn: its extent, or past it
/// when a future is drawn beyond a now strip (da-9g3bf).
fn drawn_extent(layout: &DayviewLayout) -> f64 {
    (layout.days.iter().flat_map(|d| &d.spans))
        .map(|s| s.time_offset + s.time_extent)
        .fold(layout.time_axis_extent, f64::max)
}

/// Where the axis strip's baseline and labels end: what is drawn, but not
/// what a flowing picture draws ahead behind its now-line.
fn axis_end(layout: &DayviewLayout, opts: DayviewSvgOpts<'_>) -> f64 {
    if opts.flow {
        layout.time_axis_extent
    } else {
        drawn_extent(layout)
    }
}

/// `day`'s now chunk, or `None` when it draws no now strip. The snapshot,
/// with no time axis, is all strip and no gap.
pub(crate) fn now_chunk(layout: &DayviewLayout, day: &RenderedDay) -> Option<NowChunk> {
    let (now, w) = (day.now_time_pos?, layout.right_panel_width);
    if w <= 0.0 {
        return None;
    }
    let future = now < layout.time_axis_extent - 1e-9;
    let gap = if layout.time_axis_extent > 0.0 {
        NOW_GAP.min(w / 4.0)
    } else {
        0.0
    };
    Some(NowChunk {
        now,
        from: now + gap,
        to: now + w - if future { gap } else { 0.0 },
        future,
    })
}

/// What one field's band carries in the strip the layout reserved beside
/// the data area ([`DayviewLayout::right_panel_width`]). Nowview fills it
/// with the state each field is in *right now* (da-nk84); the fill is
/// painted with the field's own blocks, so it reads as the lane running
/// on past the now-line.
#[derive(Debug, Clone)]
pub struct RightPanelFill {
    pub field: String,
    pub fill: BlockFill,
    /// The hid of the entry that OPENED the state the strip is painted in
    /// (da-6hg6v) — the chunk is that entry's open block, so it names it
    /// like any other mark. `None` when the state came from no single row.
    pub id: Option<String>,
}

/// Knobs the nowview overlay needs the dayview renderer to honour.
#[derive(Debug, Clone, Copy, Default)]
pub struct DayviewSvgOpts<'a> {
    /// A stretch of the time axis, in its own coordinates, owned by text an
    /// overlay writes on the axis strip (nowview's «now», da-ljs7b). A tick
    /// label beside it is moved off it, to the side its tick is on, or gives
    /// way when that leaves no room.
    pub axis_keep_out: Option<(f64, f64)>,
    /// Per-field fills for the reserved right panel, matched to bands by
    /// name. Only the day carrying the now-line gets them; a field absent
    /// from the slice leaves its strip empty.
    pub right_panel_fills: &'a [RightPanelFill],
    /// The picture is slid along with the clock by its viewer (nowview's
    /// `--ahead`, da-hklaz): each lane's blocks and dots are drawn in a
    /// `.flow` group, clipped at the now-line so what is drawn ahead of now
    /// waits behind it, and the now strip outside it, where it stays.
    pub flow: bool,
    /// The clock times written on the clock strip
    /// ([`DayviewLayout::clock_axis_height`], da-b9glf), each a solid line
    /// across the bands: in a `.flow` group when the picture flows, so they
    /// move with the data.
    pub clock_marks: &'a [ClockMark],
    /// The stretch of the time axis no clock mark's label is written on: what
    /// the picture writes in the clock strip itself (nowview's clock, da-slzde).
    pub clock_keep_out: Option<(f64, f64)>,
    /// The bands' data alone (`dayview --data-layer`, da-0e06p): no
    /// gridlines and no now-line, which its viewer draws over a crop of it.
    pub data_layer: bool,
}

/// A clock time the clock strip writes: nowview's `12:25`.
#[derive(Debug, Clone)]
pub struct ClockMark {
    pub ms: i64,
    pub label: String,
}

/// The clip a flowing picture's `.flow` groups are drawn under, and its id:
/// everything before the now-line, which the clip does not move with.
///
/// The id is the clip's own geometry, so two pictures inlined in one page
/// that share an id share the clip too.
fn flow_clip(layout: &DayviewLayout, geom: &PlotGeom, now: f64) -> (String, String) {
    const FAR: f64 = 1e5;
    let (tag, x, y, w, h) = match layout.orientation {
        Orientation::Horizontal => ('x', -FAR, -FAR, FAR + geom.data_x + now, 2.0 * FAR),
        Orientation::Vertical => ('y', -FAR, -FAR, 2.0 * FAR, FAR + geom.data_y + now),
    };
    let id = format!("flow-past-{tag}{}", (now * 100.0).round() as i64);
    let clip = format!(
        r#"<clipPath id="{id}"><rect x="{x}" y="{y}" width="{w}" height="{h}"/></clipPath>"#
    );
    (id, clip)
}

/// SVG (x, y) origin of the data-area within the plot, plus the cross-axis
/// extent across all stacked days. Pre-computed once per render so all
/// element-emitting helpers stay terse.
struct PlotGeom {
    data_x: f64,
    data_y: f64,
    /// Cross-axis pixel extent across all days (= n*day_height + (n-1)*idm).
    cross_total: f64,
}

impl PlotGeom {
    fn new(layout: &DayviewLayout) -> Self {
        let cross_total = layout.days.len() as f64 * layout.day_height
            + (layout.days.len().saturating_sub(1)) as f64 * layout.interday_margin;
        match layout.orientation {
            // Date-label strip on the left, time-axis strip at the bottom.
            Orientation::Horizontal => Self {
                data_x: layout.label_width + layout.allday_width,
                data_y: 0.0,
                cross_total,
            },
            // Date-label strip on top, time-axis strip on the left.
            Orientation::Vertical => Self {
                data_x: layout.time_axis_height,
                data_y: layout.label_width + layout.allday_width,
                cross_total,
            },
        }
    }
}

/// Map orientation-neutral (time, cross) → SVG (x, y) within the plot.
/// `cross` is a coordinate, not an anchor: a band passes its near edge
/// (`cross_offset`) and a dot its centre (`cross_offset + cross_extent / 2`),
/// both from the one convention on `ResolvedPosition`
/// (`crates/datum-core/src/field_spec/presentation.rs`).
fn to_xy(layout: &DayviewLayout, geom: &PlotGeom, time: f64, cross: f64) -> (f64, f64) {
    match layout.orientation {
        Orientation::Horizontal => (geom.data_x + time, geom.data_y + cross),
        Orientation::Vertical => (geom.data_x + cross, geom.data_y + time),
    }
}

/// The root's style: the picture's text is not selectable (da-mu5op).
pub(crate) const NO_SELECT: &str =
    "user-select:none;-webkit-user-select:none;-webkit-touch-callout:none";

/// Render `layout` to an SVG document string.
pub fn render_dayview_svg(layout: &DayviewLayout) -> String {
    render_dayview_svg_with(layout, DayviewSvgOpts::default())
}

/// [`render_dayview_svg`] with room left for a caller-drawn overlay.
pub fn render_dayview_svg_with(layout: &DayviewLayout, opts: DayviewSvgOpts<'_>) -> String {
    let mut out = String::with_capacity(8192);
    let mut defs = String::new();
    let mut patterns: HashMap<String, String> = HashMap::new();
    let mut icons: HashSet<&str> = HashSet::new();
    let mut hatched = false;
    let geom = PlotGeom::new(layout);
    let flow_now = (layout.days.iter().find_map(|d| d.now_time_pos)).filter(|_| opts.flow);
    let flow_open = match flow_now {
        Some(now) => {
            let (id, clip) = flow_clip(layout, &geom, now);
            defs.push_str(&clip);
            format!(r#"<g clip-path="url(#{id})"><g class="flow">"#)
        }
        None => String::new(),
    };
    let flow_close = if flow_now.is_some() { "</g></g>" } else { "" };

    // The picture is pressed and tapped, not copied: none of its text — a
    // point's symbol least of all — is selectable, and a long press raises
    // no iOS callout (da-mu5op). An attribute and not a `<style>`, which
    // datum.day strips from an inlined SVG as page-wide.
    let _ = write!(
        &mut out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}" style="{NO_SELECT}">"#,
        w = layout.width,
        h = layout.height,
    );
    let _ = write!(
        &mut out,
        r#"<rect class="bg" width="100%" height="100%" fill="{bg}"/>"#,
        bg = BG_COLOR,
    );

    // Plot group: translate inward by margin so plot coords are 0,0-origin.
    let _ = write!(
        &mut out,
        r#"<g class="plot" transform="translate({mx},{my})">"#,
        mx = layout.margin,
        my = layout.plot.y,
    );

    // A now-line with no strip beside it is drawn here, under every mark,
    // so a moment logged at now stands over it (da-adoxf), as nowview's does.
    // Everything after is over it: the gridlines, and where it runs on
    // through the time axis, the axis's ticks and labels.
    let under_marks = out.len();
    let mut under = String::new();

    // Per-day rendering.
    for (i, day) in layout.days.iter().enumerate() {
        // The date-label strip: group and lines; the warning icon comes last.
        // A zero-width strip is a caller drawing its own date labels (or
        // none at all) — there is no column to write into, so nothing is
        // emitted rather than a label at a negative x (da-55ru).
        if layout.label_width > 0.0 {
            // Positioned at the start of this day's slot along the cross
            // axis, centered on the perpendicular dim.
            let (label_group_x, label_group_y) = match layout.orientation {
                Orientation::Horizontal => (0.0, day.day_offset),
                Orientation::Vertical => (geom.data_x + day.day_offset, 0.0),
            };
            let _ = write!(
                &mut out,
                r#"<g class="day-label" data-day="{i}" transform="translate({lx},{ly})">"#,
                i = i,
                lx = label_group_x,
                ly = label_group_y,
            );
            let n_lines = day.label_lines.len().max(1);
            for (j, line) in day.label_lines.iter().enumerate() {
                let (lx, ly, anchor) = date_line_at(layout, j, n_lines);
                let _ = write!(
                    &mut out,
                    r#"<text class="date-label" x="{lx}" y="{ly}" dy="0.35em" fill="{c}" text-anchor="{a}" font-size="{fs}" font-family="{DATE_LABEL_FONT}">{txt}</text>"#,
                    c = TEXT_COLOR,
                    fs = layout.label_font_size,
                    a = anchor,
                    txt = escape_xml(line),
                );
            }
            out.push_str("</g>");
        }

        // Per-field bands — emitted in plot coords (no per-day transform);
        // helpers map (time, cross) → (x, y) per orientation.
        // A stretch's time axis in the root's user units: `data-lo` is
        // `data-from`, `data-hi` is `data-to`, along `data-axis`. A day is
        // one group per stretch (da-1v9gp), so each is a straight axis, and
        // `data-offset` is its clock in seconds east of UTC (da-3ctgr).
        let (axis, lo) = match layout.orientation {
            Orientation::Horizontal => ("x", layout.margin + geom.data_x),
            Orientation::Vertical => ("y", layout.margin + geom.data_y),
        };
        // The now strip is drawn with the first stretch that reaches it,
        // and every field with a state to paint there is drawn with it: a
        // strip pinned to the window's edge (da-6csum) may stand where a
        // field has nothing else to draw.
        let chunk = now_chunk(layout, day);
        let chunk_span = chunk.and_then(|c| {
            (day.spans.iter()).position(|s| c.now <= s.time_offset + s.time_extent + 1e-9)
        });
        for (si, span) in day.spans.iter().enumerate() {
            // A data layer's stretch that holds now says when it was drawn:
            // what still ran then is drawn on to the day's end, and a viewer
            // standing it in later knows which stretch it has not seen (da-8xy6u).
            let drawn = (day.now_time_pos.filter(|_| opts.data_layer))
                .map(|pos| (pos - span.time_offset) / span.time_extent.max(f64::MIN_POSITIVE))
                .filter(|f| (0.0..=1.0).contains(f))
                .map_or(String::new(), |f| {
                    let at =
                        span.start_ms + (f * (span.end_ms - span.start_ms) as f64).round() as i64;
                    format!(r#" data-drawn="{}""#, iso(at))
                });
            let _ = write!(
                &mut out,
                r#"<g class="day-data" data-day="{i}" data-from="{from}" data-to="{to}" data-axis="{axis}" data-lo="{lo}" data-hi="{hi}"{offset}{drawn}>"#,
                from = iso(span.start_ms),
                to = iso(span.end_ms),
                lo = lo + span.time_offset,
                hi = lo + span.time_offset + span.time_extent,
                offset =
                    (span.offset_s).map_or(String::new(), |s| format!(r#" data-offset="{s}""#)),
            );
            if !span.lane.is_empty() {
                let _ = write!(
                    &mut out,
                    r#"<path class="lane" d="{d}" fill="none" pointer-events="none"/>"#,
                    d = lane_path(layout, &geom, day, span),
                );
            }
            for field in &day.fields {
                let fills: Vec<_> = (opts.right_panel_fills.iter())
                    .filter(|r| r.field == field.field && chunk_span == Some(si))
                    .collect();
                let here = field.blocks.iter().any(|b| b.span == si)
                    || field.points.iter().any(|p| p.span == si && !p.allday);
                if day.spans.len() > 1 && !here && fills.is_empty() {
                    continue;
                }
                let _ = write!(
                    &mut out,
                    r#"<g class="field" data-field="{f}">"#,
                    f = escape_xml(&field.field),
                );
                // The reserved strip beyond the now-line: the lane running on
                // in whatever state it is in now (da-nk84). Painted with the
                // field's blocks so gridlines and the now-line still sit over
                // it, and positioned through `block_rect` so it follows the
                // orientation like any other block.
                // A flowing picture draws it after the lane's dots, outside
                // the group that moves.
                let mut strip = String::new();
                if let Some(c) = chunk {
                    for pf in &fills {
                        push_fill(
                            &mut strip,
                            &mut defs,
                            &mut patterns,
                            "now-chunk",
                            &pf.fill,
                            "rect",
                            &block_rect(
                                layout,
                                &geom,
                                day.day_offset + field.cross_offset,
                                field.cross_extent,
                                c.from,
                                c.to - c.from,
                            ),
                            field.cross_extent,
                            &now_chunk_close(pf.id.as_deref()),
                        );
                    }
                }
                out.push_str(&flow_open);
                for b in field.blocks.iter().filter(|b| b.span == si) {
                    let (tag, shape) = block_shape(layout, &geom, day, field, span, b);
                    push_fill(
                        &mut out,
                        &mut defs,
                        &mut patterns,
                        "block",
                        &b.fill,
                        tag,
                        &shape,
                        field.cross_extent,
                        &mark_close(
                            tag,
                            &field.field,
                            b.state_label.as_deref(),
                            b.id.as_deref(),
                            &[
                                ("from", Some(b.start_ms)),
                                ("to", Some(b.end_ms)),
                                ("created", b.created_ms),
                            ],
                            b.title.as_deref(),
                        ),
                    );
                }
                for b in field.blocks.iter().filter(|b| b.span == si) {
                    push_bar_labels(&mut out, layout, &geom, day, field, span, b);
                }
                if flow_now.is_none() {
                    out.push_str(&std::mem::take(&mut strip));
                }
                let mut whole = String::new();
                for p in field.points.iter().filter(|p| p.span == si && !p.allday) {
                    // A mark up to now stands past the clip, whole over the
                    // edge between the history and the now strip (da-7257d);
                    // one still to come waits behind the clip.
                    let sink = match flow_now {
                        Some(now) if p.time_pos <= now => &mut whole,
                        _ => &mut out,
                    };
                    // A dot in a lane is the lane's size (da-1v9gp).
                    let (near, far) = span.lane_at(p.time_pos);
                    let cross = near * layout.day_height + (far - near) * p.cross_pos;
                    let (cx, cy) = to_xy(layout, &geom, p.time_pos, day.day_offset + cross);
                    let outer_r = p.r * (far - near);
                    let icon =
                        (field.icon.as_deref()).filter(|svg| p.icon && svg.starts_with("<svg"));
                    // A state change at an instant is a dotted line across its
                    // lane (da-lqo7x), and the mark under it a strip wider than
                    // the line, as the disc is a dot's. A glyph or icon the
                    // person chose for it is still drawn as the dot it is.
                    if p.moment && p.glyph.is_none() && icon.is_none() {
                        let half = field.cross_extent / 2.0 * (far - near);
                        let at = |t: f64, c: f64| to_xy(layout, &geom, t, day.day_offset + c);
                        let (x1, y1) = at(p.time_pos - MOMENT_HIT_PX / 2.0, cross - half);
                        let (x2, y2) = at(p.time_pos + MOMENT_HIT_PX / 2.0, cross + half);
                        let _ = write!(
                            sink,
                            r#"<rect class="point-bg" x="{x}" y="{y}" width="{w}" height="{h}" fill="{c}" fill-opacity="0"{close}"#,
                            x = x1.min(x2),
                            y = y1.min(y2),
                            w = (x2 - x1).abs(),
                            h = (y2 - y1).abs(),
                            c = p.fg_color,
                            close = mark_close(
                                "rect",
                                &field.field,
                                p.state_label.as_deref(),
                                p.id.as_deref(),
                                &[("at", Some(p.time_ms)), ("created", p.created_ms)],
                                p.title.as_deref(),
                            ),
                        );
                        let (x1, y1) = at(p.time_pos, cross - half);
                        let (x2, y2) = at(p.time_pos, cross + half);
                        let _ = write!(
                            sink,
                            r#"<line class="point-fg moment" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{c}" stroke-width="{MOMENT_STROKE_PX}" stroke-dasharray="3 2" pointer-events="none"/>"#,
                            c = p.fg_color,
                        );
                        continue;
                    }
                    let aspect = field.glyph_aspect;
                    push_labels(sink, p, (cx, cy), outer_r, aspect, layout.orientation);
                    push_dot(sink, &mut defs, &mut icons, field, p, (cx, cy), outer_r);
                }
                out.push_str(flow_close);
                out.push_str(&strip);
                if !whole.is_empty() {
                    let _ = write!(&mut out, r#"<g class="flow">{whole}</g>"#);
                }
                out.push_str("</g>");
            }
            if !span.lane.is_empty() {
                out.push_str(&lane_edges(layout, &geom, day, span));
            }
            out.push_str("</g>");
        }

        // The ALLDAY band (da-bz9pb): each full-day mark at its field's
        // height, in its column before the time axis. `data-width` is how far
        // back it reaches, for a viewer that lifts it out from before a
        // picture with no band of its own (datum.day's strip).
        if day.allday_width > 0.0 {
            let _ = write!(
                &mut out,
                r#"<g class="allday" data-day="{i}" data-width="{w}">"#,
                w = day.allday_width,
            );
            for field in &day.fields {
                let marks: Vec<_> = field.points.iter().filter(|p| p.allday).collect();
                if marks.is_empty() {
                    continue;
                }
                let _ = write!(
                    &mut out,
                    r#"<g class="field" data-field="{f}">"#,
                    f = escape_xml(&field.field),
                );
                for p in marks {
                    let xy = to_xy(layout, &geom, p.time_pos, day.day_offset + p.cross_pos);
                    push_labels(&mut out, p, xy, p.r, field.glyph_aspect, layout.orientation);
                    push_dot(&mut out, &mut defs, &mut icons, field, p, xy, p.r);
                }
                out.push_str("</g>");
            }
            out.push_str("</g>");
        }

        // The clock's jumps (da-1v9gp): the times that never happened,
        // hatched, and the offset at each end of a stretch. Neither takes
        // the pointer: a press there is a press on the day's ground.
        for zone in &day.dead_zones {
            if !std::mem::replace(&mut hatched, true) {
                let _ = write!(
                    &mut defs,
                    r##"<pattern id="{DEAD_ZONE_ID}" patternUnits="userSpaceOnUse" width="6" height="6" patternTransform="rotate(45)"><rect width="2" height="6" fill="#808080"/></pattern>"##,
                );
            }
            let _ = write!(
                &mut out,
                r##"<rect class="dead-zone" {shape} fill="url(#{DEAD_ZONE_ID})" pointer-events="none"/>"##,
                shape = block_rect(
                    layout,
                    &geom,
                    day.day_offset,
                    layout.day_height,
                    zone[0],
                    zone[1]
                ),
            );
        }
        for label in &day.zone_labels {
            let (x, y) = to_xy(
                layout,
                &geom,
                label.time_pos,
                day.day_offset + label.cross_pos,
            );
            // Across the band, along the end it names: turned upright when
            // the band runs sideways, its foot toward that end (vividn,
            // 2026-10-26: «so that the bottom edge of the text touches the
            // bar it describes»). Turned about its own center, which
            // the group puts in place: a page that counter-scales text
            // about its center (datum.day's strip) moves the origin of the
            // text's own transform there, and a turn about (x, y) then
            // threw the label to about (2x, 2y), off the band (da-0b9z4).
            let turn = match (layout.orientation, label.names_earlier) {
                (Orientation::Horizontal, true) => r#" transform="rotate(90)""#,
                (Orientation::Horizontal, false) => r#" transform="rotate(-90)""#,
                (Orientation::Vertical, _) => "",
            };
            let _ = write!(
                &mut out,
                r#"<g transform="translate({x} {y})"><text class="zone-label" dy="0.35em" text-anchor="middle"{turn} font-size="{fs}" fill="{c}" stroke="{bg}" stroke-width="2" paint-order="stroke" pointer-events="none">{txt}</text></g>"#,
                fs = label.font_size,
                c = TEXT_COLOR,
                bg = BG_COLOR,
                txt = escape_xml(&label.text),
            );
        }

        // What `check integrity` finds at an instant (da-0lful): a red
        // dotted line across the lane of the stretch it is in, the whole
        // day where the clock did not change (da-xq6cq), and the field's
        // name at its start. The warning icon is the day label's alone
        // (da-0w8le). A flowing picture slides them with its lanes (da-bj14t).
        if !day.errors.is_empty() {
            out.push_str(&flow_open);
        }
        for e in &day.errors {
            let field = escape_xml(&e.field);
            let h = layout.day_height;
            let (near, far) = day
                .spans
                .get(e.span)
                .map_or((0.0, 1.0), |s| s.lane_at(e.time_pos));
            let (x1, y1) = to_xy(layout, &geom, e.time_pos, day.day_offset + near * h);
            let (x2, y2) = to_xy(layout, &geom, e.time_pos, day.day_offset + far * h);
            let fs = (h * 0.12).clamp(7.0, 11.0);
            // Before the line in time, on the row the field's dots are drawn
            // on in that lane (vividn, 2026-11-07, da-9sjt5).
            let cross = near * h + (far - near) * e.cross_pos;
            let (cx, cy) = to_xy(layout, &geom, e.time_pos, day.day_offset + cross);
            let (lx, ly, anchor) = match layout.orientation {
                Orientation::Horizontal => (cx - 2.0, cy, "end"),
                Orientation::Vertical => (cx, cy - 2.0, "middle"),
            };
            let _ = write!(
                &mut out,
                r#"<g class="integrity-error" data-field="{field}" data-at="{at}"><title>{field}: {what}</title><line class="error-line" x1="{x1}" x2="{x2}" y1="{y1}" y2="{y2}" stroke="{ERROR_COLOR}" stroke-width="1.5" stroke-dasharray="3,3" pointer-events="none"/><text class="error-label" x="{lx}" y="{ly}"{dy} text-anchor="{anchor}" font-size="{fs}" fill="{ERROR_COLOR}" stroke="{BG_COLOR}" stroke-width="2" paint-order="stroke" pointer-events="none">{field}</text>"#,
                at = iso(e.time_ms),
                what = escape_xml(&e.what),
                dy = match layout.orientation {
                    Orientation::Horizontal => r#" dy="0.35em""#,
                    Orientation::Vertical => "",
                },
            );
            out.push_str("</g>");
        }
        if !day.errors.is_empty() {
            out.push_str(flow_close);
        }

        // The day's warning icon, in its date label's box and never in the
        // band (da-0w8le, da-p8kn4).
        if day.has_error && layout.label_width > 0.0 {
            let (icon_x, icon_y, icon_size) = warning_icon_place(layout, day);
            let (icon_x, icon_y) = match layout.orientation {
                Orientation::Horizontal => (icon_x, day.day_offset + icon_y),
                Orientation::Vertical => (geom.data_x + day.day_offset + icon_x, icon_y),
            };
            let _ = write!(
                &mut out,
                r#"<g class="day-error" data-day="{i}" transform="translate({x},{y})">"#,
                x = icon_x,
                y = icon_y,
            );
            push_warning_icon(&mut out, icon_size);
            out.push_str("</g>");
        }
    }

    // Time axis — bottom strip in horizontal, left strip in vertical.
    if layout.time_axis_height > 0.0 {
        emit_time_axis(&mut out, layout, &geom, opts);
    }

    // Hourly gridlines spanning the full data area perpendicular to time.
    // Drawn AFTER per-day bands and the axis so the semi-transparent lines
    // overlay the data (matches original datum z-order — see dayview.ts).
    // 40% opacity every 3rd hour, 10% otherwise. A data layer has none.
    // Beside a clock strip these are times relative to an instant, which
    // are dotted: a solid line is a clock time, as on the dayview (da-b9glf).
    let dash = if layout.clock_axis_height > 0.0 {
        r#" stroke-dasharray="2,3""#
    } else {
        ""
    };
    for tick in layout.axis_ticks.iter().filter(|_| !opts.data_layer) {
        let opacity = if tick.is_major { 0.4 } else { 0.1 };
        let (x1, y1, x2, y2) = match layout.orientation {
            Orientation::Horizontal => {
                let x = geom.data_x + tick.time_pos;
                (x, geom.data_y, x, geom.data_y + geom.cross_total)
            }
            Orientation::Vertical => {
                let y = geom.data_y + tick.time_pos;
                (geom.data_x, y, geom.data_x + geom.cross_total, y)
            }
        };
        let _ = write!(
            &mut out,
            r#"<line class="gridline" x1="{x1}" x2="{x2}" y1="{y1}" y2="{y2}" stroke="white" stroke-opacity="{op}"{dash}/>"#,
            op = opacity,
        );
    }

    if layout.clock_axis_height > 0.0 && !opts.data_layer {
        emit_clock_axis(&mut out, layout, &geom, opts, &flow_open);
    }

    // Per-day now-lines. Beside a now strip, emitted last so they sit above
    // gridlines and data; with none, under the marks (`under_marks`).
    // A plot with no time axis (nowview's snapshot) has no line to draw,
    // and a data layer leaves it to its viewer.
    for day in layout.days.iter().filter(|_| !opts.data_layer) {
        let Some(nt) = day.now_time_pos.filter(|_| layout.time_axis_extent > 0.0) else {
            continue;
        };
        // Beside a now strip the line is finer and stands a gap past now,
        // and a second closes the chunk when the future is drawn on beyond
        // it (da-9g3bf).
        let chunk = now_chunk(layout, day);
        let (stroke, dash) = if chunk.is_some() {
            (1, "2,2")
        } else {
            (2, "4,2")
        };
        let sink = if chunk.is_some() {
            &mut out
        } else {
            &mut under
        };
        let mut line = |class: &str, extra: &str, (x1, y1, x2, y2): (f64, f64, f64, f64)| {
            let _ = write!(
                sink,
                r#"<line class="{class}" x1="{x1}" x2="{x2}" y1="{y1}" y2="{y2}"{extra} stroke="{c}" stroke-width="{stroke}" stroke-dasharray="{dash}"/>"#,
                c = NOW_LINE_COLOR,
            );
        };
        let across = |t: f64| match layout.orientation {
            Orientation::Horizontal => {
                let x = geom.data_x + t;
                (
                    x,
                    geom.data_y + day.now_extent_near,
                    x,
                    geom.data_y + day.now_extent_far,
                )
            }
            Orientation::Vertical => {
                // The axis strip is left of the first day, so that
                // day's line crosses it (da-78evn).
                let y = geom.data_y + t;
                let near = if day.now_extent_near <= 1e-9 {
                    layout.time_axis_height
                } else {
                    0.0
                };
                (
                    geom.data_x + day.now_extent_near - near,
                    y,
                    geom.data_x + day.now_extent_far,
                    y,
                )
            }
        };
        // Standing a gap past now, the line says where now is, in the
        // root's user units as `data-lo` is, for a reader measuring from it.
        let (at, extra) = match chunk {
            Some(c) => {
                let origin = match layout.orientation {
                    Orientation::Horizontal => geom.data_x,
                    Orientation::Vertical => geom.data_y,
                };
                let now = layout.margin + origin + nt;
                (c.from, format!(r#" data-now="{now}""#))
            }
            None => (nt, String::new()),
        };
        line("current-time-line", &extra, across(at));
        if let Some(c) = chunk.filter(|c| c.future) {
            line("current-time-line-end", "", across(c.to));
        }

        // The white axis baseline stops at the now-line, so the strip
        // beyond it gets the now marker instead — the original datum's
        // horizontal `current-time-line` (da-nk84). Only the day the
        // axis strip sits against carries it: the last one horizontally,
        // where the strip is below, the first vertically, where it is
        // to the left (da-78evn).
        let is_axis_day = match layout.orientation {
            Orientation::Horizontal => {
                day.day_offset + layout.day_height >= geom.cross_total - 1e-9
            }
            Orientation::Vertical => day.day_offset <= 1e-9,
        };
        if let Some(c) = chunk.filter(|_| is_axis_day && layout.time_axis_height > 0.0) {
            line(
                "current-time-line-far",
                "",
                match layout.orientation {
                    Orientation::Horizontal => {
                        let y = geom.data_y + geom.cross_total;
                        (geom.data_x + c.from, y, geom.data_x + c.to, y)
                    }
                    Orientation::Vertical => {
                        let x = geom.data_x;
                        (x, geom.data_y + c.from, x, geom.data_y + c.to)
                    }
                },
            );
        }
    }
    out.insert_str(under_marks, &under);
    out.push_str("</g>");

    if !defs.is_empty() {
        out.insert_str(after_first_tag(&out), &format!(r#"<defs>{defs}</defs>"#));
    }

    out.push_str("</svg>");
    out
}

/// A dot of `field` at `(cx, cy)`, `outer_r` its radius: the disc, which is
/// the mark, and over it its icon, its glyph or its circle.
fn push_dot<'a>(
    sink: &mut String,
    defs: &mut String,
    icons: &mut HashSet<&'a str>,
    field: &'a RenderedField,
    p: &RenderedPoint,
    (cx, cy): (f64, f64),
    outer_r: f64,
) {
    let icon = (field.icon.as_deref()).filter(|svg| p.icon && svg.starts_with("<svg"));
    // The disc is the mark — the pointer target, the title, the
    // data attributes — but it is never painted: a dot is its
    // symbol alone, in its own colour (da-qietq). The symbol
    // lets the pointer through to it.
    // da-c05v1: a mark wider or narrower than it is tall is
    // stretched along x about its own centre; the disc under it,
    // the pointer target, is not.
    let a = field.glyph_aspect;
    let stretch = if a == 1.0 {
        String::new()
    } else {
        format!(
            r#" transform="matrix({a} 0 0 1 {dx} 0)""#,
            dx = cx * (1.0 - a)
        )
    };
    let _ = write!(
        sink,
        r#"<circle class="point-bg" cx="{cx}" cy="{cy}" r="{r}" fill="{c}" fill-opacity="0"{close}"#,
        cx = cx,
        cy = cy,
        r = outer_r,
        c = p.fg_color,
        close = mark_close(
            "circle",
            &field.field,
            p.state_label.as_deref(),
            p.id.as_deref(),
            &[("at", Some(p.time_ms)), ("created", p.created_ms)],
            p.title.as_deref(),
        ),
    );
    // da-45wgz: an icon is written ONCE, in `<defs>`, under an
    // id named for its field — the same in every band the page
    // stacks, so a reference can never find another field's —
    // and each dot `<use>`s it, sized to the disc and handed the
    // dot's colour as `currentColor`.
    if let Some(svg) = icon {
        let id = icon_id(&field.field);
        if icons.insert(&field.field) {
            let rest = &scope_ids(svg, &id)["<svg".len()..];
            let _ = write!(defs, r#"<svg id="{id}"{rest}"#);
        }
        let _ = write!(
            sink,
            r##"<use class="point-fg" href="#{id}" x="{x}" y="{y}" width="{d}" height="{d}" color="{c}" pointer-events="none"{stretch}/>"##,
            x = cx - outer_r,
            y = cy - outer_r,
            d = outer_r * 2.0,
            c = p.fg_color,
        );
        return;
    }
    // da-gzowt: a glyph stands where the circle would, centred
    // on the same point, in the same colour. Sized to the disc
    // so it reads as the mark rather than as a label on it.
    let _ = match p.glyph.as_deref() {
        None => write!(
            sink,
            r#"<circle class="point-fg" cx="{cx}" cy="{cy}" r="{r}" fill="{c}" pointer-events="none"{stretch}/>"#,
            cx = cx,
            cy = cy,
            r = outer_r,
            c = p.fg_color,
        ),
        Some(g) => write!(
            sink,
            r#"<text class="point-fg" x="{cx}" y="{cy}" dy="0.35em" text-anchor="middle" font-size="{fs}" fill="{c}" pointer-events="none"{stretch}>{g}</text>"#,
            cx = cx,
            cy = cy,
            fs = outer_r * 1.6,
            c = p.fg_color,
            g = escape_xml(g),
        ),
    };
}

/// A dot's labels (da-cepjy): each on its side of the mark, at twice its
/// radius, in its colour. Placed from the dot's centre by an offset in ems,
/// so a picture laid out again at another scale along time than across (a
/// data layer at the page's size) keeps each beside its mark. They let the
/// pointer through to the dot.
fn push_labels(
    sink: &mut String,
    p: &RenderedPoint,
    (cx, cy): (f64, f64),
    r: f64,
    aspect: f64,
    orientation: Orientation,
) {
    use LabelAt::*;
    let side = 0.5 * aspect + 0.15;
    for l in &p.labels {
        let at = l.at.on_dot();
        let (anchor, dx, dy) = match (orientation, at) {
            (Orientation::Horizontal, Over) | (Orientation::Vertical, Before) => {
                ("middle", 0.0, -0.65)
            }
            (Orientation::Horizontal, Under) | (Orientation::Vertical, After) => {
                ("middle", 0.0, 1.45)
            }
            (Orientation::Horizontal, Before) | (Orientation::Vertical, Over) => {
                ("end", -side, 0.35)
            }
            _ => ("start", side, 0.35),
        };
        push_label(
            sink,
            l,
            at,
            (cx, cy),
            (anchor, dx, dy),
            r * 2.0,
            &p.fg_color,
            "",
        );
    }
}

/// A bar's labels (da-cepjy): each at its edge or its middle, over it,
/// under it, or at an end inside or outside it, at the standard dot's
/// size, in the bar's colour, haloed in the ground's. One inside the bar is
/// cut to the room it has there; along a horizontal time axis it carries
/// that room in the axis's own units and its whole text, for a page that
/// lays the picture out at another scale along time to cut it again.
fn push_bar_labels(
    sink: &mut String,
    layout: &DayviewLayout,
    geom: &PlotGeom,
    day: &RenderedDay,
    field: &RenderedField,
    span: &RenderedSpan,
    b: &RenderedBlock,
) {
    use LabelAt::*;
    let color = match &b.fill {
        BlockFill::Single(c) => c.as_str(),
        BlockFill::MultiState(cs) => cs.iter().find(|c| *c != "none").map_or(TEXT_COLOR, |c| c),
    };
    let horizontal = layout.orientation == Orientation::Horizontal;
    for l in &b.labels {
        let at = l.at.on_bar();
        // Along time: the start (0), the middle (1) or the end (2); across:
        // the lane's near edge (0), its middle (1) or its far edge (2).
        let along = match at.edge() {
            Some(crate::dayview::Edge::Start) => 0,
            None => 1,
            Some(crate::dayview::Edge::End) => 2,
        };
        let across = match at {
            OverStart | OverMiddle | OverEnd => 0,
            UnderStart | UnderMiddle | UnderEnd => 2,
            _ => 1,
        };
        let t = b.time_offset + f64::from(along) / 2.0 * b.time_extent;
        let (near, far) = span.lane_at(t);
        let lane = far - near;
        let cross = near * layout.day_height
            + lane * (field.cross_offset + f64::from(across) / 2.0 * field.cross_extent);
        let xy = to_xy(layout, geom, t, day.day_offset + cross);
        let fs = STANDARD_DOT * layout.day_height * lane;
        // A text at an end of the bar runs from it into the bar, `pad` ems in.
        let into = |pad: f64| [("start", pad), ("middle", 0.0), ("end", -pad)][along as usize];
        let inset = LABEL_INSET_EM;
        let place = match (horizontal, at) {
            (true, OverStart | OverMiddle | OverEnd) => (into(0.0).0, 0.0, -0.25),
            (true, UnderStart | UnderMiddle | UnderEnd) => (into(0.0).0, 0.0, 0.95),
            (true, OutsideStart) => ("end", -0.3, 0.35),
            (true, OutsideEnd) => ("start", 0.3, 0.35),
            (true, _) => {
                let (anchor, dx) = into(inset);
                (anchor, dx, 0.35)
            }
            (false, OverStart | OverMiddle | OverEnd | UnderStart | UnderMiddle | UnderEnd) => {
                let dy = [0.8, 0.35, -0.1][along as usize];
                match across {
                    0 => ("end", -0.3, dy),
                    _ => ("start", 0.3, dy),
                }
            }
            (false, OutsideStart) => ("middle", 0.0, -0.3),
            (false, InsideStart) => ("middle", 0.0, 1.0),
            (false, InsideEnd) => ("middle", 0.0, -0.3),
            (false, _) => ("middle", 0.0, 1.05),
        };
        let inside = matches!(at, InsideStart | InsideEnd);
        let room = match horizontal {
            true => b.time_extent,
            false => lane * field.cross_extent,
        };
        let (text, data) = match inside {
            false => (l.text.clone(), String::new()),
            true => {
                // Clear of both ends: in from the one it stands at, and short
                // of the other by as much.
                let fits = ((room - 2.0 * inset * fs) / (fs * CHAR_ADVANCE_RATIO))
                    .floor()
                    .max(0.0);
                let data = match horizontal {
                    true => format!(r#" data-room="{room}" data-text="{}""#, escape_xml(&l.text)),
                    false => String::new(),
                };
                (cut_to(&l.text, fits as usize), data)
            }
        };
        if text.is_empty() && data.is_empty() {
            continue;
        }
        let shown = MarkLabel { text, at };
        let fill = if inside { TEXT_COLOR } else { color };
        let halo = format!(r#" stroke="{BG_COLOR}" stroke-width="2" paint-order="stroke"{data}"#);
        push_label(sink, &shown, at, xy, place, fs, fill, &halo);
    }
}

/// How far, in ems, a label inside a bar stands in from the end it is at,
/// and the room it leaves before the other (`cutToRoom` in datum.day's
/// `dayLayers.ts` cuts by the same).
const LABEL_INSET_EM: f64 = 0.3;

/// `text` cut with `…` to `max` characters, nothing where not even the `…`
/// fits.
fn cut_to(text: &str, max: usize) -> String {
    match (max, text.chars().count() > max) {
        (0, _) => String::new(),
        (_, false) => text.to_string(),
        (_, true) => text.chars().take(max - 1).chain(['…']).collect(),
    }
}

/// One mark label at `(x, y)`, offset by `(dx, dy)` ems and anchored there.
#[allow(clippy::too_many_arguments)]
fn push_label(
    sink: &mut String,
    l: &MarkLabel,
    at: LabelAt,
    (x, y): (f64, f64),
    (anchor, dx, dy): (&str, f64, f64),
    fs: f64,
    fill: &str,
    extra: &str,
) {
    let _ = write!(
        sink,
        r#"<text class="point-label {at}" x="{x}" y="{y}" dx="{dx}em" dy="{dy}em" text-anchor="{anchor}" font-size="{fs}" fill="{fill}" pointer-events="none"{extra}>{t}</text>"#,
        at = at.name(),
        t = escape_xml(&l.text),
    );
}

/// The `<defs>` id of `field`'s icon: the name with anything an id or a
/// `#` reference would trip on spelled as its code point.
pub(crate) fn icon_id(field: &str) -> String {
    field.chars().fold(String::from("icon-"), |mut id, c| {
        if c.is_ascii_alphanumeric() || c == '-' {
            id.push(c);
        } else {
            let _ = write!(id, "_{:x}_", c as u32);
        }
        id
    })
}

/// `svg` with each id inside it prefixed by `prefix` and a `.`, and each
/// `href="#…"` and `url(#…)` to one of them rewritten to match (da-ui2st):
/// inlined, an icon's ids are page-global, so two fields' `id="g"` would
/// paint each other's gradient. An [`icon_id`] never holds a `.`, so no
/// scoped id can meet another icon's, or an icon's own.
fn scope_ids(svg: &str, prefix: &str) -> String {
    let Ok(doc) = roxmltree::Document::parse(svg) else {
        return svg.to_string();
    };
    let attrs: Vec<_> = doc.descendants().flat_map(|n| n.attributes()).collect();
    let ids: HashSet<&str> = attrs
        .iter()
        .filter(|a| a.name() == "id")
        .map(|a| a.value())
        .collect();
    let mut at = Vec::new();
    for a in &attrs {
        let range = a.range_value();
        if a.name() == "id" {
            at.push(range.start);
            continue;
        }
        let raw = &svg[range.clone()];
        for (i, _) in raw.match_indices('#') {
            let head =
                raw[..i].trim_end_matches(|c: char| c.is_whitespace() || c == '\'' || c == '"');
            let refers =
                (i == 0 && a.name() == "href") || head.to_ascii_lowercase().ends_with("url(");
            let name = raw[i + 1..]
                .split(|c: char| c.is_whitespace() || "'\")".contains(c))
                .next();
            if refers && name.is_some_and(|n| ids.contains(n)) {
                at.push(range.start + i + 1);
            }
        }
    }
    at.sort_unstable();
    let mut out = String::with_capacity(svg.len() + at.len() * (prefix.len() + 1));
    let mut last = 0;
    for i in at {
        let _ = write!(out, "{}{prefix}.", &svg[last..i]);
        last = i;
    }
    out.push_str(&svg[last..]);
    out
}

/// Index of the byte just past the first `>` in `s` — the insertion point
/// for `<defs>`, immediately after the opening `<svg …>` tag.
fn after_first_tag(s: &str) -> usize {
    s.find('>').map(|i| i + 1).unwrap_or(0)
}

/// Emit one filled shape for a [`BlockFill`], solid or 45°-striped: a
/// `tag` element with the geometry attributes `shape`. `class` names the
/// element (`block` for a lane's own blocks, `now-chunk` for the strip
/// past the now-line); a striped fill appends its `<pattern>` to `defs` on
/// first use, keyed so identical fills share one def. `close` ends the tag
/// — `/>`, or a mark's [`mark_close`].
#[allow(clippy::too_many_arguments)]
fn push_fill(
    out: &mut String,
    defs: &mut String,
    patterns: &mut HashMap<String, String>,
    class: &str,
    fill: &BlockFill,
    tag: &str,
    shape: &str,
    cross_extent: f64,
    close: &str,
) {
    match fill {
        BlockFill::Single(color) => {
            let _ = write!(
                out,
                r#"<{tag} class="{cl}" {shape} fill="{c}"{close}"#,
                cl = class,
                c = color,
            );
        }
        BlockFill::MultiState(colors) => {
            if colors.is_empty() {
                return;
            }
            let pattern_id = stripe_pattern_id(defs, patterns, colors, cross_extent);
            let _ = write!(
                out,
                r#"<{tag} class="{cl} multi-state" {shape} fill="url(#{pid})"{close}"#,
                cl = class,
                pid = pattern_id,
            );
        }
    }
}

/// The rest of a mark's tag after its geometry (da-s5da): what it is as
/// data — its field, its state as the CLI prints it (`∅` for none), the
/// whole hid of the entry that generated it (da-6hg6v) and its instants,
/// `data-created` among them where the entry's log time is known
/// (da-k16pi) — and a `<title>` child, which any SVG viewer shows on hover with no
/// script. Closes the `tag` element.
///
/// `data-id` is omitted rather than emitted empty when a mark has no
/// single entry behind it, so a reader tests for the attribute and never
/// for a sentinel. It is the WHOLE hid, not the short prefix the CLI
/// prints: `web/src/lib/selection.ts`'s `same()` matches either against
/// the other by prefix, and on a long record only the whole one cannot
/// be matched by a different entry.
fn mark_close(
    tag: &str,
    field: &str,
    state: Option<&str>,
    id: Option<&str>,
    times: &[(&str, Option<i64>)],
    title: Option<&str>,
) -> String {
    let mut out = format!(
        r#" data-field="{}" data-state="{}""#,
        escape_xml(field),
        escape_xml(state.unwrap_or("∅")),
    );
    if let Some(id) = id {
        let _ = write!(out, r#" data-id="{}""#, escape_xml(id));
    }
    for (name, ms) in times.iter().filter_map(|(n, ms)| Some((n, (*ms)?))) {
        let _ = write!(out, r#" data-{name}="{}""#, iso(ms));
    }
    match title {
        Some(t) => {
            let _ = write!(out, "><title>{}</title></{tag}>", escape_xml(t));
        }
        None => out.push_str("/>"),
    }
    out
}

/// How the now-chunk's rect closes (da-6hg6v). It is the OPEN BLOCK of
/// the state the field is in, so it names the entry that opened that
/// state — vividn: «if you double tap a color, that color is an open
/// block, so it should select the datum entry that generated that open
/// block». It carries no `data-field` / `data-state` / times of its own:
/// it never has, `lanes.ts` reads it as the `.now-chunk` inside its
/// field's group, and this bead adds identity, not description.
fn now_chunk_close(id: Option<&str>) -> String {
    match id {
        Some(id) => format!(r#" data-id="{}"/>"#, escape_xml(id)),
        None => "/>".to_string(),
    }
}

/// An instant as a mark's data carries it: ISO, UTC, to the millisecond —
/// the way a slug writes it.
fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

/// A `<rect>`'s geometry attributes for a block given its cross-axis
/// position+extent (in plot-coord cross axis) and time-axis position+extent.
fn block_rect(
    layout: &DayviewLayout,
    geom: &PlotGeom,
    cross_off: f64,
    cross_ext: f64,
    time_off: f64,
    time_ext: f64,
) -> String {
    let (x, y, w, h) = match layout.orientation {
        Orientation::Horizontal => (
            geom.data_x + time_off,
            geom.data_y + cross_off,
            time_ext,
            cross_ext,
        ),
        Orientation::Vertical => (
            geom.data_x + cross_off,
            geom.data_y + time_off,
            cross_ext,
            time_ext,
        ),
    };
    format!(r#"x="{x}" y="{y}" width="{w}" height="{h}""#)
}

/// The `<pattern>` a dead zone is hatched with: one id, so the bands a
/// page stacks share it.
const DEAD_ZONE_ID: &str = "dead-zone";

/// How bright a lane's inner edge is at its fullest: a major hour line.
const LANE_EDGE_OPACITY: f64 = 0.4;

/// How far the band has narrowed, a share of the lane's inset, where a
/// lane's inner edge reaches its full brightness: the S's final rounding
/// (vividn, 2026-10-31: «fade out a bit faster and closer to the final
/// rounding at full height»).
const LANE_EDGE_FADE: f64 = 0.25;

/// `from`, the lane's knots strictly between, `to`: where an edge drawn
/// across that stretch of a forked band bends.
fn bends(span: &RenderedSpan, from: f64, to: f64) -> Vec<f64> {
    let inner = span.lane.iter().map(|k| k[0]);
    let mut xs = vec![from];
    xs.extend(inner.filter(|x| from < *x && *x < to));
    xs.push(to);
    xs
}

/// A path through `(time, cross-fraction of the day's band)` points.
fn path_d(
    layout: &DayviewLayout,
    geom: &PlotGeom,
    day: &RenderedDay,
    points: impl Iterator<Item = (f64, f64)>,
) -> String {
    let mut d = String::new();
    for (time, frac) in points {
        let cross = day.day_offset + frac * layout.day_height;
        let (x, y) = to_xy(layout, geom, time, cross);
        let _ = write!(d, "{}{x},{y}", if d.is_empty() { "M" } else { "L" });
    }
    d
}

/// A block's element and geometry attributes: the `<rect>` it has always
/// been, or in a forked band (da-1v9gp) a `<path>` that narrows and widens
/// with its lane.
fn block_shape(
    layout: &DayviewLayout,
    geom: &PlotGeom,
    day: &RenderedDay,
    field: &RenderedField,
    span: &RenderedSpan,
    b: &RenderedBlock,
) -> (&'static str, String) {
    if span.lane.is_empty() {
        let cross = day.day_offset + field.cross_offset;
        let rect = block_rect(
            layout,
            geom,
            cross,
            field.cross_extent,
            b.time_offset,
            b.time_extent,
        );
        return ("rect", rect);
    }
    // The field's own edges, as fractions of the lane's.
    let edge = |x: f64, within: f64| {
        let (near, far) = span.lane_at(x);
        (x, near + (far - near) * within / layout.day_height)
    };
    let xs = bends(span, b.time_offset, b.time_offset + b.time_extent);
    let near = xs.iter().map(|x| edge(*x, field.cross_offset));
    let far = (xs.iter().rev()).map(|x| edge(*x, field.cross_offset + field.cross_extent));
    let d = path_d(layout, geom, day, near.chain(far));
    ("path", format!(r#"d="{d}Z""#))
}

/// Along the axis, from where a stretch's lane leaves the whole band, or
/// the stretch's start if it is a lane there, to where it rejoins it, or
/// the stretch's end.
fn lane_reach(span: &RenderedSpan) -> (f64, f64) {
    let (first, last) = (span.lane[0], span.lane[span.lane.len() - 1]);
    let whole = |k: [f64; 3]| k[1..] == [0.0, 1.0];
    (
        if whole(first) {
            first[0]
        } else {
            span.time_offset
        },
        if whole(last) {
            last[0]
        } else {
            span.time_offset + span.time_extent
        },
    )
}

/// The edges of a stretch's lane that face another lane (da-zh83r), so the
/// S and the margin between lanes show. An edge is a piece per bend, at full
/// brightness until the S's final rounding, fading there to none where it
/// leaves the day's own edge, which draws nothing, so past the S nothing
/// shows. The side that stays on the day's edge is not drawn. A line at the
/// same brightness crosses the lane at each end the stretch has inside the
/// day, under that end's label, so the lane visibly ends (da-cyxem).
fn lane_edges(
    layout: &DayviewLayout,
    geom: &PlotGeom,
    day: &RenderedDay,
    span: &RenderedSpan,
) -> String {
    let (from, to) = lane_reach(span);
    let xs = bends(span, from, to);
    let mut out =
        String::from(r#"<g class="lane-edge" fill="none" stroke="white" pointer-events="none">"#);
    for whole in [0.0, 1.0] {
        let at = |x: f64| {
            let (near, far) = span.lane_at(x);
            if whole == 0.0 {
                near
            } else {
                far
            }
        };
        let inset = |x: f64| (at(x) - whole).abs();
        let inner = xs.iter().map(|x| inset(*x)).fold(0.0, f64::max);
        if inner == 0.0 {
            continue;
        }
        for piece in xs.windows(2) {
            let narrowed = inset(piece[0]).min(inset(piece[1])) / inner;
            let _ = write!(
                out,
                r#"<path d="{d}" stroke-opacity="{o}" vector-effect="non-scaling-stroke"/>"#,
                d = path_d(layout, geom, day, piece.iter().map(|x| (*x, at(*x)))),
                o = LANE_EDGE_OPACITY * (narrowed / LANE_EDGE_FADE).min(1.0),
            );
        }
    }
    const EPS: f64 = 1e-6;
    let end = span.time_offset + span.time_extent;
    let caps = [
        (span.lane[0][1..] != [0.0, 1.0] && span.time_offset > EPS).then_some(span.time_offset),
        (span.lane[span.lane.len() - 1][1..] != [0.0, 1.0] && end < layout.time_axis_extent - EPS)
            .then_some(end),
    ];
    for x in caps.into_iter().flatten() {
        let (near, far) = span.lane_at(x);
        let _ = write!(
            out,
            r#"<path d="{d}" stroke-opacity="{LANE_EDGE_OPACITY}" vector-effect="non-scaling-stroke"/>"#,
            d = path_d(layout, geom, day, [(x, near), (x, far)].into_iter()),
        );
    }
    out + "</g>"
}

/// The bounds of a stretch's lane where the band is forked (da-1v9gp):
/// its two edges from where the band narrows to where it widens again, and
/// a cap across each end the stretch has there. Drawn with no stroke
/// (da-bqcln): it is only the area hover.ts's `stretchAt` reads a point in.
fn lane_path(
    layout: &DayviewLayout,
    geom: &PlotGeom,
    day: &RenderedDay,
    span: &RenderedSpan,
) -> String {
    let (first, last) = (span.lane[0], span.lane[span.lane.len() - 1]);
    let (cap_lo, cap_hi) = (first[1..] != [0.0, 1.0], last[1..] != [0.0, 1.0]);
    let (from, to) = lane_reach(span);
    let mut xs = bends(span, from, to);
    // One path: out along an edge, across the cap, back along the other.
    if cap_lo && !cap_hi {
        xs.reverse();
    }
    let near = xs.iter().map(|x| (*x, span.lane_at(*x).0));
    let far = xs.iter().rev().map(|x| (*x, span.lane_at(*x).1));
    let d = path_d(layout, geom, day, near.chain(far));
    if cap_lo && cap_hi {
        d + "Z"
    } else {
        d
    }
}

/// A label candidate along the axis: where its tick sits, how much room
/// the text needs, and whether the tick is a major one.
struct LabelSlot {
    center: f64,
    extent: f64,
    is_major: bool,
}

/// Decide which ticks get a label and where the text sits, given the
/// `[lo, hi]` range labels may occupy along the label axis.
///
/// The tick count is fixed while the render size is not, so a narrow render
/// packs labels until they collide (da-sv8c). Labels that would cross an
/// end of the range are inset to sit flush against it. The last label,
/// squeezed by that inset (the closing `00`, da-i37p2), gives way alone
/// rather than thin the rest; if more still doesn't fit, the series is
/// thinned to its major ticks and then greedily to whatever survives. No
/// label enters `keep_out`.
fn fit_axis_labels(
    slots: &[LabelSlot],
    lo: f64,
    hi: f64,
    keep_out: Option<(f64, f64)>,
) -> Vec<(usize, f64)> {
    let all: Vec<usize> = (0..slots.len()).collect();
    let placed = greedy_place(&all, slots, lo, hi, keep_out);
    if placed.len() + 1 >= all.len() && placed.iter().zip(&all).all(|(p, i)| p.0 == *i) {
        return placed;
    }
    let majors: Vec<usize> = all.iter().copied().filter(|&i| slots[i].is_major).collect();
    if majors.is_empty() {
        return placed;
    }
    greedy_place(&majors, slots, lo, hi, keep_out)
}

/// Place `candidates` (ascending) in order, insetting each into `[lo, hi]`
/// and moving each off `keep_out`, dropping any that then leaves the range
/// or still overlaps the one before it.
fn greedy_place(
    candidates: &[usize],
    slots: &[LabelSlot],
    lo: f64,
    hi: f64,
    keep_out: Option<(f64, f64)>,
) -> Vec<(usize, f64)> {
    let mut out = Vec::with_capacity(candidates.len());
    let mut prev_end = f64::NEG_INFINITY;
    for &i in candidates {
        let half = slots[i].extent / 2.0;
        if slots[i].extent <= 0.0 || hi - lo < slots[i].extent {
            continue;
        }
        let mut center = slots[i].center.clamp(lo + half, hi - half);
        if let Some((a, b)) = keep_out {
            if center + half + AXIS_LABEL_GAP > a && center - half - AXIS_LABEL_GAP < b {
                center = if slots[i].center < (a + b) / 2.0 {
                    a - AXIS_LABEL_GAP - half
                } else {
                    b + AXIS_LABEL_GAP + half
                };
                if center - half < lo || center + half > hi {
                    continue;
                }
            }
        }
        if center - half < prev_end + AXIS_LABEL_GAP {
            continue;
        }
        prev_end = center + half;
        out.push((i, center));
    }
    out
}

/// The clock strip (da-b9glf): its baseline, and at each of `opts.clock_marks`
/// a solid line across the bands and through the strip, and its time written
/// in the strip. The marks are in a `.flow` group under the clip on a picture
/// that flows (da-hklaz), so they move with the data and wait behind the
/// now-line; in a `.clock-marks` group otherwise.
fn emit_clock_axis(
    out: &mut String,
    layout: &DayviewLayout,
    geom: &PlotGeom,
    opts: DayviewSvgOpts<'_>,
    flow_open: &str,
) {
    let c = layout.clock_axis_height;
    let horizontal = matches!(layout.orientation, Orientation::Horizontal);
    // Past the bands: above them, or right of them when time runs down.
    let edge = if horizontal {
        0.0
    } else {
        geom.data_x + geom.cross_total
    };
    let _ = if horizontal {
        write!(
            out,
            r#"<path class="clock-axis" transform="translate({x},0)" d="M0.5,-{t}V-0.5H{end}V-{t}" fill="none" stroke="{a}"/>"#,
            x = geom.data_x,
            t = TICK_LENGTH,
            end = axis_end(layout, opts) + 0.5,
            a = AXIS_COLOR,
        )
    } else {
        write!(
            out,
            r#"<path class="clock-axis" transform="translate({edge},{y})" d="M{t},0.5H-0.5V{end}H{t}" fill="none" stroke="{a}"/>"#,
            y = geom.data_y,
            t = TICK_LENGTH,
            end = axis_end(layout, opts) + 0.5,
            a = AXIS_COLOR,
        )
    };
    let Some(day) = layout.days.first().filter(|_| !opts.clock_marks.is_empty()) else {
        return;
    };
    let pos = |ms: i64| {
        let s = day
            .spans
            .iter()
            .find(|s| s.start_ms <= ms && ms <= s.end_ms)?;
        let f = (ms - s.start_ms) as f64 / (s.end_ms - s.start_ms).max(1) as f64;
        Some(s.time_offset + f * s.time_extent)
    };
    let size = if horizontal {
        axis_label_size(layout.orientation, c)
    } else {
        AXIS_LABEL_MAX.min(c - VERTICAL_AXIS_LABEL_INSET)
    };
    if flow_open.is_empty() {
        out.push_str(r#"<g class="clock-marks">"#);
    } else {
        out.push_str(&flow_open.replace(r#"class="flow""#, r#"class="flow clock-marks""#));
    }
    for (mark, t) in opts
        .clock_marks
        .iter()
        .filter_map(|m| Some((m, pos(m.ms)?)))
    {
        let (x1, y1, x2, y2, lx, ly, anchor) = if horizontal {
            let x = geom.data_x + t;
            let y = geom.data_y + geom.cross_total;
            (
                x,
                -TICK_LENGTH,
                x,
                y,
                x,
                -TICK_LENGTH - 1.0,
                r#"text-anchor="middle""#,
            )
        } else {
            let y = geom.data_y + t;
            (
                geom.data_x,
                y,
                edge + TICK_LENGTH,
                y,
                edge + VERTICAL_AXIS_LABEL_INSET,
                y,
                r#"text-anchor="start" dy="0.35em""#,
            )
        };
        let _ = write!(
            out,
            r#"<line class="clock-mark" x1="{x1}" x2="{x2}" y1="{y1}" y2="{y2}" stroke="white" stroke-opacity="0.35" data-at="{at}"/>"#,
            at = iso(mark.ms),
        );
        let half = if horizontal {
            text_width(&mark.label, size)
        } else {
            size
        } / 2.0;
        let clear = (opts.clock_keep_out).is_none_or(|(a, b)| t + half < a || t - half > b);
        if size >= 6.0 && clear {
            let _ = write!(
                out,
                r#"<text class="clock-label" x="{lx}" y="{ly}" {anchor} fill="{c}" stroke="{c}" font-size="{size}" font-family="{AXIS_LABEL_FONT}">{label}</text>"#,
                c = TEXT_COLOR,
                label = escape_xml(&mark.label),
            );
        }
    }
    out.push_str(if flow_open.is_empty() {
        "</g>"
    } else {
        "</g></g>"
    });
}

fn emit_time_axis(
    out: &mut String,
    layout: &DayviewLayout,
    geom: &PlotGeom,
    opts: DayviewSvgOpts<'_>,
) {
    let label_size = axis_label_size(layout.orientation, layout.time_axis_height);
    // Every labelled tick is drawn, the closing midnight's `00` too: a full
    // day's axis ends on an hour it reaches (da-i37p2). A tick with no label
    // is an instant an overlay owns — nowview's now-line, under its clock —
    // and gets no mark. A strip too thin for text carries no ticks at all.
    let labelled: Vec<&DayviewAxisTick> = if label_size > 0.0 {
        layout
            .axis_ticks
            .iter()
            .filter(|t| !t.label.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    let horizontal = matches!(layout.orientation, Orientation::Horizontal);
    let axis_origin = if horizontal { geom.data_x } else { geom.data_y };
    // Along the label axis a horizontal axis is limited by the text's own
    // width; a vertical one stacks baselines, so a line's height is the
    // extent that matters.
    let slots: Vec<LabelSlot> = labelled
        .iter()
        .map(|t| LabelSlot {
            center: axis_origin + t.time_pos,
            // A selection's `t` (da-tglm6) is a sliver of a digit's width: at a
            // digit's, a phone's 30m window lost every label but its ends.
            extent: if horizontal {
                text_width(t.label.trim_start_matches('t'), label_size)
            } else {
                label_size
            },
            is_major: t.is_major,
        })
        .collect();
    // Labels stay inside the plot group and clear of any end overlay, so
    // the closing `00` is inset flush to the axis end, as the leading one
    // is to the plot's edge when no date column holds its overhang.
    let placed = fit_axis_labels(
        &slots,
        0.0,
        axis_origin + axis_end(layout, opts),
        opts.axis_keep_out
            .map(|(a, b)| (axis_origin + a, axis_origin + b)),
    );

    match layout.orientation {
        Orientation::Horizontal => {
            // Baseline beneath the day-stack data area.
            let axis_y = geom.data_y + geom.cross_total;
            let _ = write!(
                out,
                r#"<path class="axis" transform="translate({x},{y})" d="M0.5,{t}V0.5H{end}V{t}" fill="none" stroke="{c}"/>"#,
                x = geom.data_x,
                y = axis_y,
                t = TICK_LENGTH,
                end = axis_end(layout, opts) + 0.5,
                c = AXIS_COLOR,
            );
            let mut placed = placed.iter().peekable();
            for (i, tick) in labelled.iter().enumerate() {
                let x = geom.data_x + tick.time_pos;
                let _ = write!(
                    out,
                    r#"<line class="tick" x1="{x}" x2="{x}" y1="{y0}" y2="{y1}" stroke="{c}"/>"#,
                    x = x,
                    y0 = axis_y,
                    y1 = axis_y + TICK_LENGTH,
                    c = AXIS_COLOR,
                );
                let Some((_, label_x)) = placed.next_if(|(j, _)| *j == i) else {
                    continue;
                };
                let _ = write!(
                    out,
                    r#"<text class="tick-label" x="{x}" y="{y}" text-anchor="middle" fill="{c}" stroke="{c}" font-size="{fs}" font-family="{AXIS_LABEL_FONT}">{label}</text>"#,
                    x = label_x,
                    y = axis_y + layout.time_axis_height,
                    c = TEXT_COLOR,
                    fs = label_size,
                    label = tick.label,
                );
            }
        }
        Orientation::Vertical => {
            // Baseline at the right edge of the time-axis strip.
            let axis_x = geom.data_x;
            let _ = write!(
                out,
                r#"<path class="axis" transform="translate({x},{y})" d="M-{t},0.5H0.5V{end}H-{t}" fill="none" stroke="{c}"/>"#,
                x = axis_x,
                y = geom.data_y,
                t = TICK_LENGTH,
                end = axis_end(layout, opts) + 0.5,
                c = AXIS_COLOR,
            );
            let mut placed = placed.iter().peekable();
            for (i, tick) in labelled.iter().enumerate() {
                let y = geom.data_y + tick.time_pos;
                let _ = write!(
                    out,
                    r#"<line class="tick" x1="{x0}" x2="{x1}" y1="{y}" y2="{y}" stroke="{c}"/>"#,
                    x0 = axis_x - TICK_LENGTH,
                    x1 = axis_x,
                    y = y,
                    c = AXIS_COLOR,
                );
                let Some((_, label_y)) = placed.next_if(|(j, _)| *j == i) else {
                    continue;
                };
                let _ = write!(
                    out,
                    r#"<text class="tick-label" x="{x}" y="{y}" text-anchor="end" fill="{c}" stroke="{c}" font-size="{fs}" font-family="{AXIS_LABEL_FONT}" dy="0.35em">{label}</text>"#,
                    x = axis_x - VERTICAL_AXIS_LABEL_INSET,
                    y = label_y,
                    c = TEXT_COLOR,
                    fs = label_size,
                    label = tick.label,
                );
            }
        }
    }
}

/// Wrap an SVG string in a minimal HTML document — used for `--output-file
/// foo.html`.
pub fn wrap_dayview_svg_in_html(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len() + 256);
    out.push_str("<!DOCTYPE html><html><head><meta charset=\"UTF-8\"><title>datum dayview</title>");
    out.push_str("<style>body{margin:0;background:black;}</style>");
    out.push_str("</head><body>");
    out.push_str(svg);
    out.push_str("</body></html>");
    out
}

/// Where date-label line `j` of `n_lines` is anchored, in its day's label box.
fn date_line_at(layout: &DayviewLayout, j: usize, n_lines: usize) -> (f64, f64, &'static str) {
    let slot = |extent: f64| (j as f64 + 0.5) * extent / n_lines as f64;
    match layout.orientation {
        // Right-aligned within the label strip; lines stacked across the row.
        Orientation::Horizontal => (layout.label_width - 4.0, slot(layout.day_height), "end"),
        // Centered within the column; lines stacked within the top strip.
        Orientation::Vertical => (layout.day_height / 2.0, slot(layout.label_width), "middle"),
    }
}

/// Where a day's warning icon goes in its label box, and its size: `(x, y, size)`.
///
/// datum.day's stamp, whose mark is 1 em, 2px in from the top left, clear of
/// the right-aligned lines because the weekday on top is the shortest
/// (`IntegrityMark.svelte`). A column too narrow for that shrinks the icon,
/// or takes the gap between two lines. A box with no clear place for even
/// the smallest (`--label-width` under the label's own width, which cuts the
/// label anyway) still gets the mark, in its corner.
fn warning_icon_place(layout: &DayviewLayout, day: &RenderedDay) -> (f64, f64, f64) {
    const INSET: f64 = 2.0;
    const SMALLEST: f64 = 6.0;
    let (w, h) = match layout.orientation {
        Orientation::Horizontal => (layout.label_width, layout.day_height),
        Orientation::Vertical => (layout.day_height, layout.label_width),
    };
    let fs = layout.label_font_size;
    let n_lines = day.label_lines.len();
    // Each line's left edge and its top and bottom.
    let lines: Vec<(f64, f64, f64)> = (day.label_lines.iter().enumerate())
        .map(|(j, line)| {
            let (x, y, anchor) = date_line_at(layout, j, n_lines);
            let width = text_width(line, fs);
            let left = x - if anchor == "end" { width } else { width / 2.0 };
            (left, y - fs / 2.0, y + fs / 2.0)
        })
        .collect();
    let clear = |y: f64, size: f64| {
        INSET + size <= w
            && y >= 0.0
            && y + size <= h
            && (lines.iter()).all(|&(left, top, bottom)| {
                INSET + size + INSET <= left || y + size <= top || y >= bottom
            })
    };
    let mut size = fs;
    while size >= SMALLEST {
        let corner = INSET.min((h - size) / 2.0);
        let gaps = lines.windows(2).map(|l| (l[0].2 + l[1].1 - size) / 2.0);
        if let Some(y) = std::iter::once(corner)
            .chain(gaps)
            .find(|&y| clear(y, size))
        {
            return (INSET, y, size);
        }
        size -= 1.0;
    }
    (0.0, 0.0, SMALLEST.min(w).min(h))
}

/// Push the warning icon SVG into `out` at the current scale. Ports the
/// shape from `/tmp/datum-survey/src/dayview/symbols/warningIcon.ts` —
/// yellow triangle + red exclamation. Kept inline so the layout crate
/// stays leaf (no asset pipeline).
fn push_warning_icon(out: &mut String, size: f64) {
    let _ = write!(
        out,
        r##"<svg width="{s}" height="{s}" viewBox="0 0 24 24"><path d="M10.25,4.19,2.63,18a2,2,0,0,0,1.75,3H19.62a2,2,0,0,0,1.75-3L13.75,4.19A2,2,0,0,0,10.25,4.19Z" fill="#ffff00" stroke="#ff0000" stroke-width="1.5"/><line x1="12" y1="9" x2="12" y2="13" stroke="#ff0000" stroke-width="2" stroke-linecap="round"/><circle cx="12" cy="17" r="1" fill="#ff0000"/></svg>"##,
        s = size,
    );
}

/// Return the id of a `<pattern>` in `defs` drawing `colors` as 45°
/// diagonal stripes, appending the def on first use. Stripes are
/// `STRIPE_WIDTH_PX` wide, one per state; tile width = `n * stripe`, tile
/// height = the field's row height. Mirrors the original
/// `fieldSvgBlocks.ts` lines 105-177.
///
/// A parallel state set (`vertical,sit`) MUST NOT render as side-by-side
/// segments: a split along the time axis is dayview's visual language for a
/// real state transition, so segments assert the state changed partway
/// through the block. Stripes interleave the members, which is what
/// concurrency looks like (da-trrs).
fn stripe_pattern_id(
    defs: &mut String,
    patterns: &mut HashMap<String, String>,
    colors: &[String],
    row_height: f64,
) -> String {
    // Patterns are `userSpaceOnUse`, so identical (colors, row_height)
    // blocks can share one def and stay in phase with each other.
    let key = format!("{}@{row_height}", colors.join(","));
    if let Some(id) = patterns.get(&key) {
        return id.clone();
    }
    // The id is the key's FNV-1a hash (da-8kryw): inlined in one page, every
    // day's SVG resolves `url(#…)` to the page's first element of that id, so
    // a counter gave one day's stripes another day's colours. Hashed, an id
    // names one pattern wherever it is defined.
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let id = format!("ds-{hash:016x}");
    let tile_w = STRIPE_WIDTH_PX * colors.len() as f64;
    let _ = write!(
        defs,
        r#"<pattern id="{id}" patternUnits="userSpaceOnUse" width="{tw}" height="{th}" patternTransform="rotate(45)">"#,
        id = id,
        tw = tile_w,
        th = row_height,
    );
    for (i, color) in colors.iter().enumerate() {
        let _ = write!(
            defs,
            r#"<rect x="{x}" y="0" width="{w}" height="{h}" fill="{c}"/>"#,
            x = i as f64 * STRIPE_WIDTH_PX,
            w = STRIPE_WIDTH_PX,
            h = row_height,
            c = color,
        );
    }
    defs.push_str("</pattern>");
    patterns.insert(key, id.clone());
    id
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dayview::{
        compute_dayview, BlockFill, DayviewBlock, DayviewConfig, DayviewDayInput, DayviewError,
        DayviewFieldInput, DayviewPoint, DayviewSpan, Orientation,
    };

    const DAY_START: i64 = 1_745_712_000_000;
    const HOUR: i64 = 60 * 60 * 1000;

    fn one_day_with_block(error: bool, orientation: Orientation) -> DayviewConfig {
        DayviewConfig {
            days: vec![DayviewDayInput {
                date: None,
                label_lines: vec!["Mon".into(), "Apr 27".into(), "2026".into()],
                start_ms: DAY_START,
                end_ms: DAY_START + 24 * HOUR,
                // A double start on mood at 06:30, inside its block.
                errors: (error.then(|| DayviewError {
                    time_ms: DAY_START + 6 * HOUR + HOUR / 2,
                    field: "mood".into(),
                    what: "opened while already open".into(),
                }))
                .into_iter()
                .collect(),
                fields: vec![DayviewFieldInput {
                    field: "mood".into(),
                    y_frac: 0.1,
                    height_frac: 0.15,
                    z_index: 0.1,
                    blocks: vec![DayviewBlock {
                        start_ms: DAY_START + 6 * HOUR,
                        end_ms: DAY_START + 7 * HOUR,
                        fill: BlockFill::Single("#abcdef".into()),
                        state_label: Some("happy".into()),
                        id: None,
                        title: None,
                        created_ms: None,
                        labels: Vec::new(),
                    }],
                    points: vec![DayviewPoint {
                        time_ms: DAY_START + 8 * HOUR,
                        fg_color: "#ff0000".into(),
                        state_label: None,
                        id: None,
                        title: None,
                        created_ms: None,
                        glyph: None,
                        labels: Vec::new(),
                        icon: false,
                        moment: false,
                        allday: false,
                    }],
                    icon: None,
                    glyph_size: Default::default(),
                }],
                spans: Vec::new(),
            }],
            now_ms: DAY_START + 12 * HOUR,
            width: 800.0,
            day_height: 100.0,
            height: Some(800.0),
            orientation,
            ..Default::default()
        }
    }

    /// da-7257d: on a flowing picture a dot up to now stands past the clip at
    /// the now-line, drawn whole over the edge, and one still to come waits
    /// behind it.
    #[test]
    fn a_flowing_pictures_dots_up_to_now_stand_past_its_clip() {
        let mut config = one_day_with_block(false, Orientation::Horizontal);
        let mut late = config.days[0].fields[0].points[0].clone();
        late.time_ms = DAY_START + 14 * HOUR;
        late.fg_color = "#00ff00".into();
        config.days[0].fields[0].points.push(late);
        let layout = compute_dayview(&config);
        let svg = render_dayview_svg_with(
            &layout,
            DayviewSvgOpts {
                flow: true,
                ..Default::default()
            },
        );
        let clip_end = svg.find("</g></g>").expect("the clipped group closes");
        let dot = |c: &str| {
            svg.find(&format!(r#"fill="{c}" pointer-events="none""#))
                .unwrap()
        };
        assert!(
            dot("#ff0000") > clip_end,
            "a dot up to now is under the clip"
        );
        assert!(
            dot("#00ff00") < clip_end,
            "a dot still to come is out from under it"
        );
        let whole = svg.rfind(r#"<g class="flow">"#).unwrap();
        assert!(
            whole < dot("#ff0000"),
            "the dot does not slide with the picture"
        );
    }

    #[test]
    fn emits_valid_svg_envelope() {
        let layout = compute_dayview(&one_day_with_block(false, Orientation::Horizontal));
        let svg = render_dayview_svg(&layout);
        assert!(svg.starts_with("<svg "));
        assert!(svg.ends_with("</svg>"));
        assert!(svg.contains(r#"width="800""#));
        assert!(svg.contains(r#"fill="black""#));
        // A point's symbol is drawn, and nothing in the picture selects.
        assert!(svg.contains("point-fg"));
        assert!(svg[..svg.find('>').unwrap()].contains(&format!(r#"style="{NO_SELECT}""#)));
    }

    #[test]
    fn horizontal_renders_block_field_label_axis() {
        let layout = compute_dayview(&one_day_with_block(false, Orientation::Horizontal));
        let svg = render_dayview_svg(&layout);
        assert!(svg.contains(r#"data-field="mood""#));
        assert!(svg.contains(r#"class="block""#));
        assert!(svg.contains("#abcdef"));
        assert!(svg.contains("date-label"));
        assert!(svg.contains("Mon"));
        assert!(svg.contains("gridline"));
        assert!(svg.contains(r#"stroke-opacity="0.4""#));
        assert!(svg.contains(r#"stroke-opacity="0.1""#));
        assert!(svg.contains(r#"class="axis""#));
        assert!(svg.contains("tick-label"));
        assert!(svg.contains("current-time-line"));
        assert!(svg.contains("#ffcc00"));
        assert!(svg.contains("point-bg"));
        assert!(svg.contains("point-fg"));
    }

    #[test]
    fn vertical_renders_block_field_label_axis() {
        let layout = compute_dayview(&one_day_with_block(false, Orientation::Vertical));
        let svg = render_dayview_svg(&layout);
        // Same logical content present, just laid out for vertical mode.
        assert!(svg.contains(r#"data-field="mood""#));
        assert!(svg.contains(r#"class="block""#));
        assert!(svg.contains("#abcdef"));
        assert!(svg.contains("date-label"));
        assert!(svg.contains("Mon"));
        assert!(svg.contains("gridline"));
        assert!(svg.contains(r#"class="axis""#));
        assert!(svg.contains("tick-label"));
        assert!(svg.contains("current-time-line"));
        assert!(svg.contains("point-bg"));
        assert!(svg.contains("point-fg"));
    }

    #[test]
    fn warning_icon_on_error_day() {
        let layout = compute_dayview(&one_day_with_block(true, Orientation::Horizontal));
        let svg = render_dayview_svg(&layout);
        assert!(svg.contains("day-error"));
        assert!(svg.contains("#ffff00"));
    }

    #[test]
    fn no_warning_icon_when_no_error() {
        let layout = compute_dayview(&one_day_with_block(false, Orientation::Horizontal));
        let svg = render_dayview_svg(&layout);
        assert!(!svg.contains("day-error"));
        assert!(!svg.contains("integrity-error"));
    }

    /// da-0lful: in either orientation the line crosses the day's whole
    /// cross axis at the finding's instant, labelled with its field and
    /// titled with what is wrong; the warning icon is the day label's
    /// alone (da-0w8le).
    #[test]
    fn an_error_is_a_line_across_the_day_and_the_icon_is_the_days_alone() {
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let layout = compute_dayview(&one_day_with_block(true, orientation));
            let svg = render_dayview_svg(&layout);
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let class = |c: &str| {
                doc.descendants()
                    .find(|n| n.attribute("class") == Some(c))
                    .unwrap_or_else(|| panic!("{orientation:?}: no .{c} in {svg}"))
            };
            let num = |n: roxmltree::Node, a: &str| n.attribute(a).unwrap().parse::<f64>().unwrap();
            let group = class("integrity-error");
            assert_eq!(group.attribute("data-field"), Some("mood"));
            let title = group.children().find(|n| n.has_tag_name("title")).unwrap();
            assert_eq!(title.text(), Some("mood: opened while already open"));
            assert_eq!(class("error-label").text(), Some("mood"));

            let line = class("error-line");
            let geom = PlotGeom::new(&layout);
            let at = layout.time_axis_extent * 6.5 / 24.0;
            let (time, cross) = match orientation {
                Orientation::Horizontal => (("x1", "x2", geom.data_x), ("y1", "y2", geom.data_y)),
                Orientation::Vertical => (("y1", "y2", geom.data_y), ("x1", "x2", geom.data_x)),
            };
            for a in [time.0, time.1] {
                assert!((num(line, a) - time.2 - at).abs() < 1e-6, "{orientation:?}");
            }
            assert_eq!(
                (num(line, cross.0) - cross.2, num(line, cross.1) - cross.2),
                (0.0, layout.day_height),
                "{orientation:?}: the line spans the whole day"
            );

            // Its label stands before the line in time, on the row mood's
            // dots are drawn on (da-9sjt5): ending at it across a day, and
            // centered on the row down one.
            let label = class("error-label");
            let dot = class("point-fg");
            let (dx, dy) = (num(dot, "cx"), num(dot, "cy"));
            let x = num(label, "x");
            let y = num(label, "y");
            match orientation {
                Orientation::Horizontal => {
                    assert_eq!((x, y), (num(line, "x1") - 2.0, dy));
                    assert_eq!(label.attribute("text-anchor"), Some("end"));
                    assert_eq!(label.attribute("dy"), Some("0.35em"));
                }
                Orientation::Vertical => {
                    assert_eq!((x, y), (dx, num(line, "y1") - 2.0));
                    assert_eq!(label.attribute("text-anchor"), Some("middle"));
                }
            }

            // The day label's icon is the finding's only one (da-0w8le).
            let icons: Vec<_> = (doc.descendants())
                .filter(|n| n.attribute("fill") == Some("#ffff00"))
                .map(|n| n.ancestors().find_map(|a| a.attribute("class")))
                .collect();
            assert_eq!(icons, [Some("day-error")], "{orientation:?}: {svg}");
        }
    }

    /// da-az40e: the icon is drawn after the day's bands, so nothing of a
    /// day can cover it.
    #[test]
    fn the_warning_icon_is_drawn_over_the_bands() {
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let svg = render_dayview_svg(&compute_dayview(&one_day_with_block(true, orientation)));
            let icon = svg.find(r#"<g class="day-error" data-day="0""#);
            let last_band = svg.rfind(r#"class="block""#);
            assert!(
                icon.is_some() && last_band.is_some() && icon > last_band,
                "{orientation:?}: {svg}"
            );
        }
    }

    /// da-p8kn4: on every day of a picture, at every size that changes the
    /// label's form (three, two or one lines, right-aligned or centered), the
    /// icon stands outside the band, by its own day's label and over none of
    /// its lines, and inside the image: in the top left corner as datum.day's
    /// where that is clear.
    #[test]
    fn the_warning_icon_stands_outside_the_band_by_the_label() {
        let num = |n: roxmltree::Node, a: &str| n.attribute(a).unwrap().parse::<f64>().unwrap();
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            for day_height in [200.0, 100.0, 84.0, 72.0, 60.0, 39.0, 30.0, 26.0, 20.0, 14.0] {
                for label_width in [None, Some(30.0)] {
                    let mut cfg = one_day_with_block(true, orientation);
                    cfg.days.push(cfg.days[0].clone());
                    cfg.width = 200.0;
                    cfg.day_height = day_height;
                    cfg.label_width = label_width;
                    let layout = compute_dayview(&cfg);
                    let svg = render_dayview_svg(&layout);
                    let doc = roxmltree::Document::parse(&svg).unwrap();
                    let of = format!("{orientation:?} {day_height} {label_width:?}");
                    let icons: Vec<_> = (doc.descendants())
                        .filter(|n| n.attribute("class") == Some("day-error"))
                        .collect();
                    assert_eq!(icons.len(), 2, "{of}");
                    for (i, icon) in icons.into_iter().enumerate() {
                        let at = icon.attribute("transform").unwrap();
                        let at = at.strip_prefix("translate(").unwrap();
                        let (x, y) = at.trim_end_matches(')').split_once(',').unwrap();
                        let (x, y): (f64, f64) = (x.parse().unwrap(), y.parse().unwrap());
                        let inner = icon.first_element_child().unwrap();
                        let size = num(inner, "width");
                        assert!(size >= 6.0, "{of}: {size}");

                        // The day's label box, which is not the band.
                        let geom = PlotGeom::new(&layout);
                        let offset = layout.days[i].day_offset;
                        let (bx, by, bw, bh) = match orientation {
                            Orientation::Horizontal => {
                                (0.0, offset, layout.label_width, day_height)
                            }
                            Orientation::Vertical => {
                                (geom.data_x + offset, 0.0, day_height, layout.label_width)
                            }
                        };
                        assert!(
                            x >= bx && x + size <= bx + bw && y >= by && y + size <= by + bh,
                            "{of}: day {i}'s icon ({x},{y}) {size} out of its label box"
                        );
                        match orientation {
                            Orientation::Horizontal => assert!(x + size <= geom.data_x, "{of}"),
                            Orientation::Vertical => assert!(y + size <= geom.data_y, "{of}"),
                        }
                        assert!(x + layout.margin >= 0.0 && y + layout.margin >= 0.0, "{of}");

                        // A one-line label filling a column cut to its width
                        // leaves no room; the mark stays, in the corner.
                        if label_width.is_some() && day_height < 30.0 {
                            continue;
                        }
                        // Over none of the day's lines, each measured from the picture.
                        let group = (doc.descendants())
                            .find(|n| {
                                n.attribute("class") == Some("day-label")
                                    && n.attribute("data-day") == Some(&i.to_string())
                            })
                            .unwrap();
                        let lines: Vec<_> = (group.children())
                            .filter(|n| n.attribute("class") == Some("date-label"))
                            .collect();
                        assert!(!lines.is_empty(), "{of}");
                        for line in lines {
                            let fs = num(line, "font-size");
                            let width = text_width(line.text().unwrap(), fs);
                            let lx = bx + num(line, "x")
                                - match line.attribute("text-anchor") {
                                    Some("end") => width,
                                    _ => width / 2.0,
                                };
                            let ly = by + num(line, "y") - fs / 2.0;
                            assert!(
                                x + size <= lx || lx + width <= x || y + size <= ly || ly + fs <= y,
                                "{of}: day {i}'s icon ({x},{y}) {size} over {:?} at ({lx},{ly})",
                                line.text()
                            );
                        }
                        // The web's corner, at the web's 1 em, where it is clear.
                        if label_width.is_none() && day_height >= 100.0 {
                            assert_eq!((x - bx, y - by), (2.0, 2.0), "{of}");
                            assert_eq!(size, layout.label_font_size, "{of}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn multi_state_block_emits_diagonal_stripe_pattern() {
        // da-trrs: a parallel state set renders as 45° stripes, one per
        // member — never as segments split along the time axis, which is
        // dayview's language for a real state transition.
        let mut cfg = one_day_with_block(false, Orientation::Horizontal);
        cfg.days[0].fields[0].blocks[0].fill =
            BlockFill::MultiState(vec!["#ff0000".into(), "#00ff00".into(), "#0000ff".into()]);
        let layout = compute_dayview(&cfg);
        let svg = render_dayview_svg(&layout);
        assert!(svg.contains("<defs>"), "pattern defs emitted: {svg}");
        assert!(svg.contains("<pattern"));
        assert!(svg.contains(r#"patternTransform="rotate(45)""#));
        assert!(svg.contains("#ff0000"));
        assert!(svg.contains("#00ff00"));
        assert!(svg.contains("#0000ff"));
        assert!(svg.contains("multi-state"));
        assert!(svg.contains("url(#"));
        // Exactly one rect for the block — not one segment per state.
        assert_eq!(svg.matches(r#"class="block multi-state""#).count(), 1);
        // Stripes span the whole block; no sub-block split along time.
        let stripes = svg.matches(r#"<rect x="#).count();
        assert_eq!(stripes, 3, "one stripe rect per state: {svg}");
    }

    #[test]
    fn identical_multi_state_blocks_share_one_pattern_def() {
        // Patterns are userSpaceOnUse, so equal (colors, row height) blocks
        // share a def and stay in phase instead of bloating <defs>.
        let mut cfg = one_day_with_block(false, Orientation::Horizontal);
        let fill = BlockFill::MultiState(vec!["#aa3333".into(), "#33aa33".into()]);
        cfg.days[0].fields[0].blocks[0].fill = fill.clone();
        let mut second = cfg.days[0].fields[0].blocks[0].clone();
        second.start_ms += 3 * 3_600_000;
        second.end_ms += 3 * 3_600_000;
        second.fill = fill;
        cfg.days[0].fields[0].blocks.push(second);
        let layout = compute_dayview(&cfg);
        let svg = render_dayview_svg(&layout);
        assert_eq!(svg.matches("<pattern ").count(), 1, "one shared def: {svg}");
        assert_eq!(svg.matches(r#"class="block multi-state""#).count(), 2);
    }

    #[test]
    fn stripe_pattern_ids_name_their_colours_across_renders() {
        // da-8kryw: dayview strip days are separate SVGs inlined in one page,
        // where `url(#id)` resolves to the page's first element of that id.
        let render = |colors: &[&str]| {
            let mut cfg = one_day_with_block(false, Orientation::Horizontal);
            cfg.days[0].fields[0].blocks[0].fill =
                BlockFill::MultiState(colors.iter().map(|c| c.to_string()).collect());
            render_dayview_svg(&compute_dayview(&cfg))
        };
        let def = |svg: &str| {
            let start = svg.find("<pattern ").expect("a pattern def");
            let end = start + svg[start..].find("</pattern>").unwrap();
            svg[start..end].to_string()
        };
        let a = def(&render(&["#aa3333", "#33aa33"]));
        let b = def(&render(&["#662741", "#3366aa", "#aaaa33"]));
        let id = |d: &str| d.split('"').nth(1).unwrap().to_string();
        assert_ne!(id(&a), id(&b), "different stripes, different ids");
        assert_eq!(
            a,
            def(&render(&["#aa3333", "#33aa33"])),
            "same stripes, same def"
        );
    }

    #[test]
    fn gridlines_rendered_over_data() {
        // Gridlines must appear AFTER data blocks (so they overlay), as in
        // the original datum (dayview.ts: data → axis → grid).
        let layout = compute_dayview(&one_day_with_block(false, Orientation::Horizontal));
        let svg = render_dayview_svg(&layout);
        let block_idx = svg.find(r#"class="block""#).expect("block present");
        let grid_idx = svg.find("gridline").expect("gridline present");
        assert!(
            block_idx < grid_idx,
            "gridlines must be emitted after data blocks (block@{block_idx}, grid@{grid_idx})",
        );
    }

    /// da-adoxf: a moment logged at now is drawn over the now-line, which
    /// shows either side of it, and so is a bar running to now. At three
    /// days to a phone the line is wider than minutes of the day.
    #[test]
    fn a_mark_at_now_is_drawn_over_the_now_line() {
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let mut cfg = one_day_with_block(false, orientation);
            let field = &mut cfg.days[0].fields[0];
            field.points[0].time_ms = cfg.now_ms;
            field.blocks[0].end_ms = cfg.now_ms;
            let svg = render_dayview_svg(&compute_dayview(&cfg));
            let now = svg.find("current-time-line").expect("a now-line");
            let dot = svg.find(r#"class="point-"#).expect("the dot");
            let bar = svg.find(r#"class="block""#).expect("the bar");
            assert!(now < dot && now < bar, "{svg}");

            // Beside a now strip the line stands a gap past now, over the
            // marks and the gridlines, as nowview draws it.
            cfg.right_panel_width = 40.0;
            let svg = render_dayview_svg(&compute_dayview(&cfg));
            let now = svg.find("current-time-line").expect("a now-line");
            let grid = svg.rfind("gridline").expect("gridlines");
            let dot = svg.rfind(r#"class="point-"#).expect("the dot");
            assert!(now > dot && now > grid, "{svg}");
        }
    }

    #[test]
    fn now_line_omitted_when_no_today() {
        let cfg = DayviewConfig {
            days: vec![DayviewDayInput {
                date: None,
                label_lines: vec!["Mon".into()],
                start_ms: DAY_START,
                end_ms: DAY_START + 24 * HOUR,
                errors: Vec::new(),
                fields: vec![],
                spans: Vec::new(),
            }],
            now_ms: DAY_START + 100 * HOUR,
            width: 800.0,
            day_height: 100.0,
            orientation: Orientation::Horizontal,
            ..Default::default()
        };
        let layout = compute_dayview(&cfg);
        let svg = render_dayview_svg(&layout);
        assert!(!svg.contains("current-time-line"));
    }

    #[test]
    fn html_wrap_includes_doctype() {
        let html = wrap_dayview_svg_in_html("<svg></svg>");
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<svg></svg>"));
    }

    /// da-6hg6v: a mark that HAS an entry names it; one that has none
    /// carries no `data-id` at all, so a reader tests for the attribute
    /// and never has to know a sentinel.
    #[test]
    fn a_mark_names_its_entry_and_omits_the_attribute_when_it_has_none() {
        let mut cfg = one_day_with_block(false, Orientation::Horizontal);
        let field = &mut cfg.days[0].fields[0];
        field.blocks[0].id = Some("b17ew04s0c85".into());
        let svg = render_dayview_svg(&compute_dayview(&cfg));
        assert!(svg.contains(r#"data-id="b17ew04s0c85""#), "{svg}");
        // The dot was left without one.
        let dot = svg
            .split(r#"<circle class="point-bg""#)
            .nth(1)
            .expect("a dot");
        let dot = &dot[..dot.find('>').expect("tag close")];
        assert!(!dot.contains("data-id"), "{dot}");
    }

    /// da-qietq: a dot is its symbol alone. The disc stays the mark but is
    /// never painted, and a plain dot's circle is the disc's full size.
    #[test]
    fn a_dot_paints_no_disc_and_its_circle_is_full_size() {
        let svg = render_dayview_svg(&compute_dayview(&one_day_with_block(
            false,
            Orientation::Horizontal,
        )));
        let dot = svg
            .split(r#"<circle class="point-bg""#)
            .nth(1)
            .expect("a dot");
        let (disc, fg) = dot.split_once('>').expect("tag close");
        assert!(disc.contains(r#"fill-opacity="0""#), "{disc}");
        let r = |tag: &str| {
            tag.split(r#" r=""#)
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_string()
        };
        assert!(fg.starts_with(r##"<circle class="point-fg""##), "{fg}");
        assert!(fg.contains(r##"fill="#ff0000""##), "{fg}");
        assert_eq!(r(fg), r(disc));
    }

    /// da-lqo7x: a state change at an instant, in a tall lane, is a dotted
    /// line the lane's height, not a dot the lane's size; the mark under it
    /// is a strip wider than the line, named and titled as a dot's disc is.
    #[test]
    fn a_moment_is_a_dotted_line_across_its_lane() {
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let mut cfg = one_day_with_block(false, orientation);
            let field = &mut cfg.days[0].fields[0];
            field.height_frac = 0.4;
            field.points[0].moment = true;
            field.points[0].title = Some("body: run".into());
            let svg = render_dayview_svg(&compute_dayview(&cfg));
            assert!(!svg.contains("<circle class=\"point"), "{svg}");
            let mark = svg
                .split(r#"<rect class="point-bg""#)
                .nth(1)
                .expect("a moment's mark");
            let (strip, rest) = mark.split_once("</rect>").expect("a titled mark");
            let num = |tag: &str, k: &str| -> f64 {
                let v = tag.split(&format!(r#" {k}=""#)).nth(1).unwrap();
                v[..v.find('"').unwrap()].parse().unwrap()
            };
            let (along, across) = match orientation {
                Orientation::Horizontal => (num(strip, "width"), num(strip, "height")),
                Orientation::Vertical => (num(strip, "height"), num(strip, "width")),
            };
            assert_eq!((along, across), (MOMENT_HIT_PX, 40.0), "{strip}");
            assert!(strip.contains(r#"fill-opacity="0""#), "{strip}");
            assert!(strip.contains(r#"data-at="#), "{strip}");
            assert!(strip.contains("<title>body: run</title>"), "{strip}");
            let line = rest.strip_prefix(r#"<line class="point-fg moment""#);
            let line = &line.expect(rest)[..rest.find("/>").unwrap()];
            assert!(line.contains(r#"stroke-dasharray="#), "{line}");
            assert!(line.contains(r##"stroke="#ff0000""##), "{line}");
            let length = (num(line, "x2") - num(line, "x1")).abs()
                + (num(line, "y2") - num(line, "y1")).abs();
            assert_eq!(length, 40.0, "{line}");
        }
    }

    /// da-6hg6v: the now-chunk is the open block of the state a field is
    /// in, so it names the entry that opened that state — and, having
    /// never carried any other attribute, it carries only that one.
    #[test]
    fn the_now_chunk_names_its_entry_and_nothing_else() {
        let mut cfg = one_day_with_block(false, Orientation::Horizontal);
        cfg.right_panel_width = 40.0;
        let layout = compute_dayview(&cfg);
        let named = render_dayview_svg_with(
            &layout,
            DayviewSvgOpts {
                right_panel_fills: &[RightPanelFill {
                    field: "mood".into(),
                    fill: BlockFill::Single("#abcdef".into()),
                    id: Some("d9plbzg641as".into()),
                }],
                ..Default::default()
            },
        );
        let chunk = named
            .split(r#"<rect class="now-chunk"#)
            .nth(1)
            .unwrap_or_else(|| panic!("no now-chunk in {named}"));
        let chunk = &chunk[..chunk.find('>').expect("tag close")];
        assert!(chunk.contains(r#"data-id="d9plbzg641as""#), "{chunk}");
        assert!(!chunk.contains("data-field"), "{chunk}");

        let unnamed = render_dayview_svg_with(
            &layout,
            DayviewSvgOpts {
                right_panel_fills: &[RightPanelFill {
                    field: "mood".into(),
                    fill: BlockFill::Single("#abcdef".into()),
                    id: None,
                }],
                ..Default::default()
            },
        );
        assert!(unnamed.contains(r#"class="now-chunk""#), "{unnamed}");
        assert!(!unnamed.contains("data-id"), "{unnamed}");
    }

    /// `one_day_with_block` at 100px an hour, its day cut where the clock
    /// jumped: a block over 06:00–07:00 of real time and a dot at 08:00.
    fn jumped(spans: &[(i64, i64, i64, &str)]) -> String {
        render_dayview_svg(&compute_dayview(&jumped_config(spans)))
    }

    fn jumped_config(spans: &[(i64, i64, i64, &str)]) -> DayviewConfig {
        let mut cfg = DayviewConfig {
            width: 2400.0,
            margin: 0.0,
            label_width: Some(0.0),
            ..one_day_with_block(false, Orientation::Horizontal)
        };
        cfg.days[0].spans = (spans.iter())
            .map(|(start, lo, hi, label)| DayviewSpan {
                start_ms: DAY_START + start * HOUR,
                end_ms: DAY_START + (start + hi - lo) * HOUR,
                lo: *lo as f64 / 24.0,
                hi: *hi as f64 / 24.0,
                label: label.to_string(),
                // The clock its wall hours are of its real ones.
                offset_s: Some(((lo - start) * 3600) as i32),
            })
            .collect();
        cfg
    }

    /// The hatch is written whatever else `<defs>` holds: an icon whose
    /// own markup says `dead-zone` once stood in for it.
    #[test]
    fn a_dead_zone_is_hatched_beside_an_icon_that_names_one() {
        let mut cfg = jumped_config(&[(0, 0, 7, "UTC+1"), (7, 8, 24, "UTC+2")]);
        let field = &mut cfg.days[0].fields[0];
        field.icon =
            Some(r#"<svg viewBox="0 0 2 2"><rect class="dead-zone" width="2"/></svg>"#.into());
        field.points[0].icon = true;
        let svg = render_dayview_svg(&compute_dayview(&cfg));
        assert_eq!(svg.matches(r#"<pattern id="dead-zone""#).count(), 1);
    }

    /// The clock skipped 07:00–08:00: each stretch is a day group with its
    /// own straight axis, the skipped hour is hatched, and its ends say
    /// which offset each side ran at.
    #[test]
    fn a_forward_jump_draws_a_hatched_zone_between_two_axes() {
        let svg = jumped(&[(0, 0, 7, "UTC+1"), (7, 8, 24, "UTC+2")]);
        let groups: Vec<&str> = svg.split(r#"<g class="day-data""#).skip(1).collect();
        assert_eq!(groups.len(), 2);
        assert!(groups[0].starts_with(
            r#" data-day="0" data-from="2025-04-27T00:00:00.000Z" data-to="2025-04-27T07:00:00.000Z" data-axis="x" data-lo="0" data-hi="700" data-offset="0">"#
        ));
        assert!(groups[1].starts_with(
            r#" data-day="0" data-from="2025-04-27T07:00:00.000Z" data-to="2025-04-27T23:00:00.000Z" data-axis="x" data-lo="800" data-hi="2400" data-offset="3600">"#
        ));
        assert!(svg.contains(r##"<rect class="dead-zone" x="700" y="0" width="100" height="100" fill="url(#dead-zone)" pointer-events="none"/>"##));
        assert_eq!(svg.matches(r#"<pattern id="dead-zone""#).count(), 1);
        // Each label upright along its end, across the band, so it takes
        // its height of the axis and not its length, and its foot toward
        // the stretch it names: 07:00's back, 08:00's on.
        assert!(svg.contains(r#"<g transform="translate(706.4 50)"><text class="zone-label" dy="0.35em" text-anchor="middle" transform="rotate(90)" font-size="14""#));
        assert!(svg.contains(r#"<g transform="translate(793.6 50)"><text class="zone-label" dy="0.35em" text-anchor="middle" transform="rotate(-90)" font-size="14""#));
        // Down a vertical axis the band runs sideways, and so does the text.
        let vertical = DayviewConfig {
            orientation: Orientation::Vertical,
            ..jumped_config(&[(0, 0, 7, "UTC+1"), (7, 8, 24, "UTC+2")])
        };
        let svg = render_dayview_svg(&compute_dayview(&vertical));
        let labels: Vec<&str> = (svg.split(r#"<text class="zone-label""#).skip(1))
            .map(|t| &t[..t.find('>').unwrap()])
            .collect();
        assert_eq!(labels.len(), 2);
        assert!(
            labels.iter().all(|t| !t.contains("transform")),
            "{labels:?}"
        );
        // The dot an hour after the jump is at 09:00, and nothing forks.
        assert!(groups[1].contains(r#"<circle class="point-bg" cx="900" cy="17.5" r="4""#));
        assert!(!svg.contains(r#"<path class="block""#));
    }

    /// The clock went from 07:00 back to 06:00: each stretch has a lane,
    /// bounded by an unstroked path, 5% of the band between them, and a mark is drawn at the
    /// size its lane gives it.
    #[test]
    fn a_backward_jump_draws_each_stretch_in_its_own_lane() {
        let svg = jumped(&[(0, 0, 7, "UTC+2"), (7, 6, 24, "UTC+1")]);
        let groups: Vec<&str> = svg.split(r#"<g class="day-data""#).skip(1).collect();
        assert_eq!(groups.len(), 2);
        // The first 06:00–07:00 is the near 47.5% of the band; mood's own
        // 10%–25% of it is 4.75–11.875px there.
        assert!(groups[0].contains(
            r##"<path class="block" d="M600,4.75L700,4.75L700,11.875L600,11.875Z" fill="#abcdef""##
        ));
        // The lanes' bounds: narrowing from 05:28 to 05:48 to a cap at 07:00,
        // and from a cap at 06:00 to whole again from 07:12 to 07:32, each a
        // path that draws nothing (da-bqcln).
        let outline = |group: &str| -> Vec<(f64, f64)> {
            let d = group.split(r#"<path class="lane" d=""#).nth(1).unwrap();
            let end = d.find('"').unwrap();
            assert!(d[end..].starts_with(r#"" fill="none" pointer-events="none"/>"#));
            let d = &d[1..end];
            (d.split('L').map(|p| p.split_once(',').unwrap()))
                .map(|(x, y)| {
                    (
                        (x.parse::<f64>().unwrap() * 100.0).round() / 100.0,
                        y.parse().unwrap(),
                    )
                })
                .collect()
        };
        assert!(groups[0].starts_with(
            r#" data-day="0" data-from="2025-04-27T00:00:00.000Z" data-to="2025-04-27T07:00:00.000Z" data-axis="x" data-lo="0" data-hi="700" data-offset="0">"#,
        ));
        let (near, far) = (outline(groups[0]), outline(groups[1]));
        assert_eq!(near.len(), 20);
        assert_eq!(
            [near[0], near[8], near[9], near[10], near[11], near[19]],
            [
                (545.92, 0.0),
                (579.25, 0.0),
                (700.0, 0.0),
                (700.0, 47.5),
                (579.25, 47.5),
                (545.92, 100.0)
            ]
        );
        assert_eq!(far.len(), 20);
        assert_eq!(
            [far[0], far[8], far[9], far[10], far[11], far[19]],
            [
                (754.08, 0.0),
                (720.75, 52.5),
                (600.0, 52.5),
                (600.0, 100.0),
                (720.75, 100.0),
                (754.08, 100.0)
            ]
        );
        // An hour after the jump is 07:00 again, in the far lane.
        assert!(groups[1].contains(r#"<circle class="point-bg" cx="700" cy="60.8125" r="1.9""#));
        assert!(!svg.contains("dead-zone"));
    }

    /// da-zh83r: each lane draws the edge facing the other, S included, as
    /// one straight piece a bend, out of nothing at the day's own edge.
    #[test]
    fn a_lane_draws_its_inner_edge_fading_into_the_days_own() {
        let svg = jumped(&[(0, 0, 7, "UTC+2"), (7, 6, 24, "UTC+1")]);
        type Point = (f64, f64);
        let pieces = |group: &str| -> Vec<(Point, Point, f64)> {
            let edge = group.split(r#"<g class="lane-edge""#).nth(1).unwrap();
            let edge = edge.split("</g>").next().unwrap();
            (edge.split(r#"<path d=""#).skip(1))
                .map(|p| {
                    let (d, rest) = p.split_once('"').unwrap();
                    let (a, b) = d[1..].split_once('L').unwrap();
                    let at = |p: &str| {
                        let (x, y) = p.split_once(',').unwrap();
                        (x.parse::<f64>().unwrap(), y.parse::<f64>().unwrap())
                    };
                    let o = rest.split('"').nth(1).unwrap().parse().unwrap();
                    (at(a), at(b), o)
                })
                .collect()
        };
        let groups: Vec<&str> = svg.split(r#"<g class="day-data""#).skip(1).collect();
        let (near, far) = (pieces(groups[0]), pieces(groups[1]));
        // The S's 8 pieces and the straight run, the facing edge alone: the
        // near lane's from the band's far edge to 47.5%, the far lane's from
        // 52.5% to the band's near edge. Then the cap.
        assert_eq!((near.len(), far.len()), (10, 10));
        let round = |v: f64| (v * 100.0).round() / 100.0;
        assert_eq!((round(near[0].0 .0), near[0].0 .1), (545.92, 100.0));
        assert_eq!((round(near[8].0 .0), near[8].1), ((579.25), (700.0, 47.5)));
        assert_eq!(far[0].0, (600.0, 52.5));
        assert_eq!((round(far[8].1 .0), far[8].1 .1), (754.08, 0.0));
        // The cap crosses the lane where the hour that happened twice ends,
        // as bright as the run: 07:00 on the near lane, 06:00 on the far.
        let cap = (near[9].0, near[9].1, near[9].2);
        assert_eq!(cap, ((700.0, 0.0), (700.0, 47.5), LANE_EDGE_OPACITY));
        let cap = (far[9].0, far[9].1, far[9].2);
        assert_eq!(cap, ((600.0, 52.5), (600.0, 100.0), LANE_EDGE_OPACITY));
        // Brightness: none where the edge meets the day's, which draws
        // nothing, full by the S's middle, a major hour line's between the
        // lanes.
        let up = near[..9].iter().map(|p| p.2);
        let down = far[..9].iter().rev().map(|p| p.2);
        for side in [up.collect::<Vec<_>>(), down.collect()] {
            assert_eq!(side[0], 0.0);
            assert!(side[1] > 0.0 && side[1] < LANE_EDGE_OPACITY);
            assert_eq!(side[4], LANE_EDGE_OPACITY);
            assert!(side.windows(2).all(|w| w[0] <= w[1]), "{side:?}");
            assert_eq!(side[8], LANE_EDGE_OPACITY);
        }
        // An end at the axis's own edge has no label and no cap: an hour
        // repeated from midnight forks the band from there.
        let midnight = jumped(&[(0, 0, 1, "UTC+2"), (1, 0, 24, "UTC+1")]);
        let groups: Vec<&str> = midnight.split(r#"<g class="day-data""#).skip(1).collect();
        assert_eq!(
            pieces(groups[0])
                .iter()
                .filter(|p| p.0 .0 == p.1 .0)
                .count(),
            1
        );
        assert_eq!(
            pieces(groups[1])
                .iter()
                .filter(|p| p.0 .0 == p.1 .0)
                .count(),
            0
        );
        // An ordinary day and a clock moved forward fork nothing.
        assert!(!jumped(&[(0, 0, 24, "UTC")]).contains("lane-edge"));
        assert!(!jumped(&[(0, 0, 7, "UTC+1"), (7, 8, 24, "UTC+2")]).contains("lane-edge"));
    }

    /// A label as drawn, in the picture's units: its text, its ink's box
    /// along x (from the advance [`text_width`] estimates) and its line
    /// from cap height to baseline.
    #[derive(Debug)]
    struct Drawn {
        at: String,
        text: String,
        left: f64,
        right: f64,
        top: f64,
        base: f64,
        attrs: String,
    }

    fn labels_drawn(svg: &str) -> Vec<Drawn> {
        let attr = |tag: &str, name: &str| -> String {
            let key = format!(r#" {name}=""#);
            tag.split(&key)
                .nth(1)
                .map_or("", |v| v.split('"').next().unwrap())
                .to_string()
        };
        let num = |v: String| v.trim_end_matches("em").parse::<f64>().unwrap();
        (svg.split(r#"<text class="point-label "#).skip(1))
            .map(|t| {
                let (tag, rest) = t.split_once('>').unwrap();
                let text = rest.split('<').next().unwrap().to_string();
                let fs = num(attr(tag, "font-size"));
                let x = num(attr(tag, "x")) + num(attr(tag, "dx")) * fs;
                let base = num(attr(tag, "y")) + num(attr(tag, "dy")) * fs;
                let w = text_width(&text, fs);
                let left = match attr(tag, "text-anchor").as_str() {
                    "start" => x,
                    "middle" => x - w / 2.0,
                    _ => x - w,
                };
                Drawn {
                    at: tag.split('"').next().unwrap().to_string(),
                    text,
                    left,
                    right: left + w,
                    top: base - 0.7 * fs,
                    base,
                    attrs: tag.to_string(),
                }
            })
            .collect()
    }

    /// A day of one field: a bar 06:00–09:00 and a dot at 12:00, each
    /// printing `labels`, each one's text its position's name.
    fn labelled(orientation: Orientation, at: &[LabelAt]) -> String {
        let labels: Vec<MarkLabel> = (at.iter())
            .map(|a| MarkLabel {
                text: a.name().to_string(),
                at: *a,
            })
            .collect();
        let mut config = one_day_with_block(false, orientation);
        let f = &mut config.days[0].fields[0];
        f.blocks[0].end_ms = DAY_START + 9 * HOUR;
        f.blocks[0].labels = labels.clone();
        f.points[0].time_ms = DAY_START + 12 * HOUR;
        f.points[0].labels = labels;
        render_dayview_svg(&compute_dayview(&config))
    }

    /// The box of the first mark `class` names: x, y, width, height.
    fn mark_box(svg: &str, class: &str) -> [f64; 4] {
        let tag = svg.split(class).nth(1).unwrap().split('>').next().unwrap();
        let get = |name: &str| -> f64 {
            let key = format!(r#" {name}=""#);
            tag.split(&key)
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .parse()
                .unwrap()
        };
        match class.contains("circle") {
            true => {
                let r = get("r");
                [get("cx") - r, get("cy") - r, 2.0 * r, 2.0 * r]
            }
            false => [get("x"), get("y"), get("width"), get("height")],
        }
    }

    /// da-cepjy: a dot's labels stand where they are named, relative to
    /// time: over and under it across time, before and after it along time,
    /// so over is above a horizontal view's dot and left of a vertical one's.
    #[test]
    fn a_dots_labels_stand_where_they_are_named() {
        use LabelAt::*;
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let svg = labelled(orientation, &[Over, Under, Before, After]);
            let [x, y, w, h] = mark_box(&svg, r#"<circle class="point-bg""#);
            let drawn = labels_drawn(&svg);
            let dot: Vec<_> = drawn
                .iter()
                .filter(|d| {
                    d.left > x - 60.0
                        && d.right < x + w + 60.0
                        && d.top > y - 30.0
                        && d.base < y + h + 30.0
                })
                .collect();
            assert_eq!(dot.len(), 4, "{orientation:?}: {drawn:#?}");
            let side = |d: &Drawn| -> &str {
                let mid = (d.left + d.right) / 2.0;
                if d.base <= y + 1e-9 && (mid - (x + w / 2.0)).abs() < 1e-6 {
                    "up"
                } else if d.top >= y + h - 1e-9 && (mid - (x + w / 2.0)).abs() < 1e-6 {
                    "down"
                } else if d.right <= x + 1e-9 && d.top < y + h / 2.0 && d.base > y + h / 2.0 {
                    "left"
                } else if d.left >= x + w - 1e-9 && d.top < y + h / 2.0 && d.base > y + h / 2.0 {
                    "right"
                } else {
                    "on it"
                }
            };
            let want = match orientation {
                Orientation::Horizontal => ["up", "down", "left", "right"],
                Orientation::Vertical => ["left", "right", "up", "down"],
            };
            for (d, want) in dot.iter().zip(want) {
                assert_eq!(
                    (d.at.as_str(), side(d)),
                    (d.text.as_str(), want),
                    "{orientation:?}: {d:?}"
                );
            }
        }
    }

    /// da-cepjy: a bar's ten positions: three over it and three under it, at
    /// its start, middle and end, and at each end one inside and one outside.
    #[test]
    fn a_bars_labels_stand_at_its_ten_positions() {
        use LabelAt::*;
        let bar = [
            OverStart,
            OverMiddle,
            OverEnd,
            UnderStart,
            UnderMiddle,
            UnderEnd,
            OutsideStart,
            InsideStart,
            InsideEnd,
            OutsideEnd,
        ];
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let svg = labelled(orientation, &bar);
            let [x, y, w, h] = mark_box(&svg, r#"<rect class="block""#);
            let (r, b) = (x + w, y + h);
            let drawn = labels_drawn(&svg);
            let on_bar: Vec<_> = drawn.iter().take(bar.len()).collect();
            let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
            for (d, at) in on_bar.iter().zip(bar) {
                assert_eq!(d.at, at.name(), "{orientation:?}");
                let mid_x = (d.left + d.right) / 2.0;
                let ok = match (orientation, at) {
                    // Over is above a horizontal bar, at its start, middle or end.
                    (Orientation::Horizontal, OverStart) => d.base <= y && near(d.left, x),
                    (Orientation::Horizontal, OverMiddle) => {
                        d.base <= y && near(mid_x, x + w / 2.0)
                    }
                    (Orientation::Horizontal, OverEnd) => d.base <= y && near(d.right, r),
                    (Orientation::Horizontal, UnderStart) => d.top >= b && near(d.left, x),
                    (Orientation::Horizontal, UnderMiddle) => {
                        d.top >= b && near(mid_x, x + w / 2.0)
                    }
                    (Orientation::Horizontal, UnderEnd) => d.top >= b && near(d.right, r),
                    (Orientation::Horizontal, OutsideStart) => d.right < x,
                    (Orientation::Horizontal, InsideStart) => d.left > x && d.right < r,
                    (Orientation::Horizontal, InsideEnd) => d.left > x && d.right < r,
                    (Orientation::Horizontal, _) => d.left > r,
                    // Over is left of a vertical bar, at its top, middle or bottom.
                    (Orientation::Vertical, OverStart) => {
                        d.right < x && d.top >= y && d.top < y + h / 2.0
                    }
                    (Orientation::Vertical, OverMiddle) => {
                        d.right < x && d.top < y + h / 2.0 && d.base > y + h / 2.0
                    }
                    (Orientation::Vertical, OverEnd) => {
                        d.right < x && d.base <= b && d.base > y + h / 2.0
                    }
                    (Orientation::Vertical, UnderStart) => {
                        d.left > r && d.top >= y && d.top < y + h / 2.0
                    }
                    (Orientation::Vertical, UnderMiddle) => {
                        d.left > r && d.top < y + h / 2.0 && d.base > y + h / 2.0
                    }
                    (Orientation::Vertical, UnderEnd) => {
                        d.left > r && d.base <= b && d.base > y + h / 2.0
                    }
                    (Orientation::Vertical, OutsideStart) => d.base < y && near(mid_x, x + w / 2.0),
                    (Orientation::Vertical, InsideStart) => d.top > y && d.base < y + h / 2.0,
                    (Orientation::Vertical, InsideEnd) => d.base < b && d.top > y + h / 2.0,
                    (Orientation::Vertical, _) => d.top > b && near(mid_x, x + w / 2.0),
                };
                // A vertical bar's lane is 15 wide: inside it, a name is cut.
                let inside = matches!(at, InsideStart | InsideEnd);
                let whole = d.text == at.name();
                assert!(
                    ok && (whole || inside && orientation == Orientation::Vertical),
                    "{orientation:?} {at:?}: bar {:?}, {d:#?}",
                    [x, y, w, h]
                );
            }
        }
    }

    /// A label inside a bar that does not fit is cut with `…` to the room it
    /// has, never moved; along a horizontal axis it carries that room and its
    /// whole text. One at an edge a day cuts the bar at is not drawn there.
    #[test]
    fn a_label_inside_a_bar_is_cut_to_fit() {
        let mut config = one_day_with_block(false, Orientation::Horizontal);
        let long = "a long name for a short bar";
        let f = &mut config.days[0].fields[0];
        f.blocks[0].labels = vec![
            MarkLabel {
                text: long.into(),
                at: LabelAt::InsideStart,
            },
            MarkLabel {
                text: "ok".into(),
                at: LabelAt::InsideEnd,
            },
        ];
        let svg = render_dayview_svg(&compute_dayview(&config));
        let [x, _, w, _] = mark_box(&svg, r#"<rect class="block""#);
        let drawn = labels_drawn(&svg);
        assert_eq!(drawn.len(), 2, "{drawn:#?}");
        let cut = &drawn[0];
        assert!(
            cut.text.ends_with('…') && cut.text.chars().count() > 1,
            "{cut:?}"
        );
        assert!(long.starts_with(cut.text.trim_end_matches('…')), "{cut:?}");
        assert!(cut.left > x && cut.right <= x + w, "{cut:?} in {x} + {w}");
        assert!(
            cut.attrs.contains(&format!(r#"data-text="{long}""#)),
            "{}",
            cut.attrs
        );
        assert!(
            cut.attrs.contains(&format!(r#"data-room="{w}""#)),
            "{}",
            cut.attrs
        );
        assert_eq!(drawn[1].text, "ok", "what fits is whole");

        // Cut by the day at 06:00, the bar keeps its end's labels alone.
        let f = &mut config.days[0].fields[0];
        f.blocks[0].start_ms = DAY_START - HOUR;
        f.blocks[0].labels = [LabelAt::OverStart, LabelAt::OverMiddle, LabelAt::OverEnd]
            .map(|at| MarkLabel {
                text: at.name().into(),
                at,
            })
            .to_vec();
        let svg = render_dayview_svg(&compute_dayview(&config));
        let at: Vec<_> = labels_drawn(&svg).into_iter().map(|d| d.at).collect();
        assert_eq!(at, ["over-middle", "over-end"]);
    }

    /// A dot reads a bar's position as the side it is on, and a bar a dot's.
    #[test]
    fn a_position_of_the_other_marks_is_read_as_its_side() {
        use LabelAt::*;
        for at in LabelAt::ALL {
            assert_eq!(LabelAt::named(at.name()), Some(at));
            assert!(
                matches!(at.on_dot(), Over | Under | Before | After),
                "{at:?}"
            );
            assert!(
                !matches!(at.on_bar(), Over | Under | Before | After),
                "{at:?}"
            );
        }
        assert_eq!([OverEnd.on_dot(), InsideStart.on_dot()], [Over, Before]);
        assert_eq!([Over.on_bar(), After.on_bar()], [OverMiddle, OutsideEnd]);
    }
}
