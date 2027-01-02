//! Play → Setlist (`performancePads.ts`): the setlist and its controls in one line, its pads, a
//! stomp for each effect in the chain, and the preset's scenes. The three rows share the
//! height there is, so nothing here ever scrolls. A preset with no stomps, or one scene, leaves
//! their row empty, so the pads do not move from one preset to the next.

use super::setlist::{add_bank_and_name_it, bank_name_input, pad_tile, rename_bank};
use crate::app_state::{AppState, ConfirmAction, StompPad};
use crate::i18n::{tr, tr_args};
use crate::model_ext::SetlistBank;
use crate::theme::{Theme, argb, mix, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button, with_midi_learn};
use rune::{Align, Color, Cursor, El, col, el, row, text};

pub(super) const BAR_H: f32 = 30.0;
/// The space for the rows on the first frame, before it is measured.
const FIRST_SIZE: [f32; 2] = [700.0, 280.0];

/// The room a pad has. A shorter one sheds its second line, then its number's own row.
#[derive(Clone, Copy)]
pub(super) struct PadFace {
    pub w: f32,
    pub h: f32,
}

impl PadFace {
    pub fn one_line(self) -> bool {
        self.h <= 62.0
    }

    pub fn has_sub(self) -> bool {
        self.h > 104.0
    }

    pub fn name_lines(self) -> usize {
        if self.h >= 180.0 { 5 } else { 2 }
    }

    pub fn name_size(self) -> f32 {
        match (self.w, self.h) {
            (w, _) if w <= 130.0 => 13.0,
            (_, h) if h <= 62.0 => 13.0,
            (w, h) if w >= 190.0 && h >= 110.0 => 18.0,
            _ => 15.0,
        }
    }
}

/// How `count` stomps or scenes stand: in one row, or in two where they would be too narrow to read.
/// None have a row's room as well.
struct LiveRow {
    cols: usize,
    lines: usize,
}

impl LiveRow {
    fn new(count: usize, width: f32) -> Self {
        let count = count.max(1);
        let two = (width <= 560.0 && count >= 7) || (width <= 900.0 && count >= 11);
        let cols = if two { count.div_ceil(2).max(4) } else { count };
        Self {
            cols,
            lines: count.div_ceil(cols),
        }
    }

    /// Its share of the height, where a row of four pads has 1.7.
    fn weight(&self) -> f32 {
        if self.lines > 1 { 1.6 } else { 1.0 }
    }

    fn most(&self) -> f32 {
        if self.lines > 1 { 200.0 } else { 120.0 }
    }
}

/// The steps to the setlists before and after this one, then its name.
fn build_bar(s: &AppState, theme: &Theme) -> Vec<El> {
    let sl = &s.client.ext.setlists;
    let bank = sl.current_bank();

    if let Some(bank) = bank.filter(|b| s.setlist_editing_bank.as_deref() == Some(b.id.as_str())) {
        return build_bar_editor(s, theme, bank);
    }

    let at = bank.and_then(|b| sl.banks.iter().position(|other| other.id == b.id));
    let before = at.and_then(|i| i.checked_sub(1)).and_then(|i| sl.banks.get(i));
    let after = at.and_then(|i| sl.banks.get(i + 1));
    let step = |key: &str, icon: &str, what: &str, target: Option<&SetlistBank>, none: &str| {
        let name = target.map_or(none, |b| b.name.as_str());
        let id = target.map(|b| b.id.clone()).unwrap_or_default();
        bar_button(
            s,
            theme,
            key,
            icon,
            &format!("{what}: {name}"),
            target.is_none(),
            move |s| {
                s.proto.select_setlist(&id);
            },
        )
    };
    let name = bank.map_or(tr("setlist.noSetlistSelected"), |b| b.name.as_str());

    vec![
        with_midi_learn(
            step(
                "sl/prev/false",
                "ui-triangle-down",
                tr("setlist.previousBank"),
                before,
                tr("setlist.first"),
            ),
            "setlist.bankDown".to_string(),
            tr("setlist.setlistBankDown").to_string(),
        ),
        with_midi_learn(
            step(
                "sl/next/false",
                "ui-triangle-up",
                tr("setlist.nextBank"),
                after,
                tr("setlist.last"),
            ),
            "setlist.bankUp".to_string(),
            tr("setlist.setlistBankUp").to_string(),
        ),
        with_midi_learn(
            row()
                .min_w(0.0)
                .h(BAR_H)
                .px(4.0)
                .center_y()
                .child(text(name).font(theme.title_font(14.0)).color(theme.text()).truncate()),
            "setlist.bankSelect".to_string(),
            tr("setlist.setlistSelectBank").to_string(),
        ),
    ]
}

