//! The IR Cabinet's Alignment section: where IR B sits in time against IR A
//! (`paramsPanel/irAlignmentPanel.ts`). With one IR loaded it is that IR's response alone.

use super::*;
use crate::ui::number_box::{NumberBox, number_box};
use crate::ui::plots::{plot_card, range_text, response_shape};
use rune::Key;

/// slotBOffset's reach either way, in ms.
const MAX_OFFSET_MS: f64 = 10.0;
/// How far a mic moves for an offset, at the speed of sound.
const CM_PER_MS: f64 = 34.3;
const RESPONSE_DB: (f64, f64) = (-36.0, 18.0);
const RESPONSE_H: f32 = 140.0;
const WAVES_H: f32 = 120.0;
const MATCH_H: f32 = 40.0;

/// IR A's colour and IR B's, here and on their cards.
pub(super) fn slot_colours(theme: &Theme) -> [Color; 2] {
    if theme.is_light() {
        [argb(0xF22868A0), argb(0xF2BE6014)]
    } else {
        [argb(0xF248A8E0), argb(0xF2F0A040)]
    }
}

pub(super) fn slot_filled(node: &GraphNode, slot: usize) -> bool {
    node.resource_at(slot)
        .is_some_and(|r| !r.resource_id.is_empty() || !r.file_path.is_empty())
}

pub(super) fn switched_on(node: &GraphNode, key: &str) -> bool {
    node.param(key, 0.0) >= 0.5
}

/// "+0.42 ms", to the microsecond when it is that fine.
fn format_offset(ms: f64) -> String {
    let sign = if ms > 0.0 { "+" } else { "" };

    if ms != 0.0 && ms.abs() < 0.1 {
        format!("{sign}{ms:.3} ms")
    } else {
        format!("{sign}{ms:.2} ms")
    }
}

/// What the offset means as a mic move: "B 14.4 cm closer".
fn describe_distance(ms: f64) -> String {
    let cm = ms.abs() * CM_PER_MS;

    if cm < 0.05 {
        return tr("effects.bWhereItWasCaptured").to_string();
    }

    let far = if cm < 10.0 {
        format!("{cm:.1}")
    } else {
        format!("{cm:.0}")
    };
    let way = if ms < 0.0 {
        tr("effects.closer")
    } else {
        tr("effects.furtherAway")
    };
    tr_args("effects.bCm", &[("value", &far), ("value2", &way)])
}

/// How alike the two are with B moved by `ms`, both as captured (`matchAtOffset`).
fn match_at(ia: &IrAlignmentData, ms: f64) -> f64 {
    let last = ia.match_by_offset.len().saturating_sub(1);

    if last < 2 {
        return ia.match_score;
    }

    let at = (ms * ia.sample_rate / 1000.0 + last as f64 / 2.0).clamp(0.0, last as f64);
    let low = at.floor() as usize;
    let high = (low + 1).min(last);
    let (a, b) = (f64::from(ia.match_by_offset[low]), f64::from(ia.match_by_offset[high]));
    a + (at - low as f64) * (b - a)
}

/// The stretch of time the waveforms show: where it starts, in ms of A's time, and its length.
fn wave_view(ia: &IrAlignmentData, offset: f64) -> (f64, f64) {
    let start_b = ia.onset_b_ms + offset;
    (
        ia.onset_a_ms.min(start_b) - 0.5,
        ((start_b - ia.onset_a_ms).abs() + 3.5).max(4.0),
    )
}

/// Rounded to the microsecond, which keeps a saved preset readable.
fn set_offset(s: &mut AppState, node_id: &str, ms: f64) {
    let ms = (ms.clamp(-MAX_OFFSET_MS, MAX_OFFSET_MS) * 1000.0).round() / 1000.0;
    s.proto.set_node_param(&mut s.client, node_id, "slotBOffset", ms);
    s.request_response_if_needed();
}

/// Says so when a setting changes what the offset does.
fn note(node: &GraphNode) -> Option<String> {
    let blend = node.param("irBlend", 0.0);

    if switched_on(node, "lrSplit") {
        Some(tr("effects.lRSplitIsOn").to_string())
    } else if blend <= 0.01 || blend >= 0.99 {
        let end = if blend <= 0.01 { "A" } else { "B" };
        Some(tr_args("effects.irBlendIsAllSo", &[("blend", &end)]))
    } else {
        None
    }
}

