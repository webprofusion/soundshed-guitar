//! Importing a tone, or loading one on an effect, from where its models are not listed yet: the
//! models are fetched first (`tone3000BrowserActions.ts`, `signalPath/resourceItemDrag.ts`).

use crate::app_state::{AppState, LibraryResourceDrag};
use crate::i18n::{tr, tr_args};
use crate::model_ext::{PendingResourceAssign, Tone3000Model, Tone3000Tone, tone3000_import_request};

use super::is_ir_tone;

/// What waits for a tone's models.
#[derive(Clone, Debug)]
pub enum Then {
    Import,
    Load {
        node_id: String,
        slot: i32,
        preset_id: String,
    },
}

#[derive(Clone, Debug)]
pub struct Job {
    tone: Tone3000Tone,
    then: Then,
}

fn resource_type(tone: &Tone3000Tone) -> &'static str {
    if is_ir_tone(tone) { "ir" } else { "nam" }
}

pub fn is_importing(s: &AppState, tone_id: &str) -> bool {
    s.lib_ui.t3k_jobs.iter().any(|j| j.tone.id == tone_id)
}

/// A card's Import: every model of the tone, once they are known.
pub fn import_tone(s: &mut AppState, tone: &Tone3000Tone) {
    if is_importing(s, &tone.id) {
        return;
    }

    if tone.models.iter().any(|m| !m.download_url.is_empty()) {
        import_models(s, tone);
    } else {
        fetch_then(s, tone, Then::Import);
    }
}

fn import_models(s: &mut AppState, tone: &Tone3000Tone) {
    let mut queued = 0usize;

    for m in tone.models.iter().filter(|m| !m.download_url.is_empty()) {
        s.proto.send(
            "importRemoteResource",
            tone3000_import_request(tone, m, resource_type(tone), &format!("t3k-imp-{}", m.id)),
        );
        queued += 1;
    }

    s.client.set_toast(tr_args(
        "tone3000.importingCapturesFrom",
        &[("count", &queued), ("title", &tone.title)],
    ));
}

/// Imports one model of a tone: a matched capture, or a row's own button.
pub fn import_model(s: &mut AppState, tone: &Tone3000Tone, model: &Tone3000Model) {
    s.proto.send(
        "importRemoteResource",
        tone3000_import_request(tone, model, resource_type(tone), &format!("t3k-imp-{}", model.id)),
    );
    s.client
        .set_toast(tr_args("tone3000.importing", &[("name", &model.name)]));
}

/// Loads a model on a node, from the library when it is there. Without one, the tone's first,
/// or the one of it that is in the library already.
pub fn load_on_node(s: &mut AppState, tone: &Tone3000Tone, model: Option<&Tone3000Model>, node_id: &str, slot: i32) {
    let preset_id = s.client.active_preset_id.clone();

    if let Some(m) = model {
        load_model(s, tone, m, node_id, slot);
    } else if let Some(m) = pick(s, tone, &tone.models).cloned() {
        load_model(s, tone, &m, node_id, slot);
    } else {
        s.client.set_toast(tr_args("common.loading3", &[("name", &tone.title)]));
        fetch_then(
            s,
            tone,
            Then::Load {
                node_id: node_id.to_string(),
                slot,
                preset_id,
            },
        );
    }
}

pub fn library_id(s: &AppState, tone: &Tone3000Tone, model: &Tone3000Model) -> Option<String> {
    let id = format!("tone3000:{}", model.id);
    s.client
        .find_library_resource(resource_type(tone), &id)
        .filter(|r| !r.file_missing)
        .map(|_| id)
}

fn pick<'a>(s: &AppState, tone: &Tone3000Tone, models: &'a [Tone3000Model]) -> Option<&'a Tone3000Model> {
    models
        .iter()
        .find(|m| library_id(s, tone, m).is_some())
        .or_else(|| models.iter().find(|m| !m.download_url.is_empty()))
}

fn load_model(s: &mut AppState, tone: &Tone3000Tone, model: &Tone3000Model, node_id: &str, slot: i32) {
    let rt = resource_type(tone);
    let name = if model.name.is_empty() {
        &tone.title
    } else {
        &model.name
    };

    if let Some(id) = library_id(s, tone, model) {
        s.proto.set_node_resource(&mut s.client, node_id, rt, &id, slot);
        s.request_response_if_needed();
        s.client
            .set_toast(tr_args("library.loadedIntoSignalChain", &[("name", name)]));
        return;
    }

    // The slot is filled when the engine says the import is done, if the preset is still open.
    let request_id = format!("t3k-drop-{}", model.id);
    s.client.ext.pending_resource_assign = Some(PendingResourceAssign {
        request_id: request_id.clone(),
        node_id: node_id.to_string(),
        resource_type: rt.to_string(),
        resource_index: slot,
        for_cab_match: false,
        preset_id: s.client.active_preset_id.clone(),
    });
    s.proto.send(
        "importRemoteResource",
        tone3000_import_request(tone, model, rt, &request_id),
    );
    s.client.set_toast(tr_args("common.importing2", &[("name", name)]));
}

