//! What opens under a row with ℹ, and the Details of a pack (`resourceBrowser/libraryDetails.ts`,
//! `resourceBrowser/tone3000Card.ts`).

use rune::{Cursor, El, SurfaceFit, col, el, row, text};
use serde_json::json;

use super::chrome::{Ink, icon_button, link};
use super::row::{LibRow, RowStatus, kind_name, type_label};
use super::row_view::tag_pill;
use super::{Surface, actions, identify, list, list_mut};
use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model_ext::ResourceUse;
use crate::theme::{Theme, set_alpha};
use crate::ui::resource_rows::format_size_bytes;
use crate::ui::widgets::{ButtonLook, skinned_button};

/// Shown in the table above, so left out of "All metadata".
const CURATED: [&str; 11] = [
    "gearMake",
    "gearModel",
    "toneType",
    "architectureVersion",
    "architecture_version",
    "architecture",
    "sampleRate",
    "modelDate",
    "authorUsername",
    "creatorName",
    "modeledBy",
];

fn metadata_label(key: &str) -> String {
    let known = match key {
        "provider" => tr("library.provider"),
        "sourceUrl" => tr("common.source"),
        "namFileVersion" => tr("library.namFileVersion"),
        "namName" => tr("library.modelName"),
        "gear_type" => tr("library.gearType"),
        "inputLevelDbu" => tr("library.inputLevelDbu"),
        "outputLevelDbu" => tr("library.outputLevelDbu"),
        "trainingFinalLoss" => tr("library.trainingFinalLoss"),
        "archive" => tr("library.packArchive"),
        "factoryArchiveKey" => tr("common.pack"),
        "factoryArchiveHash" => tr("library.packHash"),
        "originalId" => tr("library.sourceId"),
        "sourceFileName" => tr("library.sourceFile"),
        "contentHash" => tr("library.contentHash"),
        "tone3000MatchedBy" => tr("library.tone3000Match"),
        _ => "",
    };

    if !known.is_empty() {
        return known.to_string();
    }

    let mut out = String::new();

    for c in key.chars() {
        if c == '_' {
            out.push(' ');
        } else {
            if c.is_ascii_uppercase() {
                out.push(' ');
            }

            out.push(c);
        }
    }

    out.trim().to_string()
}

fn metadata_value(key: &str, value: &str) -> String {
    match key {
        "contentHash" => match value.rsplit_once(':') {
            Some((prefix, hash)) if hash.len() > 12 && hash.is_ascii() => format!("{prefix}:{}…", &hash[..12]),
            _ => value.to_string(),
        },
        "tone3000MatchedBy" if value == "contentHash" => tr("library.foundByContentHash").to_string(),
        _ => value.to_string(),
    }
}

fn use_label(kind: &str) -> &str {
    match kind {
        "blend" => tr("common.blend"),
        "composite" => tr("common.composite3"),
        "effectPreset" => tr("library.effectPreset"),
        "customEffect" => tr("library.customEffect"),
        "globalChain" => tr("library.globalChain"),
        "preset" | "" => tr("common.preset"),
        other => other,
    }
}

/// What uses a row's entry, as the library says.
fn uses_of(s: &AppState, r: &LibRow) -> Vec<ResourceUse> {
    if r.library_id.is_empty() {
        return Vec::new();
    }

    s.client
        .find_library_resource(&r.resource_type, &r.library_id)
        .map(|e| e.used_by.to_vec())
        .unwrap_or_default()
}

pub(super) struct Style<'a> {
    pub theme: &'a Theme,
    pub ink: Ink,
}

impl Style<'_> {
    pub fn value(&self, t: &str) -> El {
        text(t)
            .font(self.theme.ui_font(11.0, 400.0))
            .color(self.ink.text)
            .wrap()
            .grow(1.0)
            .w(0.0)
            .min_w(0.0)
    }

    pub fn line(&self, label: &str, value: El) -> El {
        row()
            .w_full()
            .gap(10.0)
            .py(2.0)
            .items_start()
            .child(
                el().w(104.0).child(
                    text(label)
                        .font(self.theme.ui_font(11.0, 500.0))
                        .color(self.ink.muted)
                        .wrap(),
                ),
            )
            .child(value)
    }
}