/// The section, for a cabinet with an IR in it. The cards above it have each IR's own Invert, so
/// it only has them where a custom layout has taken the cards' place.
pub fn build_ir_alignment(s: &AppState, node: &GraphNode, with_inverts: bool, theme: &Theme) -> Option<El> {
    let (has_a, has_b) = (slot_filled(node, 0), slot_filled(node, 1));

    if !has_a && !has_b {
        return None;
    }

    let ia = &s.client.ext.ir_alignment;
    let w = s.dynamic_widths.get("ir_align").copied().unwrap_or(680.0).max(200.0);
    let small = |t: String| text(t).font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary());
    let title = |key: &str| {
        let style = &theme.skin.group_title;
        let words = tr(key);
        text(if style.upper {
            words.to_uppercase()
        } else {
            words.to_string()
        })
        .font(theme.control_text_style(style))
        .color(argb(style.colour))
    };
    let section = |name: &str| {
        let section = col().w_full().px(14.0).py(12.0).gap(8.0).child(title(name));
        apply_control_box(section, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)))
    };
    let analysed = !ia.waveform_a.is_empty() || !ia.waveform_b.is_empty();
    let waiting = if ia.error.is_empty() {
        tr("effects.analysing").to_string()
    } else {
        ia.error.clone()
    };
    let response = |name: &str, right: El, label: String, unrelated: bool| {
        let shape = response_shape(
            theme,
            [w - 2.0 * theme.skin.card_padding.max(10.0), RESPONSE_H],
            RESPONSE_DB,
            &ia.summed_freqs,
            &ia.summed_db,
            unrelated.then_some(ia.unrelated_db.as_slice()),
        );
        let plot = el()
            .w_full()
            .h(RESPONSE_H)
            .label(label)
            .child(canvas(shape).absolute(0.0, 0.0).w_full().h(RESPONSE_H));
        plot_card(
            theme,
            name,
            Some(right),
            apply_control_box(plot, &theme.skin.plot, None),
        )
    };
    // The width everything in the section is drawn to.
    let measure = || {
        el().w_full().h(0.0).on_layout_tx(|s: &mut AppState, r, tx| {
            if (s.dynamic_widths.get("ir_align").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                s.dynamic_widths.insert("ir_align".to_string(), r[2]);
            } else {
                tx.live_only();
            }
        })
    };

    if !has_a || !has_b {
        let letter = if has_a { "A" } else { "B" };
        let status = if analysed || !ia.summed_db.is_empty() {
            String::new()
        } else {
            waiting
        };
        return Some(section("effects.irResponse2").child(measure()).child(response(
            &tr_args("effects.ir", &[("letter", &letter)]),
            range_text(theme, &status),
            tr_args("effects.responseOfIr", &[("slot", &letter)]),
            false,
        )));
    }

    let offset = node.param("slotBOffset", 0.0).clamp(-MAX_OFFSET_MS, MAX_OFFSET_MS);
    let (inv_a, inv_b) = (switched_on(node, "slotAPolarity"), switched_on(node, "slotBPolarity"));
    let sign = if inv_a != inv_b { -1.0 } else { 1.0 };
    let colours = slot_colours(theme);
    let lined = (offset - ia.aligned_offset_ms).abs() < 0.02 && (inv_a != inv_b) == ia.invert_b;
    let status = if !analysed {
        waiting
    } else if lined {
        tr("effects.linedUp").to_string()
    } else {
        tr_args(
            "effects.linesUpAt",
            &[
                ("alignedOffsetMs", &format_offset(ia.aligned_offset_ms)),
                ("polarity", &if ia.invert_b { ", B inverted" } else { "" }),
            ],
        )
    };
    let key = |colour: Color, name: &str| {
        row()
            .center_y()
            .gap(6.0)
            .child(el().w(14.0).h(3.0).radius(2.0).fill(colour))
            .child(text(name).font(theme.ui_font(11.0, 700.0)).color(theme.text()))
    };
    let header = row()
        .w_full()
        .flex_wrap()
        .center_y()
        .gaps(8.0, 12.0)
        .child(key(colours[0], tr("common.irA")))
        .child(key(colours[1], tr("common.irB")))
        .child(spacer())
        .child(small(status));

    let step_by = |ms: f64, label: &str, help: &str| {
        let nid = node.id.clone();
        alignment_button(s, theme, &format!("ira/nudge{ms}"), label, false, false, move |s| {
            set_offset(s, &nid, offset + ms)
        })
        .help(tr(help))
    };
    let (nid_auto, nid_zero, nid_typed) = (node.id.clone(), node.id.clone(), node.id.clone());
    let (aligned, flip) = (ia.aligned_offset_ms, inv_a != ia.invert_b);
    let auto = alignment_button(
        s,
        theme,
        "ira/auto",
        tr("common.autoAlign"),
        true,
        !analysed,
        move |s| {
            // B is set against A as A stands, so A is never flipped.
            if flip != inv_b {
                let on = f64::from(u8::from(flip));
                s.proto.set_node_param(&mut s.client, &nid_auto, "slotBPolarity", on);
            }

            set_offset(s, &nid_auto, aligned);
        },
    )
    .help(tr("effects.moveIrBAndFlip"));
    let zero = alignment_button(s, theme, "ira/zero", tr("common.zero"), false, false, move |s| {
        set_offset(s, &nid_zero, 0.0)
    })
    .help(tr("effects.putIrBBackWhere"));
    let typed = number_box(
        s,
        theme,
        &NumberBox {
            key: format!("ira/off/{}", node.id),
            value: format!("{}", (offset * 1000.0).round() / 1000.0),
            unit: "ms",
            label: tr("effects.irBOffsetInMs"),
            width: 60.0,
            size: 12.0,
            min: -MAX_OFFSET_MS,
            max: MAX_OFFSET_MS,
        },
        move |s, ms| set_offset(s, &nid_typed, ms),
    );
    let controls = row()
        .w_full()
        .flex_wrap()
        .center_y()
        .gaps(8.0, 12.0)
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr("effects.offset"))
                        .font(theme.ui_font(11.0, 700.0))
                        .color(theme.text_secondary()),
                )
                .child(typed),
        )
        .child(
            row()
                .gap(4.0)
                .child(step_by(-0.1, "\u{2212}0.1", "effects.01MsEarlier"))
                .child(step_by(-0.01, "\u{2212}.01", "effects.001MsEarlier"))
                .child(step_by(0.01, "+.01", "effects.001MsLater"))
                .child(step_by(0.1, "+0.1", "effects.01MsLater")),
        )
        .child(auto)
        .child(zero);

    let invert = |param: &'static str, name: &str, on: bool| {
        let nid = node.id.clone();
        row()
            .center_y()
            .gap(6.0)
            .child(
                toggle_switch(&format!("ira/{param}"), theme, on, false, move |s: &mut AppState| {
                    let to = if on { 0.0 } else { 1.0 };
                    s.proto.set_node_param(&mut s.client, &nid, param, to);
                    s.request_response_if_needed();
                })
                .help(tr(name)),
            )
            .child(
                text(tr(name))
                    .font(theme.ui_font(11.0, 700.0))
                    .color(theme.text_secondary()),
            )
    };
    let mut readouts = row().w_full().flex_wrap().center_y().gaps(8.0, 12.0);

    if with_inverts {
        readouts = readouts
            .child(invert("slotAPolarity", "effects.invertA", inv_a))
            .child(invert("slotBPolarity", "effects.invertB", inv_b));
    }

    readouts = readouts
        .child(small(format!(
            "{} · {}",
            format_offset(offset),
            describe_distance(offset)
        )))
        .child(spacer());

    if analysed {
        let match_now = match_at(ia, offset) * sign;
        let cancelling = match_now < 0.0;
        let words = tr_args(
            "effects.match",
            &[
                ("match", &if cancelling { "\u{2212}" } else { "+" }),
                ("match2", &format!("{:.0}", match_now.abs() * 100.0)),
                ("match3", &if cancelling { tr("effects.cancellingSuffix") } else { "" }),
            ],
        );
        readouts = readouts.child(text(words).font(theme.ui_font(11.0, 700.0)).color(if cancelling {
            theme.warning()
        } else {
            theme.text_secondary()
        }));
    }

    let out = section("effects.alignment")
        .child(measure())
        .child(header)
        .child(waves(s, node, offset, [inv_a, inv_b], w, theme))
        .child(match_strip(s, node, offset, sign, w, theme))
        .child(controls)
        .child(readouts)
        .child(response(
            tr("effects.aBResponse"),
            range_text(theme, tr("effects.dashedWithoutInterference")),
            tr("effects.responseOfIrAAnd").to_string(),
            true,
        ))
        .children(note(node).map(|n| small(n).wrap().w_full()));
    Some(out)
}