/// Edit and Add, beside the options menu.
pub(super) fn build_bar_actions(s: &AppState, theme: &Theme) -> Vec<El> {
    let mut bar = Vec::new();

    if let Some(bank) = s.client.ext.setlists.current_bank() {
        let (id, name) = (bank.id.clone(), bank.name.clone());
        bar.push(bar_button(
            s,
            theme,
            "sl/bedit/false",
            "ui-pencil",
            tr("setlist.editBank"),
            false,
            move |s| {
                s.setlist_editing_bank = Some(id.clone());
                s.setlist_bank_name_edit = crate::text_field::TextEdit::new(&name);
            },
        ));
    }

    bar.push(bar_button(
        s,
        theme,
        "sl/add-bank/perf",
        "ui-plus",
        tr("setlist.addBank"),
        false,
        add_bank_and_name_it,
    ));
    bar
}

fn bar_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    icon: &str,
    help: &str,
    disabled: bool,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Edged,
        Some(icon),
        None,
        Some(BAR_H),
        BAR_H,
        13.0,
        disabled,
        act,
    )
    .label(help)
    .help(help)
}

fn build_bar_editor(s: &AppState, theme: &Theme, bank: &SetlistBank) -> Vec<El> {
    let (id, del_id, del_name) = (bank.id.clone(), bank.id.clone(), bank.name.clone());
    let button = |key: &str, look: ButtonLook, label: &'static str, act: Box<dyn Fn(&mut AppState)>| {
        skinned_button(
            key,
            theme,
            &s.assets,
            look,
            None,
            Some(label),
            None,
            BAR_H,
            11.0,
            false,
            act,
        )
    };
    vec![
        bank_name_input(s, theme, &bank.id).h(BAR_H).grow(1.0).min_w(60.0),
        button(
            "sl/bsave",
            ButtonLook::Primary,
            tr("common.save"),
            Box::new(move |s| rename_bank(s, &id)),
        ),
        button(
            "sl/bcancel",
            ButtonLook::Edged,
            tr("common.cancel"),
            Box::new(|s| s.setlist_editing_bank = None),
        ),
        button(
            "sl/bdel",
            ButtonLook::Unsaved,
            tr("common.delete"),
            Box::new(move |s| {
                s.setlist_editing_bank = None;
                s.ask_confirm(
                    tr("setlist.deleteSetlist"),
                    tr_args("common.deleteLayoutThisCannotBe", &[("name", &del_name)]),
                    tr("common.delete"),
                    ConfirmAction::DeleteSetlistBank(del_id.clone()),
                );
            }),
        ),
    ]
}

