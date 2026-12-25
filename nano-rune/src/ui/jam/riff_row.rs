//! One riff in the Riff Library list: play, what the row's take is, and the riff's actions.

use super::riff_take::*;
use super::*;
use crate::app_state::DropdownMenu;
use crate::model_ext::{RiffItem, RiffTake};

/// The take a row shows, plays and edits: the one picked on it, or the preferred one.
fn shown_take<'a>(s: &AppState, r: &'a RiffItem) -> Option<&'a RiffTake> {
    s.client
        .ext
        .riffs
        .selected_takes
        .get(&r.id)
        .and_then(|id| r.takes.iter().find(|t| t.id == *id))
        .or_else(|| r.preferred_take())
}

/// "4 bars · 136 BPM · 4/4 · 14.2s"
fn metrics(take: Option<&RiffTake>) -> String {
    let Some(t) = take else {
        return tr("riffs.noTakes").to_string();
    };
    let bars = if t.bars > 0 {
        t.bars
    } else {
        crate::model_ext::riff_bars(t.duration_sec, t.tempo_bpm, t.time_sig_num, t.time_sig_den)
    };
    [
        riff_bars_label(bars),
        tr_args("common.bpm", &[("tempo", &format!("{:.0}", t.tempo_bpm))]),
        format!("{}/{}", t.time_sig_num, t.time_sig_den),
        riff_duration(t.duration_sec),
    ]
    .join(" · ")
}

fn badge(theme: &Theme, label: &str, on: bool) -> El {
    let ink = if on { theme.accent() } else { theme.text_secondary() };
    row()
        .px(7.0)
        .py(1.0)
        .radius(8.0)
        .fill(if on {
            set_alpha(theme.accent(), 0.12)
        } else {
            set_alpha(theme.text(), 0.07)
        })
        .border(
            1.0,
            if on {
                set_alpha(theme.accent(), 0.45)
            } else {
                theme.border()
            },
        )
        .child(
            text(label)
                .font(theme.ui_font(10.0, 600.0))
                .color(ink)
                .max_w(180.0)
                .truncate(),
        )
}

fn toggle_tag(s: &mut AppState, tag: &str) {
    match s
        .jam_riff_selected_tags
        .iter()
        .find(|x| x.eq_ignore_ascii_case(tag))
        .cloned()
    {
        Some(on) => s.jam_riff_selected_tags.remove(&on),
        None => s.jam_riff_selected_tags.insert(tag.to_string()),
    };
}

fn tag_chip(s: &AppState, theme: &Theme, key: String, tag: &str, category: bool) -> El {
    let label = tag.trim().to_string();
    let on = s.jam_riff_selected_tags.iter().any(|x| x.eq_ignore_ascii_case(&label));
    let tip = if on {
        tr_args("riffs.removeTagFilter", &[("label", &label)])
    } else {
        tr_args("common.filterBy", &[("tag", &label)])
    };
    text(label.as_str())
        .font(theme.ui_font(10.0, if category { 600.0 } else { 400.0 }))
        .color(if on { theme.on_accent() } else { theme.text_secondary() })
        .key(key)
        .role("button")
        .focusable(true)
        .px(8.0)
        .py(2.0)
        .radius(9.0)
        .fill(if on {
            theme.accent()
        } else {
            set_alpha(theme.text(), 0.07)
        })
        .hover_fill(if on { theme.accent() } else { theme.accent_tint() })
        .cursor(Cursor::Pointer)
        .help(tip)
        .on_press(move |s: &mut AppState| toggle_tag(s, &label))
}

fn ask_delete(s: &mut AppState, id: &str, title: &str) {
    s.ask_confirm(
        tr("common.deleteRiff"),
        tr_args("common.deleteThisCannotBeUndone", &[("riffTitle", &title)]),
        tr("common.delete"),
        ConfirmAction::DeleteRiff(id.to_string()),
    );
}

fn export_saved_take(s: &mut AppState, take: &str, mode: &str) {
    s.proto.send(
        "exportRiffTake",
        export_payload(take, mode, None, s.jam_riff_export_rate),
    );
}