fn alignment_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    label: &str,
    main: bool,
    disabled: bool,
    press: impl Fn(&mut AppState) + 'static,
) -> El {
    let look = ButtonLook::Edged;
    let button = skinned_button(
        key,
        theme,
        &s.assets,
        look,
        None,
        Some(label),
        None,
        27.0,
        11.0,
        disabled,
        press,
    );

    if main {
        button.border(1.0, theme.accent())
    } else {
        button
    }
}

/// Both IRs' starts, B where the offset puts it: dragged, or moved with the arrow keys.
fn waves(s: &AppState, node: &GraphNode, offset: f64, inverted: [bool; 2], w: f32, theme: &Theme) -> El {
    let ia = &s.client.ext.ir_alignment;
    // Held still through a drag, so the waves do not slide out from under the pointer.
    let (start, span) = s.ir_align_view.unwrap_or_else(|| wave_view(ia, offset));
    let mid = WAVES_H / 2.0;
    let grid = theme.plot_grid();
    let to_x = |ms: f64| ((ms - start) / span) as f32 * w;
    let mut sh = Shape::new()
        .view_box(w, WAVES_H)
        .line([0.0, mid], [w, mid], 1.0, LineCap::Butt, grid);

    for ms in start.ceil() as i32..=(start + span).floor() as i32 {
        let x = to_x(f64::from(ms));
        sh = sh.line([x, 0.0], [x, WAVES_H], 1.0, LineCap::Butt, grid);
    }

    let traces = [(&ia.waveform_a, 0.0), (&ia.waveform_b, offset)];

    for (slot, (samples, shift)) in traces.into_iter().enumerate() {
        // Each to its own peak: their shapes and timing are what line up, not their levels.
        let peak = samples.iter().fold(0.0_f32, |p, v| p.max(v.abs()));

        if peak <= 0.0 {
            continue;
        }

        let scale = WAVES_H * 0.44 / peak * if inverted[slot] { -1.0 } else { 1.0 };
        let mut path = Path::new();
        let mut pen_down = false;

        for px in 0..w as usize {
            let ms = start + px as f64 / f64::from(w) * span - shift;
            let at = ms * ia.sample_rate / 1000.0;

            if at < 0.0 || at as usize + 1 >= samples.len() {
                pen_down = false;
                continue;
            }

            let i = at as usize;
            let value = samples[i] + (at - i as f64) as f32 * (samples[i + 1] - samples[i]);
            let p = [px as f32, mid - value * scale];
            path = if pen_down { path.line_to(p) } else { path.move_to(p) };
            pen_down = true;
        }

        sh = sh.stroke_path(&path, 1.5, LineCap::Round, slot_colours(theme)[slot]);
    }

    let (nid, nid_key) = (node.id.clone(), node.id.clone());
    let ready = !ia.waveform_b.is_empty();
    let plot = el()
        .key(format!("ira/wave/{}", node.id))
        .w_full()
        .h(WAVES_H)
        .cursor(Cursor::ResizeEw)
        .focusable(true)
        .role("slider")
        .label(tr("effects.irBOffsetDragTo"))
        .help(tr("effects.irBOffsetDragTo"))
        .on_key(move |s: &mut AppState, ev, tx: &mut Tx| {
            let step = if tx.mods().shift { 0.1 } else { 0.01 };

            let by = match &ev.key {
                Key::Left | Key::Down => -step,
                Key::Right | Key::Up => step,
                _ => return false,
            };

            set_offset(s, &nid_key, offset + by);
            true
        })
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down if !ready => d.data = f32::NAN,
            Phase::Down if d.clicks >= 2 => {
                d.data = f32::NAN;
                set_offset(s, &nid, 0.0);
            }
            Phase::Down => {
                d.data = offset as f32;
                s.ir_align_view = Some((start, span));
            }
            Phase::Move if !d.data.is_nan() => {
                // Shift for a tenth of the pointer's travel.
                let fine = if tx.mods().shift { 0.1 } else { 1.0 };
                let ms = f64::from(d.dx / s.stage_zoom.drawn()) * span / f64::from(w) * fine;
                set_offset(s, &nid, f64::from(d.data) + ms);
            }
            Phase::Move => {}
            Phase::Up => s.ir_align_view = None,
        })
        .child(canvas(sh).absolute(0.0, 0.0).w_full().h(WAVES_H));
    apply_control_box(plot, &theme.skin.plot, None)
}