/// The page: the bar, the setlist in its middle and `controls` at its right end, over the rows.
pub(super) fn build_setlist_stage(s: &AppState, theme: &Theme, controls: Vec<El>) -> El {
    let gap = if s.is_wide() { 10.0 } else { 8.0 };
    let setlist = row().min_w(0.0).center_y().gap(6.0).children(build_bar(s, theme));
    let controls = row().center_y().gap(6.0).children(controls);
    let bar = row().w_full().center_y().gap(6.0);
    let bar = if s.setlist_bank_editor_open() {
        bar.child(setlist.grow(1.0)).child(controls)
    } else {
        // The ends share what the setlist leaves, so it is in the middle; a long name is cut short
        // before the buttons at the right are.
        bar.child(el().flex_basis(0.0).grow(1.0))
            .child(setlist.shrink())
            .child(controls.flex_basis(0.0).grow(1.0).justify_end())
    };

    let widths = &s.dynamic_widths;
    let width = widths.get("sl_rows_w").copied().unwrap_or(FIRST_SIZE[0]);
    let height = widths.get("sl_rows_h").copied().unwrap_or(FIRST_SIZE[1]);
    let stomps = s.active_stomps();

    // A preset with one scene has nothing to switch between.
    let scene_count = match &s.client.active_preset {
        Some(p) if p.scenes.len() > 1 => p.scenes.len(),
        _ => 0,
    };

    let rows = [LiveRow::new(stomps.len(), width), LiveRow::new(scene_count, width)];

    let count = s.client.ext.setlists.pads_shown();
    let one_row = count == 4 || (width >= 900.0 && height <= 300.0);
    let (cols, lines) = if one_row { (count, 1) } else { (count / 2, 2) };
    let pads_weight = if one_row { 1.7 } else { 2.9 };
    let room = height - rows.len() as f32 * gap;
    let unit = room / (pads_weight + rows.iter().map(LiveRow::weight).sum::<f32>());
    let live_h = |row: &LiveRow| (unit * row.weight()).min(row.most()).max(1.0);
    let pads_h = room - rows.iter().map(live_h).sum::<f32>();
    let face = PadFace {
        w: (width - (cols - 1) as f32 * gap) / cols as f32,
        h: (pads_h - (lines - 1) as f32 * gap) / lines as f32,
    };

    let pads = if let Some(bank) = s.client.ext.setlists.current_bank() {
        lay_out(count, cols, gap, |i| pad_tile(s, theme, false, bank, i, face))
    } else {
        col()
            .w_full()
            .gap(6.0)
            .center()
            .radius(10.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(
                text(tr("setlist.noSetlistSelected"))
                    .font(theme.ui_font(12.5, 700.0))
                    .color(theme.text()),
            )
            .child(
                text(tr("setlist.createASetlistInThe"))
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_secondary()),
            )
    };
    let mut stage = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(gap)
        .clip_rounded(0.0)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let known = |key: &str| s.dynamic_widths.get(key).copied().unwrap_or(0.0);

            if (known("sl_rows_w") - r[2]).abs() > 0.5 || (known("sl_rows_h") - r[3]).abs() > 0.5 {
                s.dynamic_widths.insert("sl_rows_w".to_string(), r[2]);
                s.dynamic_widths.insert("sl_rows_h".to_string(), r[3]);
            } else {
                tx.live_only();
            }
        })
        .child(pads.grow(1.0).min_h(0.0));

    let [stomp_row, scene_row] = &rows;

    if stomps.is_empty() {
        stage = stage.child(el().key("sl/no-stomps").w_full().h(live_h(stomp_row)));
    } else {
        let row = stomp_row;
        let h = live_h(row);
        let pad_h = (h - (row.lines - 1) as f32 * gap) / row.lines as f32;
        let pad_w = (width - (row.cols - 1) as f32 * gap) / row.cols as f32;
        let pads = lay_out(stomps.len(), row.cols, gap, |i| {
            stomp_tile(s, theme, &stomps[i], pad_w, pad_h)
        });
        stage = stage.child(pads.h(h).label(tr("setlist.stompPads")));
    }

    if scene_count == 0 {
        stage = stage.child(el().key("sl/no-scenes").w_full().h(live_h(scene_row)));
    } else {
        let row = scene_row;
        let h = live_h(row);
        let size = [width / row.cols as f32, h / row.lines as f32];
        let strip = scene_strip(s, theme, scene_count, row.cols, size[0], size[1]);
        stage = stage.child(strip.h(h).label(tr("setlist.scenePads")));
    }

    col().w_full().h_full().min_h(0.0).gap(gap).child(bar).child(stage)
}

