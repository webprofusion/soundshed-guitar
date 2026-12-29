//! What the Scale Guide is set with, one control at a time: its page lays them out in rows, and a
//! phone's bar and the panel under its guitar take them from here too.

use super::*;
use crate::model_ext::ScaleGuideState;
use crate::ui::page_bar::{BAR_H, Panel, panel_choices, panel_icon, panel_legend};

/// Scales, chords or arpeggios.
pub(super) fn set_guide_mode(s: &mut AppState, id: &str) {
    let sg = &mut s.client.ext.scale_guide;
    sg.mode = id.to_string();
    sg.progression_step = 0;
    sg.progression_anchor_step = 0;

    if matches!(id, "arpeggio" | "chord") && sg.position == 0 {
        sg.position = 1;
        sg.view_position = 1;
    }

    sg_commit(s);
}

/// Key (Root for a single chord): the 12 keys as one dropdown.
pub(super) fn key_dropdown(s: &AppState, theme: &Theme, w: f32) -> El {
    let sg = &s.client.ext.scale_guide;
    let single_chord = sg.mode != "scale" && sg.progression.is_empty();
    let keys = sg.keys.clone();
    let items = sg
        .keys
        .iter()
        .map(|k| DropdownItem::new(k.clone(), *k == sg.key))
        .collect();
    dropdown("sg/key", s, theme, &sg.key, Some(w), 32.0, items, move |s, i| {
        if let Some(k) = keys.get(i) {
            s.client.ext.scale_guide.key = k.clone();
            sg_commit(s);
        }
    })
    .help(tr(if single_chord { "common.root" } else { "common.key" }))
}

/// The scales by group.
pub(super) fn scale_dropdown(s: &AppState, theme: &Theme, w: f32) -> El {
    let sg = &s.client.ext.scale_guide;
    let scales: Vec<(String, String)> = sg.scales.clone();
    let cur_lbl = scales
        .iter()
        .find(|(id, _)| id == &sg.scale)
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| sg.scale.clone());
    // Which of `groups` a scale is in, by the engine's name for it.
    let scale_group = |name: &str| -> usize {
        let l = name.to_lowercase();

        if l.contains("arpeggio") {
            5
        } else if l.contains("pentatonic") || l.contains("blues") {
            1
        } else if l.contains("ionian")
            || l.contains("dorian")
            || l.contains("phrygian")
            || l.contains("lydian")
            || l.contains("mixolydian")
            || l.contains("aeolian")
            || l.contains("locrian")
        {
            2
        } else if l.contains("harmonic") || l.contains("melodic") {
            3
        } else if l == "major" || l == "natural minor" || l == "minor" {
            0
        } else {
            4
        }
    };
    let groups = [
        tr("jam.common"),
        tr("jam.pentatonicBlues"),
        tr("jam.modes"),
        tr("jam.harmonicMelodic"),
        tr("jam.otherScales"),
        tr("common.arpeggios"),
    ];
    let mut items: Vec<DropdownItem> = Vec::new();
    let mut idx_to_id: Vec<Option<String>> = Vec::new();

    for (i, g) in groups.into_iter().enumerate() {
        let members: Vec<&(String, String)> = scales.iter().filter(|(_, n)| scale_group(n) == i).collect();

        if members.is_empty() {
            continue;
        }

        items.push(DropdownItem::header(g));
        idx_to_id.push(None);

        for (id, n) in members {
            items.push(DropdownItem::new(n.clone(), id == &sg.scale));
            idx_to_id.push(Some(id.clone()));
        }
    }

    dropdown("sg/scale", s, theme, &cur_lbl, Some(w), 32.0, items, move |s, i| {
        if let Some(Some(id)) = idx_to_id.get(i) {
            s.client.ext.scale_guide.scale = id.clone();
            sg_commit(s);
        }
    })
    .help(tr("common.scale"))
}

/// The kinds of chord there are.
pub(super) fn chord_dropdown(s: &AppState, theme: &Theme, w: f32) -> El {
    let sg = &s.client.ext.scale_guide;
    let chords = sg.chords.clone();
    let shown = chords
        .iter()
        .find(|(id, _)| *id == sg.chord)
        .map_or_else(|| sg.chord.clone(), |(_, name)| name.clone());
    let items = chords
        .iter()
        .map(|(id, name)| DropdownItem::new(name.clone(), *id == sg.chord))
        .collect();
    dropdown("sg/chord", s, theme, &shown, Some(w), 32.0, items, move |s, i| {
        if let Some((id, _)) = chords.get(i) {
            s.client.ext.scale_guide.chord = id.clone();
            sg_commit(s);
        }
    })
    .help(tr("common.chord"))
}

