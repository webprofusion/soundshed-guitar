//! The keys around the preset's name, on every size of window: previous and next, New, Save, and
//! "..." with everything else that can be done to a preset.
use super::*;

/// Steps to the preset before or after this one.
pub(super) fn step_key(s: &AppState, theme: &Theme, key: &str, step: i32, size: f32) -> El {
    let (icon, name, command) = if step < 0 {
        ("ui-prev", tr("common.previousPreset"), "preset.previous")
    } else {
        ("ui-next", tr("common.nextPreset"), "preset.next")
    };
    let button = skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Soft,
        Some(icon),
        None,
        Some(size),
        size,
        if size > 30.0 { 20.0 } else { 16.0 },
        false,
        move |s| s.request_preset_action(PendingPresetAction::StepPreset(step)),
    )
    .help(name);
    with_midi_learn(button, command.to_string(), name.to_string())
}

/// New, which opens a small menu: an empty preset, or a basic chain. `word`: as `save_key`'s.
pub(super) fn new_key(s: &AppState, theme: &Theme, key: &str, word: bool, h: f32) -> El {
    let look = TbLook::Tool(s.new_preset_menu_open);
    let label = word.then(|| tr_upper("common.new"));
    let button = tb_btn(key, s, theme, "ui-new", label, h, look, false, |s| {
        let open = !s.new_preset_menu_open;
        s.close_all_popovers();
        s.new_preset_menu_open = open;
    })
    .help(tr("presets.chooseANewPresetConfiguration"));
    record_anchor(button, "anchor/tb-new")
}

/// Save, lit while there are changes to keep. `word`: with its name beside the icon.
pub(super) fn save_key(s: &AppState, theme: &Theme, key: &str, word: bool, h: f32) -> El {
    let look = if s.save_wanted() {
        TbLook::Unsaved
    } else {
        TbLook::Tool(false)
    };
    let label = word.then(|| tr_upper("common.save"));
    tb_btn(key, s, theme, "ui-save", label, h, look, !s.can_save_preset(), |s| {
        s.save_active_preset()
    })
    .help(s.save_hint())
    .help_keys(["Ctrl", "S"])
}

pub(super) fn more_key(s: &AppState, theme: &Theme, key: &str, h: f32) -> El {
    let look = TbLook::Tool(s.preset_extra_menu_open);
    let button = tb_btn(key, s, theme, "ui-more", None, h, look, false, |s| {
        let open = !s.preset_extra_menu_open;
        s.close_all_popovers();
        s.preset_extra_menu_open = open;
    })
    .help(tr("presets.presetOptions"));
    record_anchor(button, "anchor/tb-more")
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum TbLook {
    /// The theme's tool key where it draws one, else flat until hover (tinted while its menu is open).
    Tool(bool),
    Unsaved,
}

/// A key of the preset bar, `h` tall: an icon and, given a label, its word.
#[allow(clippy::too_many_arguments)]
fn tb_btn(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: &str,
    label: Option<&str>,
    h: f32,
    look: TbLook,
    disabled: bool,
    on_click: impl Fn(&mut AppState) + 'static,
) -> El {
    let skin_key = match look {
        TbLook::Tool(true) if theme.skin.keys.on.drawn => Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on)),
        TbLook::Tool(_) if theme.skin.keys.tool.drawn => Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool)),
        _ => None,
    };

    let ink = match (look, skin_key) {
        (TbLook::Unsaved, _) => theme.preset_unsaved_ink(),
        (_, Some((ks, _))) if visible(ks.ink) => argb(ks.ink),
        _ => theme.text(),
    };

    let mut b = row().key(key).role("button").h(h).gap(6.0).center();

    b = if label.is_some() {
        b.px(12.0)
    } else {
        b.w(if h >= 30.0 { h + 2.0 } else { h })
    };

    if let Some((ks, bd)) = skin_key {
        let r = ks.box_.radius.min(14.0);
        b = apply_control_box(b, &ks.box_, Some(r));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            b = b.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(r)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                b = b.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in backdrop_layers(bd, r, |rel| s.assets.image(rel)) {
            b = b.child(layer);
        }

        b = b.hover_fill(set_alpha(theme.text(), 0.12));
    } else {
        b = b.radius(8.0);
        b = match look {
            TbLook::Tool(open) => b
                .fill(if open {
                    set_alpha(theme.text(), 0.12)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(set_alpha(theme.text(), if open { 0.16 } else { 0.12 })),
            TbLook::Unsaved => b
                .fill(set_alpha(theme.preset_unsaved_border(), 0.18))
                .border(1.0, set_alpha(theme.preset_unsaved_border(), 0.38))
                .hover_fill(set_alpha(theme.preset_unsaved_border(), 0.28)),
        };
    }

    b = b.child(icon_el(&s.assets, icon, if h >= 30.0 { 15.0 } else { 13.0 }, ink));

    if let Some(word) = label {
        let size = if h >= 30.0 { 12.0 } else { 11.0 };
        b = b.child(
            text(word)
                .font(theme.ui_font(size, 700.0).tracking(0.06 * size))
                .color(ink),
        );
    }

    if disabled {
        b.opacity(0.35).disabled(true).focusable(false)
    } else {
        b.focusable(true).cursor(Cursor::Pointer).on_press(on_click)
    }
}
