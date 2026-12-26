//! What a tone's page says of the tone, and its models to tick (`aboutMarkup` and `modelsMarkup`
//! of `tone3000TonePage.ts`).

use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use std::ops::Range;

use rune::{Link, Span};
use serde_json::json;

use super::detail::ticked;
use super::*;
use crate::app_state::T3kMode;
use crate::model_ext::{Tone3000Model, tone3000_preview_keep_as};
use crate::ui::library::chrome::{icon_button, link};
use crate::ui::library::popovers::check_box;
use crate::ui::library::row_view::draggable;

/// The lines of the description that show until "Show more".
const CLAMPED_LINES: usize = 8;

/// The web addresses in a text, without the punctuation that ends a sentence.
fn links_in(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;

    while let Some(at) = text[from..].find("http").map(|i| from + i) {
        let rest = &text[at..];
        let scheme = if rest.starts_with("https://") {
            8
        } else if rest.starts_with("http://") {
            7
        } else {
            from = at + 4;
            continue;
        };
        let end = rest
            .find(|c: char| c.is_whitespace() || "<>\"'".contains(c))
            .unwrap_or(rest.len());
        let address = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);

        if address.len() > scheme {
            found.push(at..at + address.len());
        }

        from = at + end.max(4);
    }

    found
}

/// A paragraph whose web addresses open in the browser.
fn linked(theme: &Theme, paragraph: &str) -> El {
    let found = links_in(paragraph);
    let spans: Vec<Span> = found
        .iter()
        .map(|r| Span::new(r.start, r.end).color(theme.accent()))
        .collect();
    let mut node = text(paragraph)
        .font(theme.ui_font(13.0, 400.0))
        .color(theme.text_secondary())
        .w_full()
        .wrap()
        .spans(spans);

    for r in found {
        let address = paragraph[r.clone()].to_string();
        node = node.link(Link::new(r, address));
    }

    node.on_link(|s: &mut AppState, address, _tx| s.proto.open_url(address))
}

fn card(theme: &Theme) -> El {
    col()
        .px(18.0)
        .py(16.0)
        .gap(10.0)
        .radius(14.0)
        .fill(theme.card())
        .border(1.0, theme.border())
}

fn muted(theme: &Theme, message: &str) -> El {
    text(message)
        .font(theme.ui_font(12.0, 400.0))
        .color(theme.text_muted())
        .w_full()
        .wrap()
}

/// Words that each search for themselves, in the tone's category.
fn chips(theme: &Theme, title: &str, prefix: &str, words: &[String], gear: &str) -> Vec<El> {
    if words.is_empty() {
        return Vec::new();
    }

    let row_of = row().w_full().gap(6.0).flex_wrap().children(words.iter().map(|word| {
        let (query, gear) = (word.clone(), gear.to_string());
        el().key(format!("{prefix}/{word}"))
            .role("button")
            .focusable(true)
            .px(10.0)
            .h(24.0)
            .center()
            .radius(12.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .hover_border(theme.accent())
            .hover_fill(theme.accent_tint())
            .cursor(Cursor::Pointer)
            .help(tr_args("common.searchFor", &[("value", word)]))
            .on_press(move |s: &mut AppState| search_for(s, query.clone(), gear.clone()))
            .child(text(word.as_str()).font(theme.ui_font(11.0, 400.0)).color(theme.text()))
    }));
    vec![
        text(title.to_uppercase())
            .font(theme.ui_font(11.0, 700.0).tracking(0.9))
            .color(theme.text_muted()),
        row_of,
    ]
}

fn about(s: &AppState, theme: &Theme, tone: &Tone3000Tone) -> El {
    let description = tone.description.replace("\r\n", "\n");
    let description = description.trim();
    // Roughly what eight lines of the wide column hold.
    let long = description.len() > 700 || description.lines().count() > CLAMPED_LINES;
    let body: Vec<El> = if description.is_empty() {
        vec![muted(theme, tr("tone3000.theCreatorHasNotWritten"))]
    } else if long && !s.t3k_desc_expanded {
        vec![linked(theme, description).max_lines(CLAMPED_LINES)]
    } else {
        description
            .split("\n\n")
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| linked(theme, p))
            .collect()
    };
    let more = long.then(|| {
        row().w_full().child(link(
            theme,
            "t3k/desc-more",
            if s.t3k_desc_expanded {
                tr("common.showLess")
            } else {
                tr("common.showMore")
            },
            12.0,
            "",
            |s| s.t3k_desc_expanded = !s.t3k_desc_expanded,
        ))
    });
    card(theme)
        .key("t3k/about")
        .child(
            text(tr("tone3000.aboutThisTone"))
                .font(theme.title_font(15.0))
                .color(theme.text()),
        )
        .children(body)
        .children(more)
        .children(chips(
            theme,
            tr("common.capturedGear"),
            "t3k/mk",
            &tone.makes,
            &tone.gear,
        ))
        .children(chips(theme, tr("common.tags"), "t3k/tg", &tone.tags, &tone.gear))
}