/// The row's right-click menu: its actions, and the exports without opening the editor.
fn open_row_menu(s: &mut AppState, x: f32, y: f32, riff_id: String, take_id: String, title: String) {
    let looper = s.looper_available();
    let mut items = Vec::new();
    let mut picks: Vec<u8> = Vec::new();
    let mut add = |label: &'static str, pick: u8| {
        items.push(DropdownItem::new(tr(label), false));
        picks.push(pick);
    };

    if !take_id.is_empty() {
        if looper {
            add("riffs.addToLooper", 0);
        }

        add("jam.exportRenderedWav", 1);
        add("jam.exportDiWav", 2);
    }

    add("riffs.editRiff", 3);
    add("common.deleteRiff", 4);
    s.dropdown = Some(DropdownMenu {
        key: format!("riff/menu/{riff_id}"),
        anchor: [x, y, 180.0, 0.0],
        highlighted: DropdownMenu::initial_highlight(&items),
        items,
        on_pick: std::rc::Rc::new(move |s: &mut AppState, i: usize| match picks.get(i) {
            Some(0) => add_to_looper(s, &take_id),
            Some(1) => export_saved_take(s, &take_id, "rendered"),
            Some(2) => export_saved_take(s, &take_id, "di"),
            Some(3) => s.open_riff_editor(&riff_id, &take_id),
            Some(4) => ask_delete(s, &riff_id, &title),
            _ => {}
        }),
    });
}

fn add_to_looper(s: &mut AppState, take_id: &str) {
    s.proto.send("addRiffAsLooperLayer", json!({ "takeId": take_id }));
    s.client.set_toast(tr("jam.sentRiffToLooper"));
}

fn toggle_play(s: &mut AppState, take_id: &str) {
    let riffs = &mut s.client.ext.riffs;

    if riffs.playing_take_id == take_id {
        riffs.playing_take_id.clear();
        s.proto.stop_demo_audio();
        return;
    }

    riffs.playing_take_id = take_id.to_string();
    s.proto.send(
        "previewRiffTake",
        json!({ "takeId": take_id, "useRiffPreset": riffs.use_preset_on_playback }),
    );
}

pub(super) fn riff_row(s: &AppState, theme: &Theme, r: &RiffItem) -> El {
    let take = shown_take(s, r);
    let take_id = take.map(|t| t.id.clone()).unwrap_or_default();
    let playing = !take_id.is_empty() && s.client.ext.riffs.playing_take_id == take_id;
    let play_ink = if playing { theme.accent() } else { theme.text() };
    let play_id = take_id.clone();
    let mut play = el()
        .key(format!("riff/play/{}", r.id))
        .role("button")
        .focusable(true)
        .size(34.0, 34.0)
        .center()
        .radius(17.0)
        .fill(if playing {
            set_alpha(theme.accent(), 0.2)
        } else {
            theme.input()
        })
        .border(1.0, if playing { theme.accent() } else { theme.border_medium() })
        .hover_border(theme.accent())
        .child(icon_el(
            &s.assets,
            if playing { "ui-stop" } else { "ui-play" },
            14.0,
            play_ink,
        ))
        .help(tr(if playing {
            "common.stopPreview"
        } else {
            "common.preview"
        }));
    play = if take_id.is_empty() {
        play.opacity(0.4).disabled(true)
    } else {
        play.cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| toggle_play(s, &play_id))
    };

    let mut top = row().w_full().gap(6.0).center_y().flex_wrap().child(
        text(r.title.as_str())
            .font(theme.ui_font(13.0, 600.0))
            .color(theme.text())
            .truncate(),
    );

    if r.takes.len() > 1 {
        top = top.child(badge(
            theme,
            &tr_args("riffs.takes", &[("count", &r.takes.len())]),
            false,
        ));
    }

    if r.used {
        let label = if r.song_title.trim().is_empty() {
            tr("common.used").to_string()
        } else {
            tr_args("riffs.used", &[("usedSongTitle", &r.song_title.trim())])
        };
        top = top.child(badge(theme, &label, true));
    }

    if let Some(t) = take.filter(|t| !t.preset_name.trim().is_empty()) {
        top = top.child(badge(theme, t.preset_name.trim(), false));
    }

    let mut body = col().w(0.0).grow(1.0).min_w(0.0).gap(3.0).child(top).child(
        text(metrics(take))
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.text_secondary()),
    );
    let categories = r.categories.iter().filter(|c| !c.trim().is_empty());
    let tags = r.tags.iter().filter(|t| !t.trim().is_empty());
    let mut chips: Vec<El> = categories
        .enumerate()
        .map(|(i, c)| tag_chip(s, theme, format!("riff/cat/{}/{i}", r.id), c, true))
        .collect();
    chips.extend(
        tags.enumerate()
            .map(|(i, t)| tag_chip(s, theme, format!("riff/tag/{}/{i}", r.id), t, false)),
    );

    if !r.notes.trim().is_empty() {
        chips.push(
            text(r.notes.trim())
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted())
                .max_w(260.0)
                .truncate()
                .help(r.notes.trim()),
        );
    }

    if !chips.is_empty() {
        body = body.child(row().w_full().pt(2.0).gap(5.0).center_y().flex_wrap().children(chips));
    }

    if r.takes.len() > 1 {
        body = body.child(take_picker(s, theme, r, &take_id));
    }

    let (menu_riff, menu_take, menu_title) = (r.id.clone(), take_id.clone(), r.title.clone());
    row()
        .key(format!("riff/row/{}", r.id))
        .w_full()
        .px(12.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .fill(theme.card())
        .border(
            1.0,
            if playing {
                set_alpha(theme.accent(), 0.6)
            } else {
                theme.border()
            },
        )
        .on_secondary_press(move |s: &mut AppState, p, _tx| {
            open_row_menu(s, p.x, p.y, menu_riff.clone(), menu_take.clone(), menu_title.clone());
        })
        .child(play)
        .child(body)
        .child(row_actions(s, theme, r, take_id))
}

