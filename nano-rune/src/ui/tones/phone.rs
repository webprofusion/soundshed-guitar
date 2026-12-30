//! The bars over the Tones pages in a phone-sized window (`ui/page_bar.rs`).

use super::*;
use crate::ui::library::chrome::Menu;
use crate::ui::page_bar::{BAR_H, PageBar, Panel, more_menu, page_menu, page_name, panel_button};
use crate::ui::presets::{Place, search_box};
use crate::ui::tag_filter::{self, TagList};

/// The bar with its menu of the Tones pages, and what stops a tone that is tried out from any of them.
pub(crate) fn tones_bar(s: &AppState, theme: &Theme) -> PageBar {
    let shown = open_tones_tab(s);
    let pages = tones_tabs(s);
    let items = pages
        .iter()
        .map(|&(tab, label)| DropdownItem::new(label, tab == shown))
        .collect();
    let label = pages.iter().find(|(tab, _)| *tab == shown).map_or("", |(_, l)| *l);
    // The wordmark says whose tones these are on every one of its pages.
    let (name, help) = if shown == TonesTab::Tone3000 {
        (
            t3k_wordmark(s, theme),
            [tr("common.poweredBy"), tr("common.tone3000")].join(" "),
        )
    } else {
        (page_name(theme, label), label.to_string())
    };
    let page = page_menu(s, theme, "tones/page", name, &help, items, move |s, i| {
        if let Some(&(tab, _)) = pages.get(i) {
            show_tones_tab(s, tab);
        }
    });
    let ext = &s.client.ext;
    let stop = ext.t3k_preview_active.then(|| {
        skinned_button(
            "tones/stop-t3k-prev",
            theme,
            &s.assets,
            ButtonLook::Active,
            Some("ui-stop"),
            None,
            Some(BAR_H),
            BAR_H,
            11.0,
            false,
            stop_t3k_preview,
        )
        .label(tr("common.stopPreview"))
        .help(preview_text(s))
    });
    PageBar::new(page).lead(stop)
}

/// Community Presets: its section, the search and the tags; the account and how it is listed in "⋯".
pub(super) fn community_bar(s: &AppState, theme: &Theme, searchable: bool) -> El {
    let sections = community::sections(s);
    let shown = s.tones_community_section;
    let items = sections
        .iter()
        .map(|&(sec, label)| DropdownItem::new(label, sec == shown))
        .collect();
    let label = sections.iter().find(|(sec, _)| *sec == shown).map_or("", |(_, l)| *l);
    let section = dropdown("com/section", s, theme, label, None, BAR_H, items, move |s, i| {
        if let Some(&(sec, _)) = sections.get(i) {
            community::show_section(s, sec);
        }
    });
    let find = searchable.then(|| {
        [
            community::search_field(s, theme, BAR_H, tr("tones.searchCommunityPresets")),
            tag_filter::button(s, theme, TagList::Community).h(BAR_H),
        ]
    });
    tones_bar(s, theme)
        .lead([section])
        .find(find.into_iter().flatten())
        .tail([more_menu(s, theme, "com/more", tr("common.options"), community_menu)])
        .build(s, theme)
}

fn community_menu(s: &AppState) -> Menu {
    let signed_in = s.is_signed_in_to_sharing();
    let as_list = s.tones_community_list_view;
    let mut m = Menu::default();
    m.item(tr("common.refresh"), |s| {
        s.client.ext.community_featured.clear();
        refetch_community(s);
    });
    m.header(tr("common.layout"));
    m.choice(tr("common.cards"), None, !as_list, |s| community::lay_out(s, false));
    m.choice(tr("common.list"), None, as_list, |s| community::lay_out(s, true));
    m.header(tr("common.profile"));

    if signed_in {
        let name = s.client.ext.community_account_name.as_str();
        let name = if name.is_empty() { tr("common.signedIn") } else { name };
        m.item(name, AppState::open_sharing_account);
        m.item(tr("common.publish"), open_publish_modal);
        m.item(tr("common.createPack"), |s| s.open_pack_editor(None, ""));
    } else {
        m.item(tr("common.signIn"), AppState::open_sharing_account);
        m.note(tr("toneSharing.signInToCreatePacks"));
    }

    m
}

/// Your Presets: the folder on show, the search and the filters, and the setlist's button.
pub(super) fn presets_bar(s: &AppState, theme: &Theme) -> El {
    let on = Place::page(theme);
    let folder = crate::ui::presets::folder_name(s);
    let set = crate::ui::presets::filters_set(s);
    let open = s.phone_setlist_open;
    let look = if open { ButtonLook::Active } else { ButtonLook::Edged };
    let setlist = skinned_button(
        "tl/sl-toggle",
        theme,
        &s.assets,
        look,
        Some("ui-pads"),
        None,
        Some(BAR_H),
        BAR_H,
        13.0,
        false,
        |s| s.phone_setlist_open = !s.phone_setlist_open,
    )
    .label(tr("common.setlist"))
    .help(tr("tones.showTheSetlistBuilder"));
    tones_bar(s, theme)
        .lead([panel_button(
            s,
            theme,
            Panel::PresetFolders,
            &folder,
            0,
            tr("common.folders"),
        )])
        .find([
            search_box(s, theme, on).h(BAR_H).w(0.0).grow(1.0).min_w(90.0),
            panel_button(
                s,
                theme,
                Panel::PresetFilters,
                tr("common.filter"),
                set,
                tr("common.filter"),
            ),
        ])
        .tail([setlist])
        .build(s, theme)
}