const ARPEGGIO_STYLES: [&str; 3] = ["sweep", "two", "box"];

pub(super) fn arpeggio_style_names() -> [String; 3] {
    [
        tr("common.sweep").to_string(),
        "2 per string".to_string(),
        tr("common.box").to_string(),
    ]
}

pub(super) fn arpeggio_style(sg: &ScaleGuideState) -> Option<usize> {
    ARPEGGIO_STYLES.iter().position(|x| *x == sg.arpeggio_style)
}

pub(super) fn set_arpeggio_style(s: &mut AppState, index: usize) {
    if let Some(style) = ARPEGGIO_STYLES.get(index) {
        s.client.ext.scale_guide.arpeggio_style = style.to_string();
        sg_commit(s);
    }
}

/// How many strings an arpeggio may cross, and the one of those chosen; none for a box.
pub(super) fn arpeggio_strings(sg: &ScaleGuideState) -> Option<(Vec<i32>, Option<usize>)> {
    if sg.arpeggio_style == "box" || sg.arpeggio_string_choices.is_empty() {
        return None;
    }

    let shown = if sg.arpeggio_view_strings > 0 {
        sg.arpeggio_view_strings
    } else {
        sg.arpeggio_strings
    };
    let choices = sg.arpeggio_string_choices.clone();
    let at = choices.iter().position(|c| *c == shown);
    Some((choices, at))
}

pub(super) fn set_arpeggio_strings(s: &mut AppState, count: i32) {
    s.client.ext.scale_guide.arpeggio_strings = count;
    s.client.ext.scale_guide.arpeggio_view_strings = count;
    sg_commit(s);
}

/// All, and each position (shape for chords) the engine found, with its CAGED or start interval hint.
pub(super) fn position_names(sg: &ScaleGuideState) -> Vec<String> {
    let hint = |i: usize| sg.position_hints.get(i).filter(|h| !h.is_empty());
    let each = (0..sg.position_titles.len()).map(|i| match hint(i) {
        Some(h) => format!("{} {h}", i + 1),
        None => (i + 1).to_string(),
    });
    std::iter::once(tr("common.all").to_string()).chain(each).collect()
}

/// The one shown, by its place in [`position_names`].
pub(super) fn shown_position(sg: &ScaleGuideState) -> usize {
    sg.view_position.clamp(0, sg.position_titles.len() as i32) as usize
}

pub(super) fn set_position(s: &mut AppState, index: usize) {
    let sg = &mut s.client.ext.scale_guide;
    sg.progression_anchor_step = sg.progression_step;
    sg.position = index as i32;
    sg.view_position = index as i32;
    sg_commit(s);
}

/// What the dots can say, with the names of that.
pub(super) fn dot_labels(sg: &ScaleGuideState) -> (Vec<&'static str>, Vec<String>) {
    let mut all = vec![
        ("notes", tr("common.notes")),
        ("intervals", tr("common.intervals")),
        ("degrees", tr("common.degrees")),
    ];

    if sg.mode == "arpeggio" {
        all.extend([("order", tr("common.order")), ("fingers", tr("common.fingers"))]);
    }

    all.into_iter().map(|(id, name)| (id, name.to_string())).unzip()
}

pub(super) fn set_dots(s: &mut AppState, id: &str) {
    s.client.ext.scale_guide.dots_mode = id.to_string();
    s.proto.save_scale_guide_settings(&mut s.client);
}

/// One Play/Stop control, as the WebView's. Its label stays PLAY or STOP; what plays is said beside it.
pub(super) fn play_button(s: &AppState, theme: &Theme, ctrl_h: f32, labelled: bool) -> El {
    let sg = &s.client.ext.scale_guide;
    let name = if sg.play_busy() {
        tr_upper("common.stop")
    } else {
        tr("common.playCaps")
    };
    skinned_button(
        "sg/play",
        theme,
        &s.assets,
        if sg.play_busy() {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        },
        Some(if sg.play_busy() { "ui-stop" } else { "ui-play" }),
        labelled.then_some(name),
        (!labelled).then_some(ctrl_h),
        ctrl_h,
        10.0,
        !sg.play_busy() && sg.position == 0 && sg.progression_chords.is_empty(),
        |s| {
            if s.client.ext.scale_guide.play_busy() {
                s.client.ext.scale_guide.play_requested_at = None;
                s.proto.stop_scale_guide();
            } else {
                s.client.ext.scale_guide.play_requested_at = Some(std::time::Instant::now());
                s.proto.scale_guide_play(&s.client.ext.scale_guide);
            }
        },
    )
    .help(name)
}

