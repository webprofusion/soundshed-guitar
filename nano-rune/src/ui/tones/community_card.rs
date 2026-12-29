use super::community_actions::{card_actions, open_shared};
use super::*;
use crate::model_ext::CommunityItem;

/// The least width of a card, and the space between them (`tone-sharing.css`).
pub(super) const CARD_MIN_W: f32 = 168.0;
pub(super) const CARD_GAP: f32 = 10.0;
/// A row of the strip in the list layout.
pub(super) const STRIP_ROW_W: f32 = 340.0;
const PACK_H: f32 = 210.0;
const PACK_ACCENT: u32 = 0xFF8F77FF;

/// Cards to a row of this width.
pub(super) fn card_columns(width: f32) -> usize {
    ((width + CARD_GAP) / (CARD_MIN_W + CARD_GAP)).floor().max(1.0) as usize
}

/// "name (@handle)", whichever of them there are; empty for an anonymous one.
fn creator_line(item: &CommunityItem) -> String {
    let handle = item.creator_handle.trim().trim_start_matches('@');
    let name = item.creator_name.trim();

    match (name, handle) {
        ("", "") if item.creator_avatar_url.is_empty() => String::new(),
        ("", "") => tr("common.creator").to_string(),
        (name, "") => name.to_string(),
        ("", handle) => format!("@{handle}"),
        (name, handle) if name.trim_start_matches('@') == handle => name.to_string(),
        (name, handle) => format!("{name} (@{handle})"),
    }
}

fn chip(theme: &Theme, label: &str, fill: Color, colour: Color) -> El {
    el().px(6.0)
        .py(1.0)
        .radius(999.0)
        .fill(fill)
        .child(text(label).font(theme.ui_font(9.0, 500.0)).color(colour))
}

/// What it is, unless it is a plain preset, and how often it was downloaded.
fn meta_chips(theme: &Theme, item: &CommunityItem, on_art: bool) -> El {
    let kind = if item.is_pack() { "pack" } else { item.item_type.trim() };
    let mut chips = row().gap(5.0).center_y();

    if !kind.is_empty() && !kind.eq_ignore_ascii_case("preset") {
        let accent = argb(PACK_ACCENT);
        let (fill, colour) = if on_art {
            (set_alpha(accent, 0.4), argb(0xFFEAE5FF))
        } else {
            (set_alpha(accent, 0.18), accent)
        };
        chips = chips.child(chip(theme, kind, fill, colour));
    }

    if !item.is_pack() && !item.installed {
        let count = tr_args("common.downloads", &[("count", &format_compact_count(item.downloads))]);
        chips = chips.child(chip(
            theme,
            &count,
            set_alpha(theme.text(), 0.07),
            theme.text_secondary(),
        ));
    }

    chips
}

fn moderation_badge(theme: &Theme, item: &CommunityItem) -> Option<El> {
    let status = item.moderation_status.trim().to_lowercase();
    (!status.is_empty() && status != "approved").then(|| {
        chip(
            theme,
            &status.replace('_', " "),
            set_alpha(theme.warning(), 0.2),
            theme.warning(),
        )
    })
}

fn creator_row(s: &AppState, theme: &Theme, item: &CommunityItem, colour: Color) -> Option<El> {
    let line = creator_line(item);

    if line.is_empty() {
        return None;
    }

    let avatar = s.assets.remote_image(&item.creator_avatar_url, 48.0).map(|px| {
        el().size(16.0, 16.0)
            .clip_rounded(8.0)
            .pixels_fit(&px, SurfaceFit::Fill)
    });
    Some(
        row().gap(6.0).center_y().min_w(0.0).children(avatar).child(
            text(line)
                .font(theme.ui_font(10.0, 500.0))
                .color(colour)
                .truncate()
                .min_w(0.0),
        ),
    )
}

/// The description in one line of text.
fn summary(item: &CommunityItem) -> String {
    if item.installed {
        return item.description.clone();
    }

    let spaced = item.description.replace("->", "→").replace('→', " → ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tag_chips(theme: &Theme, item: &CommunityItem) -> Option<El> {
    let tags: Vec<&String> = item
        .tags
        .iter()
        .filter(|t| !t.trim().is_empty() && !t.trim().eq_ignore_ascii_case("preset"))
        .take(3)
        .collect();

    if item.is_pack() || tags.is_empty() {
        return None;
    }

    let mut chips = row().w_full().h(16.0).gap(4.0).flex_wrap().clip_rounded(0.0);

    for tag in tags {
        let filter = tag.clone();
        chips = chips.child(
            chip(theme, tag, set_alpha(theme.text(), 0.07), theme.text_secondary())
                .hover_fill(theme.accent_tint())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.tones_community_section = CommunitySection::Presets;
                    s.client.ext.community_tag_filter = filter.clone();
                    refetch_community(s);
                }),
        );
    }

    Some(chips)
}

/// Why a moderator turned it down, on the creator's own lists.
fn moderator_note(theme: &Theme, item: &CommunityItem) -> Option<El> {
    let note = item.moderation_note.trim();
    (!note.is_empty()).then(|| {
        col()
            .w_full()
            .px(6.0)
            .py(4.0)
            .gap(1.0)
            .radius(5.0)
            .fill(set_alpha(theme.warning(), 0.12))
            .child(
                text(tr_upper("toneSharing.moderator"))
                    .font(theme.ui_font(8.5, 700.0))
                    .color(theme.warning()),
            )
            .child(
                text(note)
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.text())
                    .w_full()
                    .wrap(),
            )
    })
}

