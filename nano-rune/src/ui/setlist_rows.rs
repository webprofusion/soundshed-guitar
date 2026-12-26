//! Play → Setlist (`performancePads.ts`): the setlist and its controls in one line, its pads, a
//! stomp for each effect type in the chain, and the preset's scenes. The three rows share the
//! height there is, so nothing here ever scrolls.

use super::setlist::{add_bank_and_name_it, bank_name_input, pad_tile, rename_bank};
use crate::app_state::{AppState, ConfirmAction, StompPad};
use crate::i18n::{tr, tr_args, tr_text};
use crate::model_ext::{SetlistBank, last_filled_slot};
use crate::theme::{Theme, mix, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button, with_midi_learn};
use rune::{Color, Cursor, El, col, el, row, text};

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

/// How `count` stomps or scenes stand: in one row, or in two on a phone held upright.
struct LiveRow {
    cols: usize,
    lines: usize,
}

impl LiveRow {
    fn new(count: usize, width: f32) -> Option<Self> {
        let two = width <= 560.0 && count >= 7;
        (count > 0).then(|| Self {
            cols: if two { count.div_ceil(2).max(4) } else { count },
            lines: count.div_ceil(if two { count.div_ceil(2).max(4) } else { count }),
        })
    }

    /// Its share of the height, where a row of four pads has 1.7.
    fn weight(&self) -> f32 {
        if self.lines > 1 { 1.6 } else { 1.0 }
    }

    fn most(&self) -> f32 {
        if self.lines > 1 { 200.0 } else { 120.0 }
    }
}

/// The setlist's name, the setlists before and after it, and what can be done with it.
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
    let used = bank.map_or(0, |b| last_filled_slot(&b.slots));
    let shown = sl.pads_shown();
    let name = bank.map_or(tr("setlist.noSetlistSelected"), |b| b.name.as_str());

    let mut bar = vec![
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
            row()
                .min_w(0.0)
                .h(BAR_H)
                .px(4.0)
                .gap(8.0)
                .center_y()
                .child(text(name).font(theme.title_font(14.0)).color(theme.text()).truncate())
                // Only a count chosen below what the setlist holds hides any of its presets.
                .children((used > shown).then(|| {
                    text(tr_args(
                        "setlist.ofPathsVisible",
                        &[("count", &shown), ("total", &used)],
                    ))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_secondary())
                })),
            "setlist.bankSelect".to_string(),
            tr("setlist.setlistSelectBank").to_string(),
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
    ];

    if let Some(bank) = bank {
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

/// The page: the bar, with `controls` at its right end, over the rows.
pub(super) fn build_setlist_stage(s: &AppState, theme: &Theme, controls: Vec<El>) -> El {
    let gap = if s.is_wide() { 10.0 } else { 8.0 };
    // The name's own width, and the space after it.
    let bar = row()
        .w_full()
        .center_y()
        .gap(6.0)
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .center_y()
                .gap(6.0)
                .children(build_bar(s, theme)),
        )
        .children(controls);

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
    let live = || rows.iter().flatten();
    let room = height - live().count() as f32 * gap;
    let unit = room / (pads_weight + live().map(LiveRow::weight).sum::<f32>());
    let live_h = |row: &LiveRow| (unit * row.weight()).min(row.most()).max(1.0);
    let pads_h = room - live().map(live_h).sum::<f32>();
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

    if let Some(row) = &rows[0] {
        let h = live_h(row);
        let pad_h = (h - (row.lines - 1) as f32 * gap) / row.lines as f32;
        let pads = lay_out(stomps.len(), row.cols, gap, |i| stomp_tile(s, theme, &stomps[i], pad_h));
        stage = stage.child(pads.h(h).label(tr("setlist.stompPads")));
    }

    if let Some(row) = &rows[1] {
        let h = live_h(row);
        let pad_h = (h - (row.lines - 1) as f32 * gap) / row.lines as f32;
        let pads = lay_out(scene_count, row.cols, gap, |i| scene_tile(s, theme, i, pad_h));
        stage = stage.child(pads.h(h).label(tr("setlist.scenePads")));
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

fn live_tile(key: String, fill: Color, edge: Color, theme: &Theme) -> El {
    col()
        .key(key)
        .focusable(true)
        .center()
        .gap(3.0)
        .px(4.0)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(fill)
        .border(1.0, edge)
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
}

fn stomp_tile(s: &AppState, theme: &Theme, stomp: &StompPad, h: f32) -> El {
    let (fill, edge, ink, lamp) = if stomp.on {
        (
            lit_fill(theme, theme.accent(), [0.05, 0.28]),
            set_alpha(theme.accent(), 0.7),
            theme.text(),
            theme.accent(),
        )
    } else {
        (
            theme.card(),
            theme.border_medium(),
            theme.text_secondary(),
            set_alpha(theme.text_secondary(), 0.35),
        )
    };
    let nodes = s.client.active_preset.as_ref().map(|p| &p.graph.nodes);
    let effects: Vec<_> = nodes
        .into_iter()
        .flatten()
        .filter(|n| stomp.node_ids.contains(&n.id))
        .map(|n| s.client.node_display_name(n))
        .collect();
    let state = if stomp.on { tr("common.on2") } else { tr("common.off") };
    let icon = s.assets.presentation.icon_for("", stomp.id);
    let pressed = stomp.clone();
    let lamp = el().size(7.0, 7.0).radius(3.5).fill(lamp);
    let name = text(tr_text(stomp.name))
        .font(theme.ui_font(12.5, 700.0))
        .color(ink)
        .truncate();
    let tile = live_tile(format!("sl/stomp/{}", stomp.id), fill, edge, theme)
        .role("switch")
        .checked(stomp.on)
        .label(tr_text(stomp.name))
        .help(format!("{}: {state}", effects.join(", ")))
        .on_press(move |s: &mut AppState| s.press_stomp(&pressed));

    // Too short for the icon: the name beside the lamp.
    if h < 38.0 {
        return tile.child(row().min_w(0.0).gap(7.0).center_y().child(lamp).child(name));
    }

    tile.child(icon_el(&s.assets, &icon, 18.0, ink))
        .child(name)
        .child(row().absolute(0.0, 7.0).w_full().px(7.0).justify_end().child(lamp))
}

fn scene_tile(s: &AppState, theme: &Theme, index: usize, h: f32) -> El {
    let Some(scene) = s.client.active_preset.as_ref().and_then(|p| p.scenes.get(index)) else {
        return el();
    };
    let on = scene.id == s.client.active_scene_id;
    let (fill, edge, ink) = if on {
        (
            lit_fill(theme, theme.success(), [0.12, 0.4]),
            set_alpha(theme.success(), 0.72),
            theme.text(),
        )
    } else {
        (theme.card(), theme.border_medium(), theme.text_secondary())
    };
    let number = tr_args("common.scene", &[("index", &(index + 1))]);

    let title = match scene.title.trim() {
        "" => number.clone(),
        title => title.to_string(),
    };

    let id = scene.id.clone();
    live_tile(format!("sl/scene/{index}"), fill, edge, theme)
        .role("tab")
        .checked(on)
        .label(title.clone())
        .on_press(move |s: &mut AppState| {
            s.proto.select_scene(&mut s.client, &id);
            s.ensure_valid_selection();
        })
        .children((title != number && h >= 38.0).then(|| {
            text(number)
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_secondary())
        }))
        .child(text(title).font(theme.ui_font(12.5, 700.0)).color(ink).truncate())
}