/// Marks on the neck what is played.
pub(super) fn listen_button(s: &AppState, theme: &Theme, ctrl_h: f32, labelled: bool) -> El {
    let sg = &s.client.ext.scale_guide;
    skinned_button(
        "sg/listen",
        theme,
        &s.assets,
        if sg.listen_enabled {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        },
        Some("ui-tuner"),
        labelled.then_some(tr("jam.listen")),
        (!labelled).then_some(ctrl_h),
        ctrl_h,
        11.0,
        false,
        |s| {
            // AppState::sync_scale_guide_listen sends it, only while the guide is on screen.
            s.client.ext.scale_guide.listen_enabled = !s.client.ext.scale_guide.listen_enabled;
        },
    )
    .help(tr("jam.listen"))
}

pub(super) fn volume_slider(s: &AppState, theme: &Theme, w: f32) -> El {
    let sg = &s.client.ext.scale_guide;
    h_slider("sg/vol", theme, w, sg.play_volume as f32, 0.75, |s, n| {
        let vol = (n as f64).clamp(0.0, 1.0);
        s.client.ext.scale_guide.play_volume = vol;
        s.proto.scale_guide_set_volume(vol);
        s.proto.save_scale_guide_settings(&mut s.client);
    })
    .help(tr("common.playVolume"))
}

/// The guide's bar in a phone-sized window: what is on the neck, and playing it. The rest is behind
/// the guitar.
pub(super) fn phone_guide_bar(s: &AppState, theme: &Theme, single_chord: bool) -> El {
    let sg = &s.client.ext.scale_guide;
    let room = |menu: El, least: f32| menu.w(0.0).grow(1.0).min_w(least);
    let mut find = vec![key_dropdown(s, theme, 62.0)];

    if sg.mode == "scale" {
        find.push(room(scale_dropdown(s, theme, 160.0), 90.0));
    } else {
        find.push(room(progression_dropdown(s, theme), 70.0));

        if single_chord {
            find.push(room(chord_dropdown(s, theme, 120.0), 64.0));
        }
    }

    let names = position_names(sg);
    let shown = shown_position(sg);
    let what = tr(if sg.mode == "chord" {
        "common.shape"
    } else {
        "common.position"
    });
    // "All" alone would not say of what.
    let label = if shown == 0 {
        format!("{what}: {}", names[0])
    } else {
        match sg.position_hints.get(shown - 1).filter(|h| !h.is_empty()) {
            Some(hint) => format!("{what} {shown} · {hint}"),
            None => format!("{what} {shown}"),
        }
    };
    let items = names
        .iter()
        .enumerate()
        .map(|(i, name)| DropdownItem::new(name.clone(), i == shown))
        .collect();
    let position = dropdown("sg/pos", s, theme, &label, None, BAR_H, items, set_position).help(what);
    phone::jam_bar(s, theme, JamSection::ScaleGuide)
        .find(find)
        .find([position])
        .tail([
            play_button(s, theme, BAR_H, false),
            listen_button(s, theme, BAR_H, false),
            panel_icon(s, theme, Panel::Neck, "guitar", tr("jam.instrumentTuningCapoAndHand")),
        ])
        .build(s, theme)
}

/// What the dots say, how an arpeggio runs, the instrument and how loud Play is.
pub(crate) fn neck_panel(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let (dots, names) = dot_labels(sg);
    let picked = dots.iter().position(|d| *d == sg.dots_mode).or(Some(0));
    let mut panel = col().w_full().gap(10.0).child(panel_choices(
        s,
        theme,
        "sg/d",
        tr("common.dots"),
        &names,
        picked,
        move |s, i| set_dots(s, dots[i]),
    ));

    if sg.mode == "arpeggio" {
        panel = panel.child(panel_choices(
            s,
            theme,
            "sg/arp",
            tr("common.style"),
            &arpeggio_style_names(),
            arpeggio_style(sg),
            set_arpeggio_style,
        ));

        if let Some((choices, active)) = arpeggio_strings(sg) {
            let names: Vec<String> = choices.iter().map(i32::to_string).collect();
            panel = panel.child(panel_choices(
                s,
                theme,
                "sg/as",
                tr("common.strings"),
                &names,
                active,
                move |s, i| set_arpeggio_strings(s, choices[i]),
            ));
        }
    }

    let edit = (sg.mode != "scale")
        .then(|| edit_progression_button(s, theme, 30.0))
        .flatten();
    panel
        .children(edit.map(|b| row().child(b)))
        .child(panel_legend(theme, tr("common.playVolume")))
        .child(volume_slider(s, theme, 200.0))
        .children(setup_fields(s, theme, 290.0))
}