/// Which take the row stands for, when a riff has several.
fn take_picker(s: &AppState, theme: &Theme, r: &RiffItem, shown: &str) -> El {
    let mut chips = row().gap(4.0).flex_wrap();

    for (i, t) in r.takes.iter().enumerate() {
        let (riff_id, take_id) = (r.id.clone(), t.id.clone());
        chips = chips.child(skinned_button(
            &format!("riff/tk/{}/{i}", r.id),
            theme,
            &s.assets,
            if t.id == shown {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(&tr_args("jam.take", &[("value", &(i + 1))])),
            None,
            20.0,
            9.0,
            false,
            move |s| {
                s.client
                    .ext
                    .riffs
                    .selected_takes
                    .insert(riff_id.clone(), take_id.clone());
            },
        ));
    }

    chips
}

fn row_actions(s: &AppState, theme: &Theme, r: &RiffItem, take_id: String) -> El {
    let (fav, used) = (r.favorite, r.used);
    let act = |name: &str, icon: &str, on: bool, tip: &'static str| {
        let ink = if on { theme.accent() } else { theme.text_secondary() };
        el().key(format!("riff/{name}/{}", r.id))
            .role("button")
            .focusable(true)
            .label(tr(tip))
            .size(30.0, 30.0)
            .center()
            .radius(6.0)
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Pointer)
            .child(icon_el(&s.assets, icon, 14.0, ink))
            .help(tr(tip))
    };
    let (id_fav, id_used, id_edit, id_del) = (r.id.clone(), r.id.clone(), r.id.clone(), r.id.clone());
    let song = r.song_title.clone();
    let title = r.title.clone();
    let mut actions = row()
        .gap(4.0)
        .center_y()
        .child(
            act(
                "fav",
                if fav { "ui-heart-filled" } else { "ui-heart" },
                fav,
                if fav {
                    "riffs.removeFromFavouritesAlsoRemoves"
                } else {
                    "riffs.addToFavouritesAlsoMakes"
                },
            )
            .on_press(move |s: &mut AppState| {
                s.proto
                    .send("setRiffFavorite", json!({ "riffId": id_fav, "favorite": !fav }));
            }),
        )
        .child(
            act(
                "used",
                "ui-check-circle",
                used,
                if used {
                    "riffs.markAsUnused"
                } else {
                    "common.markAsUsed"
                },
            )
            .on_press(move |s: &mut AppState| {
                s.proto.send(
                    "markRiffUsed",
                    json!({ "riffId": id_used, "used": !used, "songTitle": song }),
                );
            }),
        );

    if s.looper_available() && !take_id.is_empty() {
        let id = take_id.clone();
        actions = actions.child(
            act("loop", "ui-loop", false, "riffs.addToLooper").on_press(move |s: &mut AppState| add_to_looper(s, &id)),
        );
    }

    actions
        .child(
            act("edit", "ui-edit", false, "riffs.editRiff")
                .on_press(move |s: &mut AppState| s.open_riff_editor(&id_edit, &take_id)),
        )
        .child(
            act("del", "ui-trash", false, "common.deleteRiff")
                .on_press(move |s: &mut AppState| ask_delete(s, &id_del, &title)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_reads_the_takes_own_numbers() {
        let take = RiffTake {
            tempo_bpm: 92.0,
            time_sig_num: 6,
            time_sig_den: 8,
            duration_sec: 21.52,
            bars: 11,
            ..Default::default()
        };
        assert_eq!(metrics(Some(&take)), "11 bars · 92 BPM · 6/8 · 21.5s");
        assert_eq!(metrics(None), tr("riffs.noTakes"));
    }
}