/// How alike the two are at every offset: above the line they reinforce, below it they cancel.
fn match_strip(s: &AppState, node: &GraphNode, offset: f64, sign: f64, w: f32, theme: &Theme) -> El {
    let ia = &s.client.ext.ir_alignment;
    let mid = MATCH_H / 2.0;
    let to_x = |ms: f64| ((ms + MAX_OFFSET_MS) / (2.0 * MAX_OFFSET_MS)) as f32 * w;
    let grid = theme.plot_grid();
    let [a, b] = slot_colours(theme);
    let mut sh = Shape::new()
        .view_box(w, MATCH_H)
        .line([0.0, mid], [w, mid], 1.0, LineCap::Butt, grid);

    for ms in (-10..=10).step_by(2) {
        let x = to_x(f64::from(ms));
        sh = sh.line([x, mid - 3.0], [x, mid + 3.0], 1.0, LineCap::Butt, grid);
    }

    if ia.match_by_offset.len() > 2 {
        let mut area = vec![[0.0, mid]];
        area.extend((0..=w as usize).map(|px| {
            let ms = px as f64 / f64::from(w) * 2.0 * MAX_OFFSET_MS - MAX_OFFSET_MS;
            [px as f32, mid - (sign * match_at(ia, ms)) as f32 * (mid - 2.0)]
        }));
        area.push([w, mid]);
        let fill = if theme.is_light() { 0.3 } else { 0.4 };
        let at = to_x(ia.aligned_offset_ms);
        let dashes = rune::StrokeStyle::new().with_dash_array([3.0, 3.0]);
        sh = sh.fill(area, set_alpha(a, fill)).stroke_styled(
            vec![[at, 0.0], [at, MATCH_H]],
            false,
            1.0,
            dashes,
            theme.text_secondary(),
        );
        let now = to_x(offset);
        sh = sh.line([now, 0.0], [now, MATCH_H], 2.0, LineCap::Butt, b);
    }

    let nid = node.id.clone();
    let strip = el()
        .key(format!("ira/match/{}", node.id))
        .w_full()
        .h(MATCH_H)
        .cursor(Cursor::Pointer)
        .label(tr("effects.howAlikeAAndB"))
        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
            if d.phase != Phase::Up {
                let ms = f64::from(d.x / w) * 2.0 * MAX_OFFSET_MS - MAX_OFFSET_MS;
                set_offset(s, &nid, ms);
            }
        })
        .child(canvas(sh).absolute(0.0, 0.0).w_full().h(MATCH_H));
    apply_control_box(strip, &theme.skin.plot, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_reads_as_time_and_as_a_mic_move() {
        assert_eq!(format_offset(0.0), "0.00 ms");
        assert_eq!(format_offset(0.42), "+0.42 ms");
        assert_eq!(format_offset(-0.012), "-0.012 ms");
        assert_eq!(describe_distance(0.0), tr("effects.bWhereItWasCaptured"));
        assert!(describe_distance(-0.42).contains("14"));
        assert!(describe_distance(0.1).contains("3.4"));
    }

    #[test]
    fn the_match_is_read_between_the_offsets_it_was_worked_out_at() {
        // Five offsets, a millisecond apart.
        let ia = IrAlignmentData {
            sample_rate: 1000.0,
            match_by_offset: vec![0.0, 0.5, 1.0, -0.5, 0.0],
            ..Default::default()
        };
        assert_eq!(match_at(&ia, 0.0), 1.0);
        assert_eq!(match_at(&ia, -1.5), 0.25);
        assert_eq!(match_at(&ia, 0.5), 0.25);
        assert_eq!(match_at(&ia, 50.0), 0.0);
    }

    #[test]
    fn the_waves_view_holds_both_onsets() {
        let ia = IrAlignmentData {
            onset_a_ms: 1.0,
            onset_b_ms: 1.5,
            ..Default::default()
        };
        assert_eq!(wave_view(&ia, 0.0), (0.5, 4.0));
        assert_eq!(wave_view(&ia, -3.5), (-2.5, 6.5));
    }
}