/// `count` tiles of one size, `cols` to a row.
fn lay_out(count: usize, cols: usize, gap: f32, tile: impl Fn(usize) -> El) -> El {
    let line = |first: usize| {
        let tiles = (first..first + cols).map(|i| {
            let tile = if i < count { tile(i) } else { el() };
            tile.grow(1.0).w(0.0).min_w(0.0).h_full()
        });
        row().w_full().grow(1.0).h(0.0).min_h(0.0).gap(gap).children(tiles)
    };
    col()
        .w_full()
        .gap(gap)
        .children((0..count).step_by(cols.max(1)).map(line))
}

/// A lit tile's fill. `mix` works in linear light, where a tint of one strength shows far more on a
/// dark card than on a light one: `amounts` are for each.
fn lit_fill(theme: &Theme, light: Color, amounts: [f32; 2]) -> Color {
    mix(theme.card(), light, amounts[usize::from(theme.is_light())])
}

/// A footswitch (`.performance-footswitch`): a metal cap in a washer. The ring between the two is
/// its lamp, lit in `colour`.
fn footswitch(theme: &Theme, colour: Color, on: bool, size: f32) -> El {
    let unlit = argb(if theme.is_light() { 0xFF8B9098 } else { 0xFF15171A });
    let ring = if on {
        mix(colour, argb(0xFFFFFFFF), 0.08)
    } else {
        mix(unlit, colour, if theme.is_light() { 0.22 } else { 0.1 })
    };
    let cap = size * 0.74;
    let metal = [
        (0.0, argb(0xFFB9BEC6)),
        (0.62, argb(0xFFB9BEC6)),
        (0.72, argb(0xFF6D737C)),
        (0.86, argb(0xFF9AA0A9)),
        (1.0, argb(0xFF565B63)),
    ];
    let shine = [(0.0, argb(0xBFFFFFFF)), (1.0, argb(0x00FFFFFF))];
    let washer = el().size(size, size).min_w(size).radius(size * 0.5).fill(ring);
    let washer = if on {
        washer.shadow(0.0, size * 0.28, set_alpha(colour, 0.8))
    } else {
        washer.shadow(1.0, 4.0, argb(0x59000000))
    };
    washer.center().child(
        el().size(cap, cap)
            .radius(cap * 0.5)
            .radial_gradient([0.5, 0.5], [cap * 0.5; 2], metal)
            .shadow(1.0, 3.0, argb(0x99000000))
            .child(
                el().size(cap, cap)
                    .radius(cap * 0.5)
                    .radial_gradient([0.38, 0.3], [cap * 0.4; 2], shine),
            ),
    )
}