/// The pressable frame both layouts share.
fn frame(s: &AppState, theme: &Theme, item: &CommunityItem, card: El) -> El {
    let playing = !item.id.is_empty() && s.client.ext.previewing_community_item_id == item.id;
    let radius = theme.corner(10.0);
    let edge = if playing { theme.accent() } else { theme.border() };
    let card = card
        .key(format!("com/item/{}", item.id))
        .radius(radius)
        .clip_rounded(radius)
        .fill(theme.card())
        .border(if playing { 1.5 } else { 1.0 }, edge);

    if item.installed {
        return card;
    }

    let item = item.clone();
    card.hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_shared(s, &item))
}

/// One line: the title with its badges, the creator, the buttons.
fn list_row(s: &AppState, theme: &Theme, item: &CommunityItem, installed: bool, in_strip: bool) -> El {
    let creator = (!in_strip)
        .then(|| creator_row(s, theme, item, theme.text_secondary()))
        .flatten();
    let line = row()
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(
            text(item.title.as_str())
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.text())
                .truncate()
                .min_w(0.0),
        )
        .children(moderation_badge(theme, item))
        .child(meta_chips(theme, item, false))
        .child(spacer())
        .children(creator.map(|c| c.max_w(200.0)))
        .child(card_actions(s, theme, item, installed));
    frame(s, theme, item, line)
}

fn card(s: &AppState, theme: &Theme, item: &CommunityItem, installed: bool) -> El {
    let art = (item.is_pack() && !item.thumbnail_url.is_empty())
        .then(|| s.assets.remote_image(&item.thumbnail_url, 380.0))
        .flatten();
    let on_art = art.is_some();
    let on = |art_colour: u32, colour: Color| if on_art { argb(art_colour) } else { colour };
    let muted = on(0xDDD6D8E4, theme.text_secondary());
    let description = summary(item);
    let content = col()
        .w_full()
        .grow(1.0)
        .px(8.0)
        .pt(8.0)
        .pb(6.0)
        .gap(5.0)
        .child(
            text(item.title.as_str())
                .font(theme.ui_font(11.5, 620.0))
                .color(on(0xFFF6F7FB, theme.text()))
                .w_full()
                .wrap()
                .max_lines(2),
        )
        .children(moderation_badge(theme, item).map(|badge| row().child(badge)))
        .children((!item.installed).then(|| meta_chips(theme, item, on_art)))
        .children((!description.is_empty()).then(|| {
            text(description)
                .font(theme.ui_font(10.0, 400.0))
                .color(muted)
                .w_full()
                .wrap()
                .max_lines(match (item.installed, item.is_pack()) {
                    (true, _) => 5,
                    (_, true) => 3,
                    _ => 1,
                })
        }))
        .children(moderator_note(theme, item))
        .child(spacer())
        .children(tag_chips(theme, item))
        .children(creator_row(s, theme, item, muted));
    let actions = col()
        .w_full()
        .child(
            el().w_full()
                .h(1.0)
                .fill(if on_art { argb(0x33FFFFFF) } else { theme.border() }),
        )
        .child(
            row()
                .w_full()
                .px(8.0)
                .pt(6.0)
                .pb(8.0)
                .child(card_actions(s, theme, item, installed)),
        );
    let mut card = col();

    if item.is_pack() {
        card = card.min_h(PACK_H);
    }

    if let Some(art) = art {
        // The artwork fills the card, darker towards the text at its foot.
        card = card
            .child(
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .pixels_fit(&art, SurfaceFit::Fill),
            )
            .child(
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .linear_gradient(std::f32::consts::PI, [(0.0, argb(0x8C05060C)), (1.0, argb(0xE005060C))]),
            );
    }

    frame(s, theme, item, card.child(content).child(actions))
}

/// A card, or a line in the list layout, that fills its cell.
pub(super) fn build_community_item_card(
    s: &AppState,
    theme: &Theme,
    installed_lookup: &InstalledToneSharing,
    item: &CommunityItem,
) -> El {
    let installed = !item.installed && installed_lookup.contains(&item.kind, &item.id);

    if s.tones_community_list_view {
        list_row(s, theme, item, installed, false).w_full()
    } else {
        card(s, theme, item, installed).grow(1.0).min_w(0.0).w(0.0)
    }
}

/// A featured pack in a strip to scroll sideways.
pub(super) fn build_strip_card(
    s: &AppState,
    theme: &Theme,
    installed_lookup: &InstalledToneSharing,
    item: &CommunityItem,
) -> El {
    let installed = installed_lookup.contains(&item.kind, &item.id);

    // A phone on its side is no taller than one of these cards.
    if s.tones_community_list_view || (s.is_phone() && !s.is_narrow()) {
        list_row(s, theme, item, installed, true).w(STRIP_ROW_W)
    } else {
        card(s, theme, item, installed).w(CARD_MIN_W)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_the_width_as_the_web_grid_does() {
        assert_eq!(card_columns(1032.0), 5);
        assert_eq!(card_columns(1278.0), 7);
        assert_eq!(card_columns(90.0), 1);
    }

    #[test]
    fn an_anonymous_tone_names_nobody() {
        let mut item = CommunityItem::default();
        assert_eq!(creator_line(&item), "");
        item.creator_handle = "@ann".into();
        assert_eq!(creator_line(&item), "@ann");
        item.creator_name = "Ann".into();
        assert_eq!(creator_line(&item), "Ann (@ann)");
    }
}