/// Plays a model on the chain's first effect that takes it, without importing it.
fn preview(s: &mut AppState, tone: &Tone3000Tone, model: &Tone3000Model) {
    let rt = if is_ir_tone(tone) { "ir" } else { "nam" };
    let node = compat_node_id(s, rt);

    if node.is_empty() {
        let slot = if rt == "ir" {
            tr("tone3000.aCabIr")
        } else {
            tr("tone3000.anAmpNam")
        };
        s.client.set_toast(tr_args(
            "tone3000.addToTheChainTo",
            &[("slot", &slot), ("mname", &model.name)],
        ));
        return;
    }

    s.client.ext.t3k_preview_active = true;
    s.client.ext.t3k_preview_loading = true;
    s.client.ext.t3k_preview_node_id = node.clone();
    s.client.ext.t3k_preview_name = model.name.clone();
    s.proto.send(
        "previewRemoteResource",
        json!({
            "resourceType": rt,
            "tempResourceId": format!("preview:tone3000:{}", model.id),
            "nodeId": node,
            "resourceIndex": 0,
            "url": model.download_url,
            "name": model.name,
            "source": "tone3000",
            "sourceId": model.id,
            "creator": tone.creator,
            "gear": tone.gear,
            "keepAs": tone3000_preview_keep_as(tone, model, rt),
        }),
    );
    s.client
        .set_toast(tr_args("tone3000.downloadingPreviewing", &[("mname", &model.name)]));
}

/// "A2 · Standard": the model's own architecture, else the tone's when it has only one.
fn model_facts(tone: &Tone3000Tone, model: &Tone3000Model) -> (bool, String) {
    let architecture = match (model.architecture.as_str(), tone.architecture.as_str()) {
        ("2" | "A2" | "a2", _) | ("", "A2") => "A2",
        ("1" | "A1" | "a1", _) | ("", "A1") => "A1",
        _ => "",
    };

    let size = match model.size_label.as_str() {
        size if size.eq_ignore_ascii_case("custom") => "",
        size => size,
    };

    let facts: Vec<&str> = [architecture, size].into_iter().filter(|f| !f.is_empty()).collect();
    (architecture == "A2", facts.join(" · "))
}

fn model_row(s: &AppState, theme: &Theme, tone: &Tone3000Tone, model: &Tone3000Model, owned: bool) -> El {
    let id = &model.id;
    let checked = s.tones_t3k_selected_models.contains(id);
    let usable = !model.download_url.is_empty();
    let (is_a2, facts) = model_facts(tone, model);
    let similar = (is_a2 && !is_ir_tone(tone)).then(|| {
        let (tone, model) = (tone.clone(), model.clone());
        link(
            theme,
            &format!("t3k/sim-m/{id}"),
            tr("common.findSimilar"),
            11.0,
            tr("tone3000.findSimilarA2CapturesUsing"),
            move |s| {
                s.client.ext.t3k_selected_tone = None;
                s.client.ext.t3k_tone_stack.clear();
                s.tones_t3k_mode = T3kMode::Audio;
                s.proto.fetch_tone3000_similar_model(&mut s.client, &tone, &model);
            },
        )
    });
    let tools = usable.then(|| {
        let (tone_heard, heard) = (tone.clone(), model.clone());
        let (tone_kept, kept) = (tone.clone(), model.clone());
        let hover = set_alpha(theme.text(), 0.08);
        row()
            .center_y()
            .child(icon_button(
                s,
                &format!("t3k/prev/{id}"),
                "ui-play",
                11.0,
                theme.text_secondary(),
                hover,
                tr("tone3000.previewInTheEffect"),
                move |s| preview(s, &tone_heard, &heard),
            ))
            .child(icon_button(
                s,
                &format!("t3k/imp/{id}"),
                "ui-download",
                12.0,
                theme.text_secondary(),
                hover,
                tr("common.import2"),
                move |s| import::import_model(s, &tone_kept, &kept),
            ))
    });
    let toggled = id.clone();
    let line = row()
        .key(format!("t3k/m/{id}"))
        .role("checkbox")
        .focusable(true)
        .w_full()
        .min_h(32.0)
        .px(8.0)
        .py(2.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .hover_fill(set_alpha(theme.text(), 0.06))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            if !usable {
                return;
            }

            if !s.tones_t3k_selected_models.remove(&toggled) {
                s.tones_t3k_selected_models.insert(toggled.clone());
            }
        })
        .child(check_box(s, theme, checked, theme.border()))
        .child(
            text(if model.name.is_empty() { id } else { &model.name }.as_str())
                .font(theme.ui_font(12.0, 400.0))
                .color(theme.text())
                .grow(1.0)
                .w(0.0)
                .min_w(0.0)
                .truncate(),
        )
        .children((!facts.is_empty()).then(|| text(facts).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())))
        .children(owned.then(|| {
            text("✓")
                .font(theme.ui_font(12.0, 800.0))
                .color(theme.success())
                .help(tr("tone3000.alreadyInYourLibrary"))
        }))
        .children(similar)
        .children(tools);

    if usable {
        draggable(line, import::drag_of(tone, Some(model)))
    } else {
        line.opacity(0.5)
    }
}