/// A stomp is a pedal: its own box, with a footswitch over its effect's name, both in the colour of
/// its kind. A short one has the switch beside the name.
fn stomp_tile(s: &AppState, theme: &Theme, stomp: &StompPad, w: f32, h: f32) -> El {
    let node = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&stomp.node_id));
    let Some(node) = node else {
        return el();
    };
    let effect = s.client.node_display_name(node);
    let colour = s.assets.presentation.category_colour(stomp.kind);
    let (fills, edge, ink) = if stomp.on {
        ([[0.1, 0.3], [0.04, 0.2]], set_alpha(colour, 0.75), theme.text())
    } else {
        (
            [[0.008, 0.05]; 2],
            mix(theme.border_medium(), colour, 0.3),
            theme.text_secondary(),
        )
    };
    let state = if stomp.on { tr("common.on2") } else { tr("common.off") };
    let (id, on) = (stomp.node_id.clone(), stomp.on);
    let tall = h >= 54.0;
    // Small: the name comes before the size of the switch.
    let small = h < 92.0 && w <= 150.0;
    let size = if tall {
        58.0f32.min(h * if small { 0.38 } else { 0.52 }).min(w * 0.6)
    } else {
        34.0f32.min(h * 0.74).min(w * 0.34)
    };
    let gap = if tall { 9.0f32.min(h * 0.08) } else { 9.0 };
    let icon = (w > if tall { 105.0 } else { 150.0 }).then(|| {
        let name = s.assets.presentation.icon_for("", stomp.kind);
        icon_el(
            &s.assets,
            &name,
            16.0,
            mix(ink, colour, if stomp.on { 0.75 } else { 0.65 }),
        )
    });
    // Given its width, or a long name would keep to one line and run out of the pad.
    let beside = if tall { 0.0 } else { size + gap };
    let name_w = (w - 12.0 - beside - if icon.is_some() { 22.0 } else { 0.0 }).max(0.0);
    let name = text(effect.clone())
        .font(theme.ui_font(if small { 11.0 } else { live_name_size(w) }, 700.0))
        .color(ink)
        .max_w(name_w);
    // A long name takes a second line where there is height for it.
    let name = if h >= 92.0 || (small && h >= 30.0) {
        name.wrap().max_lines(2).align(Align::Center)
    } else {
        name.truncate()
    };
    let label = row().min_w(0.0).gap(6.0).center_y().children(icon).child(name);
    let face = if tall { col().center() } else { row().center() };
    let tile = face
        .key(format!("sl/stomp/{}", stomp.node_id))
        .focusable(true)
        .gap(gap)
        .px(5.0)
        .radius(12.0)
        .clip_rounded(12.0)
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, lit_fill(theme, colour, fills[0])),
                (1.0, lit_fill(theme, colour, fills[1])),
            ],
        )
        .border(1.0, edge)
        .hover_border(colour)
        .cursor(Cursor::Pointer)
        .role("switch")
        .checked(stomp.on)
        .label(effect.clone())
        .help(format!("{effect}: {state}"))
        .on_press(move |s: &mut AppState| s.proto.set_node_bypassed(&mut s.client, &id, on))
        .child(footswitch(theme, colour, stomp.on, size))
        .child(label);
    let address = crate::midi_address::node_enabled_address(&s.client, node);
    with_midi_learn(tile, address, tr_args("midi.onOff", &[("effectLabel", &effect)]))
}

/// The size of a stomp's or scene's name.
fn live_name_size(w: f32) -> f32 {
    if w < 84.0 { 11.0 } else { 12.5 }
}

/// The scenes are one control, as only one plays: a strip of segments, the playing one lit.
fn scene_strip(s: &AppState, theme: &Theme, count: usize, cols: usize, w: f32, h: f32) -> El {
    lay_out(count, cols, 0.0, |i| {
        let last = |place: usize, of: usize| place + 1 == of;
        let ends = [last(i % cols, cols), last(i / cols, count.div_ceil(cols))];
        scene_segment(s, theme, i, w, h, ends)
    })
    .radius(12.0)
    .clip_rounded(12.0)
    .fill(theme.card())
    .border(1.0, theme.border_medium())
}

