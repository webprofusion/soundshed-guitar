//! The bar over each Jam section in a phone-sized window (`ui/page_bar.rs`).

use super::*;
use crate::ui::page_bar::{PageBar, page_menu, page_name};

/// An entry of the menu: a section and, in the Scale Guide, which of its three guides.
type Entry = (JamSection, &'static str, &'static str);

/// The sections there are. The Scale Guide's tabs are in the list themselves, a press less away.
fn entries(s: &AppState) -> Vec<Entry> {
    let mut all = Vec::new();

    if s.client.ext.feature_enabled("jamPage") {
        all.extend([
            (JamSection::BackingTracks, "", tr("jam.backingTracks")),
            (JamSection::ScaleGuide, "scale", tr("common.scales")),
            (JamSection::ScaleGuide, "chord", tr("common.chords")),
            (JamSection::ScaleGuide, "arpeggio", tr("common.arpeggios")),
            (JamSection::PracticeTool, "", tr("common.practiceTool")),
        ]);
    }

    if s.client.ext.feature_enabled("recording") {
        let at = all.len().saturating_sub(1);
        all.insert(at, (JamSection::RiffLibrary, "", tr("jam.riffLibrary")));
    }

    all
}

/// The bar of `section` with its menu of the others.
pub(super) fn jam_bar(s: &AppState, theme: &Theme, section: JamSection) -> PageBar {
    let entries = entries(s);
    let guide = s.client.ext.scale_guide.mode.as_str();
    let is_shown = |&(sec, mode, _): &Entry| sec == section && (mode.is_empty() || mode == guide);
    let name = entries.iter().find(|e| is_shown(e)).map_or("", |(_, _, name)| *name);
    let items = entries.iter().map(|e| DropdownItem::new(e.2, is_shown(e))).collect();
    let menu = page_menu(
        s,
        theme,
        "jam/page",
        page_name(theme, name),
        name,
        items,
        move |s, i| {
            if let Some(&(section, mode, _)) = entries.get(i) {
                show_section(s, section);

                if !mode.is_empty() && s.client.ext.scale_guide.mode != mode {
                    set_guide_mode(s, mode);
                }
            }
        },
    );
    PageBar::new(menu)
}
