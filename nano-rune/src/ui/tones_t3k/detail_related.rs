//! The rows under a tone's page: more from its creator, and tones like it.

use super::cards::build_poster;
use super::*;
use crate::protocol_ext::t3k_rows::{RelatedRow, has_row, others, similar_search};

fn see_all(theme: &Theme, key: &str, act: impl Fn(&mut AppState) + 'static) -> El {
    crate::ui::library::chrome::link(theme, key, tr("common.seeAll"), 11.0, "", act)
}

/// A row's tones, or the line that says why there are none. It asks for them when it is reached.
fn tones(s: &AppState, theme: &Theme, tone: &Tone3000Tone, owned: &T3kOwnedIndex, row_kind: RelatedRow) -> El {
    let related = &s.client.ext.t3k_related[row_kind as usize];
    let found = related.tones.as_deref().map(|tones| others(tones, &tone.id));

    let name = match row_kind {
        RelatedRow::Creator => "more",
        RelatedRow::Similar => "sim",
    };

    let body = match found {
        Some(found) if !found.is_empty() => row()
            .key(format!("t3k/strip/{name}"))
            .w_full()
            .pb(6.0)
            .gap(12.0)
            .items_start()
            .scroll_x()
            .children(found.into_iter().map(|t| build_poster(s, theme, t, owned, name))),
        found => {
            let said = if !related.error.is_empty() {
                tr_args("tone3000.couldNotLoadThese", &[("message", &related.error)])
            } else if found.is_none() {
                tr("common.loading2").to_string()
            } else if row_kind == RelatedRow::Creator {
                tr("tone3000.nothingElseFromThisCreator").to_string()
            } else {
                tr("tone3000.nothingSimilarFound").to_string()
            };
            text(said).font(theme.ui_font(12.0, 400.0)).color(theme.text_muted())
        }
    };

    let asked = tone.clone();
    col()
        .key(format!("t3k/row/{name}/{}", tone.id))
        .w_full()
        .min_h(40.0)
        .on_visible(move |s: &mut AppState, on, _tx| {
            if on {
                s.proto.fetch_tone3000_row(&mut s.client, &asked, row_kind);
            }
        })
        .child(body)
}

pub(super) fn build_rows(s: &AppState, theme: &Theme, tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> Vec<El> {
    let title = |label: String| text(label).font(theme.title_font(14.5)).color(theme.text());
    let head = || row().w_full().gap(8.0).center_y();
    let section = |head: El, row_kind: RelatedRow| {
        col()
            .w_full()
            .gap(8.0)
            .child(head)
            .child(tones(s, theme, tone, owned, row_kind))
    };
    let creator = has_row(tone, RelatedRow::Creator).then(|| {
        let label = creator_label(tone);
        let (user, name) = (tone.creator.clone(), label.clone());
        section(
            head()
                .child(creator_avatar(s, theme, &tone.creator_avatar_url, &label, 22.0))
                .child(title(tr_args("common.moreFrom", &[("label", &label)])))
                .child(spacer())
                .child(see_all(theme, "t3k/more-cr-all", move |s| {
                    browse_creator(s, user.clone(), name.clone())
                })),
            RelatedRow::Creator,
        )
    });
    let similar = similar_search(tone).map(|(query, _)| {
        let gear = tone.gear.clone();
        section(
            head()
                .child(title(tr("common.similarTones").to_string()))
                .child(
                    text(query.as_str())
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(see_all(theme, "t3k/sim-all", move |s| {
                    search_for(s, query.clone(), gear.clone())
                })),
            RelatedRow::Similar,
        )
    });
    creator.into_iter().chain(similar).collect()
}