/// `ends`: whether it is the last of its line, and in the last line.
fn scene_segment(s: &AppState, theme: &Theme, index: usize, w: f32, h: f32, ends: [bool; 2]) -> El {
    let Some(scene) = s.client.active_preset.as_ref().and_then(|p| p.scenes.get(index)) else {
        return el();
    };
    let on = scene.id == s.client.active_scene_id;
    let ink = if on { argb(0xFFFFFFFF) } else { theme.text_secondary() };
    let untitled = tr_args("common.scene", &[("index", &(index + 1))]);

    let title = match scene.title.trim() {
        "" => untitled.clone(),
        title => title.to_string(),
    };

    let id = scene.id.clone();
    let narrow = w < 100.0;

    let number_size = match h {
        _ if narrow => 15.0,
        h if h < 44.0 => 17.0,
        _ => 24.0,
    };

    let number = (title != untitled).then(|| {
        text((index + 1).to_string())
            .font(theme.ui_font(number_size, 800.0))
            .color(if on { ink } else { set_alpha(ink, 0.6) })
    });
    let line = |el: El| el.fill(theme.border_medium());
    let segment = row()
        .key(format!("sl/scene/{index}"))
        .focusable(true)
        .center()
        .gap(if narrow { 5.0 } else { 10.0 })
        .px(5.0)
        .cursor(Cursor::Pointer)
        .role("tab")
        .checked(on)
        .label(title.clone())
        .on_press(move |s: &mut AppState| {
            s.proto.select_scene(&mut s.client, &id);
            s.ensure_valid_selection();
        })
        .children(number)
        .child(
            text(title)
                .font(theme.ui_font(live_name_size(w), 700.0))
                .color(ink)
                .truncate(),
        )
        .children((!ends[0]).then(|| line(el().absolute(w - 1.0, 0.0).size(1.0, h))))
        .children((!ends[1]).then(|| line(el().absolute(0.0, h - 1.0).size(w, 1.0))));

    if !on {
        return segment.hover_fill(set_alpha(theme.success(), 0.12));
    }

    let dark = argb(0xFF10151A);
    let shades = if theme.is_light() { [0.72, 0.72] } else { [0.36, 0.18] };
    let bar = mix(theme.success(), argb(0xFFFFFFFF), 0.2);
    segment
        .linear_gradient(
            std::f32::consts::PI,
            [
                (0.0, mix(dark, theme.success(), shades[0])),
                (1.0, mix(dark, theme.success(), shades[1])),
            ],
        )
        .child(el().absolute(0.0, 0.0).size(w, 3.0).fill(bar))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Page;
    use rune::{Env, Runtime};

    #[test]
    fn the_pads_stay_put_from_a_preset_with_stomps_and_scenes_to_one_with_none() {
        for size in [[1280.0, 820.0], [844.0, 390.0], [390.0, 844.0]] {
            let pad = |bare: bool| {
                let mut s = AppState::for_ui_tests();
                s.viewport = size;
                s.page = Page::Setlist;
                s.client.ext.setlists.banks = vec![SetlistBank {
                    id: "b1".into(),
                    slots: vec!["other".into(); 4],
                    ..Default::default()
                }];
                s.client.ext.setlists.active_setlist_id = "b1".into();
                let stomps = s.active_stomps().len();
                let preset = s.client.active_preset.as_mut().expect("the built-in preset");
                assert!(stomps > 0 && preset.scenes.len() > 1);

                if bare {
                    preset.scenes.truncate(1);
                    // Still in the chain, so its strip keeps its height: only the stomps go.
                    s.client.catalog.clear();

                    for node in &mut s.client.active_preset.as_mut().expect("as above").graph.nodes {
                        node.node_type = "unknown".into();
                    }

                    assert!(s.active_stomps().is_empty());
                }

                let mut rt = Runtime::new(s, crate::ui::shell::view, (size[0], size[1]), Env::new(true, 1.0));

                for frame in 0..4 {
                    rt.frame(f64::from(frame) / 60.0);
                }

                assert_eq!(rt.find("sl/no-stomps").is_some(), bare);
                assert_eq!(rt.find("sl/no-scenes").is_some(), bare);
                let widths = &rt.state.dynamic_widths;
                let rows = [widths["sl_rows_w"], widths["sl_rows_h"]];
                let pads = rt
                    .elements()
                    .into_iter()
                    .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("sl/pad/")));
                (rows, pads.map(|e| e.rect).collect::<Vec<_>>())
            };
            let (full, bare) = (pad(false), pad(true));
            assert!(!full.1.is_empty());
            assert_eq!(full, bare, "{size:?}");
        }
    }
}