pub fn build(s: &AppState, theme: &Theme, on: Surface, r: &LibRow) -> El {
    let ink = Ink::on(theme, on);
    let st = Style { theme, ink };
    let l = list(s, on);
    let uses = uses_of(s, r);
    let tabs = on == Surface::Page && !uses.is_empty();
    let used_open = tabs && l.used_by_tab;
    let mut body = col().w_full().gap(8.0);

    if tabs {
        body = body.child(tab_pair(
            theme,
            ink,
            on,
            &r.key,
            tr("common.details"),
            &tr_args("library.usedBy", &[("usageCount", &uses.len())]),
            used_open,
            move |s, second| list_mut(s, on).used_by_tab = second,
        ));
    }

    body = if used_open {
        body.child(build_uses(s, theme, ink, on, r, &uses))
    } else {
        body.children(build_card(s, theme, ink, on, r, false))
            .children((!r.description.is_empty()).then(|| st.value(&r.description).w_full()))
            .child(build_table(s, &st, on, r, uses.len()))
            .children(build_actions(s, theme, on, r))
            .children(build_all(s, &st, on, r))
    };
    panel(theme, ink, format!("{}/details/{}", on.prefix(), r.key), body)
}

pub(super) fn panel(theme: &Theme, ink: Ink, key: String, body: El) -> El {
    el().key(key).w_full().pl(14.0).pr(6.0).pt(4.0).pb(8.0).child(
        el().w_full()
            .padding(12.0)
            .radius(6.0)
            .fill(set_alpha(ink.text, 0.04))
            .border(1.0, set_alpha(theme.accent(), 0.25))
            .child(body),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tab_pair(
    theme: &Theme,
    ink: Ink,
    on: Surface,
    key: &str,
    first: &str,
    second: &str,
    second_open: bool,
    pick: impl Fn(&mut AppState, bool) + Clone + 'static,
) -> El {
    let tab = |label: &str, is_second: bool| {
        let open = is_second == second_open;
        let pick = pick.clone();
        el().key(format!("{}/dtab/{}/{key}", on.prefix(), usize::from(is_second)))
            .role("tab")
            .focusable(true)
            .h(24.0)
            .px(9.0)
            .center()
            .radius(5.0)
            .fill(if open {
                theme.accent_tint()
            } else {
                rune::Color::TRANSPARENT
            })
            .hover_fill(ink.hover())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| pick(s, is_second))
            .child(text(label).font(theme.ui_font(11.0, 600.0)).color(if open {
                theme.accent()
            } else {
                ink.secondary
            }))
    };
    row()
        .w_full()
        .gap(4.0)
        .child(tab(first, false))
        .child(tab(second, true))
}

fn build_uses(s: &AppState, theme: &Theme, ink: Ink, on: Surface, r: &LibRow, uses: &[ResourceUse]) -> El {
    let mut out = col().w_full().gap(3.0);

    for (i, u) in uses.iter().enumerate() {
        let plays = u.kind == "preset" && !u.id.is_empty();
        let edits =
            plays || (matches!(u.kind.as_str(), "composite" | "blend") && !u.id.is_empty()) || u.kind == "globalChain";
        let key = |name: &str| format!("{}/use-{name}/{i}/{}", on.prefix(), r.key);
        let name_arg = [("name", &u.name as &dyn std::fmt::Display)];
        let (by_name, by_play, by_edit) = (u.clone(), u.clone(), u.clone());
        let name = if edits {
            let help = if plays {
                tr_args("library.loadAndListenTo", &name_arg)
            } else {
                tr_args("library.edit", &name_arg)
            };
            link(theme, &key("name"), &u.name, 11.5, &help, move |s| {
                actions::open_use(s, &by_name, !plays)
            })
        } else {
            text(&u.name).font(theme.ui_font(11.5, 500.0)).color(ink.text)
        };
        let active = plays && u.id == s.client.active_preset_id;
        let mut line = row()
            .w_full()
            .min_h(28.0)
            .gap(8.0)
            .center_y()
            .child(
                el().w(92.0).child(
                    text(use_label(&u.kind))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(ink.muted),
                ),
            )
            .child(
                row()
                    .grow(1.0)
                    .w(0.0)
                    .min_w(0.0)
                    .gap(6.0)
                    .center_y()
                    .child(name)
                    .children(active.then(|| {
                        text(tr("common.active"))
                            .font(theme.ui_font(11.0, 700.0))
                            .color(theme.accent())
                    })),
            );

        if plays {
            line = line.child(icon_button(
                s,
                &key("play"),
                "ui-play",
                11.0,
                ink.secondary,
                ink.hover(),
                &tr_args("library.listenTo", &name_arg),
                move |s| actions::open_use(s, &by_play, false),
            ));
        }

        if edits {
            let help = if plays {
                tr_args("library.loadAndEdit", &name_arg)
            } else {
                tr_args("library.edit", &name_arg)
            };
            line = line.child(
                skinned_button(
                    &key("edit"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.edit")),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| actions::open_use(s, &by_edit, true),
                )
                .help(help),
            );
        }

        out = out.child(line);
    }

    out
}

fn path_group(s: &AppState, st: &Style, key: &str, path: &str, copies: bool) -> El {
    let (to_copy, to_show) = (path.to_string(), path.to_string());
    let small = |key: String, icon: &str, help: &str| (key, icon.to_string(), help.to_string());
    let button = |(key, icon, help): (String, String, String), act: Box<dyn Fn(&mut AppState)>| {
        icon_button(s, &key, &icon, 11.0, st.ink.secondary, st.ink.hover(), &help, act).size(24.0, 24.0)
    };
    row()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(3.0)
        .center_y()
        .flex_wrap()
        .child(
            text(path.rsplit(['/', '\\']).next().unwrap_or(path))
                .font(st.theme.ui_font(11.0, 400.0))
                .color(st.ink.text)
                .help(path)
                .max_w_frac(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(button(
            small(format!("{key}/show"), "ui-folder", tr("library.showInFolder")),
            Box::new(move |s| actions::reveal(s, &to_show)),
        ))
        .children(copies.then(|| {
            button(
                small(format!("{key}/copy"), "ui-copy", tr("library.copyPath")),
                Box::new(move |s| actions::copy_path(s, &to_copy)),
            )
        }))
}

fn build_table(s: &AppState, st: &Style, on: Surface, r: &LibRow, uses: usize) -> El {
    let (theme, prefix) = (st.theme, on.prefix());
    let mut out = col().w_full();
    let kind = [type_label(&r.resource_type).to_string(), kind_name(&r.category)]
        .into_iter()
        .filter(|k| !k.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    out = out.child(st.line(tr("common.kind"), st.value(&kind)));

    if !r.file_path.is_empty() {
        let mut group = path_group(s, st, &format!("{prefix}/path/{}", r.key), &r.file_path, true);

        // The app looks after its own copies; only a file of the user's can be pointed elsewhere.
        if r.origin_is_library && r.in_app_data == Some(false) {
            let (kind, id) = (r.resource_type.clone(), r.library_id.clone());
            let lost = r.status == RowStatus::NotFound;
            group = group.child(
                skinned_button(
                    &format!("{prefix}/locate/{}", r.key),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(if lost {
                        tr("library.locateFile")
                    } else {
                        tr("library.changePath")
                    }),
                    None,
                    24.0,
                    11.0,
                    false,
                    move |s| {
                        s.proto.send(
                            "browseLibraryResourcePath",
                            json!({ "resourceType": kind, "resourceId": id }),
                        )
                    },
                )
                .help(if lost {
                    tr("library.findTheFileThisEntry")
                } else {
                    tr("library.pointThisEntryToA")
                }),
            );
        }

        out = out.child(st.line(tr("common.file2"), group));
    }

    if r.size_bytes > 0 {
        let stored = if r.in_app_data == Some(true) {
            " (stored by the app)"
        } else {
            ""
        };
        out = out.child(st.line(
            tr("common.size"),
            st.value(&format!("{}{stored}", format_size_bytes(r.size_bytes))),
        ));
    }

    if uses > 0 {
        let value = if on == Surface::Page {
            link(
                theme,
                &format!("{prefix}/uses/{}", r.key),
                &tr_args("library.viewItems", &[("count", &uses)]),
                11.0,
                "",
                move |s| list_mut(s, on).used_by_tab = true,
            )
        } else {
            let names: Vec<String> = uses_of(s, r).into_iter().map(|u| u.name).collect();
            st.value(&names.join(", "))
        };
        out = out.child(st.line(tr("library.usedBy2"), value));
    }

    if !r.other_locations.is_empty() {
        let places = r
            .other_locations
            .iter()
            .enumerate()
            .map(|(i, p)| {
                row()
                    .w_full()
                    .child(path_group(s, st, &format!("{prefix}/copy/{i}/{}", r.key), p, false))
            })
            .collect::<Vec<_>>();
        out = out.child(st.line(
            tr("library.otherCopies"),
            col().grow(1.0).w(0.0).min_w(0.0).gap(2.0).children(places),
        ));
    }

    if !r.tags.is_empty() {
        let pills = r
            .tags
            .iter()
            .map(|t| tag_pill(s, theme, on, format!("{prefix}/dtag/{}/{t}", r.key), t))
            .collect::<Vec<_>>();
        out = out.child(st.line(
            tr("common.tags"),
            row().grow(1.0).w(0.0).min_w(0.0).gap(5.0).flex_wrap().children(pills),
        ));
    }

    let sample_rate = r.meta("sampleRate");
    let rate = if sample_rate.is_empty() {
        String::new()
    } else {
        tr_args("common.hz", &[("value", &sample_rate)])
    };

    for (label, value) in [
        (tr("common.creator"), r.creator.as_str()),
        (tr("common.gear"), r.gear.as_str()),
        (tr("library.toneType2"), r.tone_type.as_str()),
        (tr("common.architecture"), r.architecture.as_str()),
        (tr("library.sampleRate"), rate.as_str()),
        (tr("library.date"), r.meta("modelDate")),
    ] {
        if !value.is_empty() {
            out = out.child(st.line(label, st.value(value)));
        }
    }

    out
}

fn build_actions(s: &AppState, theme: &Theme, on: Surface, r: &LibRow) -> Option<El> {
    if !s.client.ext.feature_enabled("onlineTones") {
        return None;
    }

    let prefix = on.prefix();
    let tone = actions::tone_of(r);
    let look_up = identify::can_look_up(r);
    let button = |key: String, label: &str, off: bool, help: &str, act: Box<dyn Fn(&mut AppState)>| {
        skinned_button(
            &key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(label),
            None,
            26.0,
            11.0,
            off,
            act,
        )
        .help(help)
    };
    let mut out = row().w_full().gap(8.0).flex_wrap();

    if let Some(tone) = tone.clone() {
        out = out.child(button(
            format!("{prefix}/open-t3k/{}", r.key),
            tr("library.openOnTone3000"),
            false,
            tr("library.openThisToneOnThe"),
            Box::new(move |s| actions::open_tone(s, tone.clone())),
        ));
    }

    if look_up {
        let running = s.lib_ui.identify.is_running();
        let held = r.clone();
        let label = if running {
            tr("common.identifying")
        } else if tone.is_some() {
            tr("library.lookUpOnTone3000")
        } else {
            tr("library.identifyOnTone3000")
        };
        let what = if r.resource_type == "ir" { "samples" } else { "weights" };
        out = out.child(button(
            format!("{prefix}/identify/{}", r.key),
            label,
            running,
            &tr_args("library.findTheTone3000ModelWith", &[("isIr", &what)]),
            Box::new(move |s| identify::start(s, vec![held.clone()], false)),
        ));
    }

    (tone.is_some() || look_up).then_some(out)
}

/// The id and every value the table does not show, behind a line that opens them.
fn build_all(s: &AppState, st: &Style, on: Surface, r: &LibRow) -> Option<El> {
    let has_card = !r.meta("toneId").is_empty();
    let mut lines: Vec<(String, String)> = Vec::new();

    if r.origin_is_library {
        lines.push((tr("library.id").to_string(), r.library_id.clone()));
    }

    for (k, v) in r.metadata.iter() {
        if !v.is_empty() && !CURATED.contains(&k.as_str()) && !(has_card && k == "imageUrl") {
            lines.push((metadata_label(k), metadata_value(k, v)));
        }
    }

    if lines.is_empty() {
        return None;
    }

    let open = list(s, on).all_metadata;
    let head = link(
        st.theme,
        &format!("{}/all-meta/{}", on.prefix(), r.key),
        &tr_args("library.allMetadata2", &[("open", &if open { "▾" } else { "▸" })]),
        11.0,
        "",
        move |s| {
            let l = list_mut(s, on);
            l.all_metadata = !l.all_metadata;
        },
    );
    let mut out = col().w_full().gap(3.0).child(row().child(head));

    if open {
        for (label, value) in &lines {
            out = out.child(st.line(label, st.value(value)));
        }
    }

    Some(out)
}

/// The TONE3000 tone an entry came from: its picture, title and creator, and its ids.
pub(super) fn build_card(s: &AppState, theme: &Theme, ink: Ink, on: Surface, r: &LibRow, pack: bool) -> Option<El> {
    let tone_id = r.meta("toneId");

    if tone_id.is_empty() {
        return None;
    }

    let key = |name: &str| format!("{}/card-{name}/{}", on.prefix(), r.key);
    let first = |keys: &[&str]| -> String {
        keys.iter()
            .map(|k| r.meta(k))
            .find(|v| !v.is_empty())
            .unwrap_or("")
            .to_string()
    };
    let source = r.meta("sourceUrl");
    let own = ["https://tone3000.com/", "https://www.tone3000.com/"]
        .iter()
        .any(|o| source.starts_with(o));
    let url = if own {
        source.to_string()
    } else {
        format!("{}{tone_id}", app_config::LINK_TONE3000_TONES)
    };
    let title = Some(first(&["toneTitle", "groupName"]))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| tr("common.tone3000Tone").to_string());
    let creator = first(&["creatorName", "authorUsername"]);
    let fact = |t: String| text(t).font(theme.ui_font(10.5, 400.0)).color(ink.secondary).wrap();
    let mut facts = Vec::new();
    let (model, model_id) = (first(&["modelName", "entryName"]), r.meta("modelId"));

    if !pack && !(model.is_empty() && model_id.is_empty()) {
        let id = if model_id.is_empty() {
            String::new()
        } else {
            format!(" #{model_id}")
        };
        let name = if model.is_empty() { "unnamed" } else { model.as_str() };
        facts.push(fact(tr_args("tone3000.model", &[("modelName", &name), ("value", &id)])));
    }

    facts.push(fact(format!("{} #{tone_id}", tr("tone3000.tone"))));

    if !r.meta("licence").is_empty() {
        facts.push(fact(tr_args("tone3000.licence", &[("licence", &r.meta("licence"))])));
    }

    if r.meta("tone3000MatchedBy") == "contentHash" {
        facts.push(fact(tr("library.foundByContentHash").to_string()));
    }

    let image = Some(r.meta("imageUrl"))
        .filter(|u| u.starts_with("https://"))
        .and_then(|u| s.assets.remote_image(u, 144.0))
        .map(|px| {
            el().size(72.0, 72.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .child(el().size(72.0, 72.0).pixels_fit(&px, SurfaceFit::Fill))
        });
    Some(
        row().w_full().gap(12.0).items_start().children(image).child(
            col()
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .gap(3.0)
                .child(row().child(link(theme, &key("title"), &title, 12.5, "", move |s| {
                    s.proto.open_url(&url)
                })))
                .children((!creator.is_empty()).then(|| fact(tr_args("common.by", &[("author", &creator)]))))
                .children(facts),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_reads_as_words() {
        assert_eq!(metadata_label("groupName"), "group Name");
        assert_eq!(metadata_label("some_key"), "some key");
        assert_eq!(metadata_label("provider"), tr("library.provider"));
    }

    #[test]
    fn a_hash_is_cut_short() {
        let hash = format!("nam-content-v1:{}", "ab".repeat(32));
        assert_eq!(metadata_value("contentHash", &hash), "nam-content-v1:abababababab…");
        assert_eq!(metadata_value("note", "x"), "x");
    }
}