fn models(s: &AppState, theme: &Theme, tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> El {
    let total = tone.models.len();
    let title = if is_ir_tone(tone) {
        tr("common.irs")
    } else {
        tr("common.models")
    };
    let all: Vec<String> = tone
        .models
        .iter()
        .filter(|m| !m.download_url.is_empty())
        .map(|m| m.id.clone())
        .collect();
    let head = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text(title).font(theme.title_font(15.0)).color(theme.text()))
        .children((total > 0).then(|| {
            text(tr_args(
                "common.ofSelected",
                &[("count", &ticked(s, tone).len()), ("total", &total)],
            ))
            .key("t3k/ticked")
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text_muted())
        }))
        .child(spacer())
        .children((total > 1).then(|| {
            row()
                .gap(12.0)
                .child(link(theme, "t3k/sel-all", tr("common.all"), 12.0, "", move |s| {
                    s.tones_t3k_selected_models.extend(all.iter().cloned());
                }))
                .child(link(theme, "t3k/sel-none", tr("common.none"), 12.0, "", |s| {
                    s.tones_t3k_selected_models.clear();
                }))
        }));
    let body = if total == 0 {
        muted(
            theme,
            if s.client.ext.t3k_models_loading_for == tone.id {
                tr("common.loadingModels2")
            } else {
                tr("tone3000.thisToneHasNoModels")
            },
        )
    } else {
        col()
            .key("t3k/models")
            .w_full()
            .max_h(420.0)
            .gap(2.0)
            .pr(SCROLL_BAR_W)
            .scroll_with_bar(theme)
            .children(
                tone.models
                    .iter()
                    .map(|m| model_row(s, theme, tone, m, owned.provider_keys.contains(&m.id))),
            )
    };
    card(theme).child(head).child(body)
}

/// The description, wide, and the models beside it; the models first where they are one column.
pub(super) fn build_columns(s: &AppState, theme: &Theme, tone: &Tone3000Tone, owned: &T3kOwnedIndex) -> El {
    let (about, models) = (about(s, theme, tone), models(s, theme, tone, owned));

    if s.viewport[0] < 840.0 {
        return col().w_full().gap(16.0).child(models.w_full()).child(about.w_full());
    }

    row()
        .w_full()
        .gap(16.0)
        .items_start()
        .child(about.grow(1.4).w(0.0).min_w(0.0))
        .child(models.grow(1.0).w(0.0).min_w(280.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_end_before_the_punctuation() {
        let text = "See https://example.com/a_b, or (http://x.org/y?z=1). https:// is none; http too";
        let found: Vec<&str> = links_in(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(found, ["https://example.com/a_b", "http://x.org/y?z=1"]);
        assert!(links_in("é nothing").is_empty());
    }

    #[test]
    fn a_model_says_its_architecture_and_size() {
        let mut tone = Tone3000Tone::default();
        let mut model = Tone3000Model {
            architecture: "2".to_string(),
            size_label: "custom".to_string(),
            ..Default::default()
        };
        assert_eq!(model_facts(&tone, &model), (true, "A2".to_string()));

        model.architecture.clear();
        model.size_label = "standard".to_string();
        tone.architecture = "A1/A2".to_string();
        assert_eq!(model_facts(&tone, &model), (false, "standard".to_string()));
    }
}