fn fetch_then(s: &mut AppState, tone: &Tone3000Tone, then: Then) {
    let asked = s.client.ext.t3k_models_wanted.contains_key(&tone.id);
    s.lib_ui.t3k_jobs.push(Job {
        tone: tone.clone(),
        then,
    });

    if !asked {
        s.client
            .ext
            .t3k_models_wanted
            .insert(tone.id.clone(), Default::default());
        s.proto.fetch_tone3000_models(&s.client, &tone.id);
    }
}

/// Called on every poll: goes on with a tone once all of its models have come.
pub fn step(s: &mut AppState) {
    for (tone, list, page) in std::mem::take(&mut s.client.ext.t3k_model_pages) {
        s.proto.fetch_tone3000_model_page(&s.client, &tone, &list, page);
    }

    while let Some(id) = s
        .client
        .ext
        .t3k_models_wanted
        .iter()
        .find(|(_, w)| w.answers > 0)
        .map(|(id, _)| id.clone())
    {
        let models = s
            .client
            .ext
            .t3k_models_wanted
            .remove(&id)
            .map(|w| w.models)
            .unwrap_or_default();
        let (ready, rest) = std::mem::take(&mut s.lib_ui.t3k_jobs)
            .into_iter()
            .partition::<Vec<_>, _>(|j| j.tone.id == id);
        s.lib_ui.t3k_jobs = rest;

        for Job { mut tone, then } in ready {
            tone.models = models.clone();
            let Some(first) = pick(s, &tone, &tone.models).cloned() else {
                s.client.set_toast(match then {
                    Then::Import => tr("tone3000.noModelsFoundForTone").to_string(),
                    Then::Load { .. } => tr_args("library.noModelsFoundFor", &[("name", &tone.title)]),
                });
                continue;
            };

            match then {
                Then::Import => import_models(s, &tone),
                Then::Load {
                    node_id,
                    slot,
                    preset_id,
                } => {
                    let there = s.client.active_preset_id == preset_id
                        && s.client
                            .active_preset
                            .as_ref()
                            .is_some_and(|p| p.graph.find_node(&node_id).is_some());

                    if there {
                        load_model(s, &tone, &first, &node_id, slot);
                    }
                }
            }
        }
    }
}

/// What a card or a model's row carries while it is dragged to the chain.
pub fn drag_of(tone: &Tone3000Tone, model: Option<&Tone3000Model>) -> LibraryResourceDrag {
    let name = model
        .map(|m| m.name.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(&tone.title);
    // The models of the list a card is from may be only some of the tone's.
    let mut tone = tone.clone();

    if model.is_none() {
        tone.models.clear();
    }

    LibraryResourceDrag {
        resource_type: resource_type(&tone).to_string(),
        name: name.to_string(),
        category: tone.gear.clone(),
        remote: Some(Box::new((tone, model.cloned()))),
        ..Default::default()
    }
}

/// The models to tick when a tone opens: those not in the library yet, or all of them when every
/// one is, as importing again then refreshes them (`initialTone3000ModelSelection`).
pub fn first_ticked(models: &[Tone3000Model], owned: impl Fn(&str) -> bool) -> std::collections::HashSet<String> {
    let can: Vec<&Tone3000Model> = models.iter().filter(|m| !m.download_url.is_empty()).collect();
    let missing: std::collections::HashSet<String> =
        can.iter().filter(|m| !owned(&m.id)).map(|m| m.id.clone()).collect();

    if missing.is_empty() {
        can.iter().map(|m| m.id.clone()).collect()
    } else {
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, url: &str) -> Tone3000Model {
        Tone3000Model {
            id: id.into(),
            name: id.into(),
            download_url: url.into(),
            ..Default::default()
        }
    }

    #[test]
    fn only_models_not_owned_are_ticked() {
        let models = [model("1", "u"), model("2", "u"), model("3", "")];
        let ticked = first_ticked(&models, |id| id == "1");
        assert_eq!(ticked.into_iter().collect::<Vec<_>>(), ["2"]);
        assert_eq!(first_ticked(&models, |_| true).len(), 2);
    }

    #[test]
    fn a_dragged_card_asks_for_all_the_models() {
        let tone = Tone3000Tone {
            id: "9".into(),
            title: "Plexi".into(),
            models: vec![model("1", "u")],
            ..Default::default()
        };
        let card = drag_of(&tone, None);
        assert_eq!((card.name.as_str(), card.resource_type.as_str()), ("Plexi", "nam"));
        assert!(card.remote.unwrap().0.models.is_empty());
        let row = drag_of(&tone, Some(&tone.models[0]));
        assert_eq!(row.name, "1");
        assert!(row.remote.unwrap().1.is_some());
    }
}
