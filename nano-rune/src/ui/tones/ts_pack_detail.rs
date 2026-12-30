use super::community_actions::{
    download_button, feature_button, pack_admin_buttons, preview_button, share_button, view_button,
};
use super::*;
use crate::model_ext::{CommunityPackDetail, CommunityPackItem};
use crate::ui::dialog::Centred;
use crate::ui::scroll_bar::ScrollBar;

const HERO_H: f32 = 210.0;

/// The pack's artwork with its title and description over the foot of it.
fn hero(s: &AppState, theme: &Theme, pack: &CommunityPackDetail) -> El {
    let shade = |alpha: u32| argb((alpha << 24) | 0x05060C);
    let art = s.assets.remote_image(&pack.thumbnail_url, 640.0);
    let accent = theme.accent();
    let info = col()
        .w_full()
        .px(20.0)
        .pt(40.0)
        .pb(16.0)
        .gap(6.0)
        .linear_gradient(
            std::f32::consts::PI,
            [(0.0, shade(0)), (0.45, shade(0xB8)), (1.0, shade(0xF7))],
        )
        .child(
            row().child(
                el().px(7.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(accent, 0.18))
                    .border(1.0, set_alpha(accent, 0.45))
                    .child(
                        text(tr_upper("common.pack"))
                            .font(theme.ui_font(11.0, 700.0).tracking(1.0))
                            .color(accent),
                    ),
            ),
        )
        .child(
            text(pack.title.as_str())
                .font(theme.title_font(21.0))
                .color(argb(0xFFFFFFFF))
                .w_full()
                .wrap()
                .max_lines(2),
        )
        .children((!pack.description.trim().is_empty()).then(|| {
            text(pack.description.trim())
                .font(theme.ui_font(12.0, 400.0))
                .color(argb(0xC7FFFFFF))
                .w_full()
                .wrap()
                .max_lines(5)
        }));
    let close = el().w_full().absolute(0.0, 0.0).child(
        row().w_full().px(12.0).pt(10.0).justify_end().child(
            el().key("tspd/x")
                .role("button")
                .label(tr("common.close"))
                .help(tr("common.close"))
                .focusable(true)
                .size(30.0, 30.0)
                .center()
                .radius(15.0)
                .fill(argb(0x8C000000))
                .hover_fill(argb(0xD1000000))
                .border(1.0, argb(0x2EFFFFFF))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.client.ext.community_pack_detail = None)
                .child(icon_el(&s.assets, "ui-close", 12.0, argb(0xFFFFFFFF))),
        ),
    );
    col()
        .w_full()
        .min_h(HERO_H)
        .justify_end()
        .fill(argb(0xFF14161D))
        .children(art.map(|px| {
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .pixels_fit(&px, SurfaceFit::Fill)
        }))
        .child(info)
        .child(close)
}

fn preset_row(
    s: &AppState,
    theme: &Theme,
    pack: &CommunityPackDetail,
    item: &CommunityPackItem,
    installed: bool,
) -> El {
    let id = item.item_id.as_str();
    let details = crate::ui::preset_details::community_item_from_pack_entry(
        id,
        &item.title,
        &item.description,
        &pack.creator_name,
    );
    let tags: Vec<&String> = item
        .tags
        .iter()
        .filter(|t| !t.trim().eq_ignore_ascii_case("preset"))
        .collect();
    let info = col()
        .grow(1.0)
        .w(0.0)
        .min_w(0.0)
        .gap(2.0)
        .child(
            text(item.title.as_str())
                .font(theme.ui_font(12.5, 600.0))
                .color(theme.modal_text())
                .truncate(),
        )
        .children((!item.kind.is_empty()).then(|| {
            text(item.kind.to_uppercase())
                .font(theme.ui_font(11.0, 500.0).tracking(0.5))
                .color(theme.modal_text_muted())
        }))
        .children((!item.description.trim().is_empty()).then(|| {
            text(item.description.trim())
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap()
                .max_lines(2)
        }))
        .children((!tags.is_empty()).then(|| {
            let mut chips = row().w_full().gap(4.0).flex_wrap();

            for tag in tags {
                chips = chips.child(
                    el().px(6.0)
                        .py(1.0)
                        .radius(999.0)
                        .fill(set_alpha(theme.modal_text(), 0.08))
                        .child(
                            text(tag.as_str())
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_secondary()),
                        ),
                );
            }

            chips
        }));
    let playing = s.client.ext.previewing_community_item_id == id;
    row()
        .key(format!("tspd/it/{id}"))
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, if playing { theme.accent() } else { theme.modal_border() })
        .child(info)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(view_button(s, theme, &format!("tspd/det/{id}"), &details))
                .child(preview_button(s, theme, &format!("tspd/prev/{id}"), id, &item.title))
                .child(download_button(
                    s,
                    theme,
                    &format!("tspd/inst/{id}"),
                    false,
                    id,
                    &item.title,
                    installed,
                )),
        )
}

/// A pack: its artwork, and its presets to look at, hear or download.
pub fn build_ts_pack_detail_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pack) = &s.client.ext.community_pack_detail else {
        return el();
    };
    let installed = InstalledToneSharing::build(
        s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
        &s.client.preset_list,
    );
    let count = if pack.items.is_empty() {
        pack.preset_count
    } else {
        pack.items.len()
    };
    let ext = &s.client.ext;
    let listed = ext
        .community_items
        .iter()
        .chain(ext.community_featured.iter().flat_map(|(_, packs)| packs))
        .find(|i| i.is_pack() && i.id == pack.id);
    let note = |message: &str| {
        text(message)
            .font(theme.ui_font(11.5, 500.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap()
    };
    let heading = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text(tr_args("mixer.presets", &[("count", &count)]).to_uppercase())
                .font(theme.ui_font(10.5, 600.0).tracking(0.6))
                .color(theme.modal_text_muted()),
        )
        .child(spacer())
        .child(share_button(s, theme, "tspd/share", true, &pack.id))
        .child(download_button(
            s,
            theme,
            "tspd/inst-all",
            true,
            &pack.id,
            &pack.title,
            installed.contains("pack", &pack.id),
        ))
        .children(listed.and_then(|item| feature_button(s, theme, "tspd/feature", item)))
        .children(pack_admin_buttons(s, theme, &pack.id, &pack.title));
    let mut body = col()
        .key("tspd/body")
        .w_full()
        .min_h(0.0)
        .px(16.0)
        .pt(12.0)
        .pb(16.0)
        .gap(8.0)
        .scroll_with_bar(theme)
        .child(heading)
        .child(el().w_full().h(1.0).fill(theme.modal_border()));

    if pack.loading {
        body = body.child(note(tr("tones.loadingPackContents")));
    } else if !pack.error.is_empty() {
        body = body.child(note(&tr_args("tones.failedToLoadPack", &[("error", &pack.error)])).color(theme.error()));
    } else if pack.items.is_empty() {
        body = body.child(note(tr("toneSharing.noPresetsInThisPack")));
    }

    for item in &pack.items {
        body = body.child(preset_row(
            s,
            theme,
            pack,
            item,
            installed.contains("item", &item.item_id),
        ));
    }

    let card = col()
        .key("ts-pack/card")
        .w(s.fit_w(620.0))
        .max_h(s.dialog_room())
        .radius(14.0)
        .clip_rounded(14.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(hero(s, theme, pack))
        .child(body);
    el().key("ts-pack/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(0x99000000))
        .on_press(|s: &mut AppState| s.client.ext.community_pack_detail = None)
        .child(card)
}
