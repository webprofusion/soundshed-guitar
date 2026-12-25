//! Where a dropped file, or a model or IR dragged from the library, goes (`resourceItemDrag.ts`,
//! `signalPath.ts`, `resourceControls.ts`): the chain block or resource slot under it, else the
//! selected block; over Models & IRs a file joins the library.

use super::*;
use std::path::{Path, PathBuf};

/// Files the WebView's preset pack drop takes, and the older name of a pack.
fn is_preset_pack(lower: &str) -> bool {
    [".soundshed.preset", ".soundshed.presets", ".presets", ".zip"]
        .iter()
        .any(|e| lower.ends_with(e))
}

/// The resource a file is, by its name ("nam" or "ir").
pub fn dropped_resource_type(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();

    match ext.as_str() {
        "nam" => Some("nam"),
        "wav" | "ir" | "flac" => Some("ir"),
        _ => None,
    }
}

/// What the library takes from a dropped file: also a model kept as .json, but no .flac.
fn library_import_type(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();

    match ext.as_str() {
        "nam" | "json" => Some("nam"),
        "wav" | "ir" => Some("ir"),
        _ => None,
    }
}

/// Whether a zip holds presets the engine can open for this session only, rather than a pack.
fn zip_is_preset_archive(bytes: &[u8]) -> bool {
    let has = |name: &[u8]| bytes.windows(name.len()).any(|w| w == name);
    !has(b"pack-manifest.json") && (has(b"preset.json") || has(b"presets.json"))
}

/// A composite's node has a slot for each resource it exposes, in the order it names them; any
/// other effect numbers its own.
fn slot_of(info: &EffectTypeInfo, node_type: &str, resource_type: &str) -> Option<i32> {
    let exposed = info
        .exposed_resources
        .iter()
        .position(|e| e.resource_type.eq_ignore_ascii_case(resource_type));

    match exposed {
        Some(i) if node_type.starts_with("composite:") => i32::try_from(i).ok(),
        Some(i) => Some(info.exposed_resources[i].resource_index),
        None => {
            let own = info.exposed_resources.is_empty()
                && info.resource_type.eq_ignore_ascii_case(resource_type)
                && !node_type.eq_ignore_ascii_case(crate::model_ext::GUID_AMP_NAM_BLEND);
            own.then_some(0)
        }
    }
}

impl AppState {
    /// The slot of `node` a dropped model or IR goes into, or none when it takes no such file
    /// (`resolveNodeResourceDropSlot`).
    pub fn resource_drop_slot(&self, node: &GraphNode, resource_type: &str) -> Option<i32> {
        slot_of(
            self.client.find_effect_type(&node.node_type)?,
            &node.node_type,
            resource_type,
        )
    }

    /// `resource_drop_slot` of the active preset's node `node_id`.
    pub fn resource_drop_slot_of(&self, node_id: &str, resource_type: &str) -> Option<i32> {
        let node = self.client.active_preset.as_ref()?.graph.find_node(node_id)?;
        self.resource_drop_slot(node, resource_type)
    }

    /// Whether the first of `files` is a model or IR that `node_id` has a slot for.
    pub fn node_takes_files(&self, node_id: &str, files: &[PathBuf]) -> bool {
        files
            .first()
            .and_then(|f| dropped_resource_type(f))
            .is_some_and(|t| self.resource_drop_slot_of(node_id, t).is_some())
    }

    /// Adds a dropped model or IR to the library, and into a node's slot when `target` names one.
    /// The engine is sent the file itself, so it keeps a copy of its own as it does for the WebView.
    fn send_dropped_resource(&mut self, path: &Path, resource_type: &str, target: Option<(&str, i32)>) -> bool {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.client
                    .set_toast(tr_args("app.theFileCouldNotBe", &[("value", &e)]));
                return false;
            }
        };

        let text = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut payload = serde_json::json!({
            "resourceType": resource_type,
            "data": crate::protocol_ext::encode_base64(&bytes),
            "fileName": text(path.file_name()),
            "name": text(path.file_stem()),
            "category": "Local",
            "metadata": { "provider": "local" },
        });

        if let Some((node_id, slot)) = target {
            payload["nodeId"] = serde_json::json!(node_id);
            payload["resourceIndex"] = serde_json::json!(slot);
            self.client.active_preset_dirty = true;
        }

        self.proto.send("saveLocalLibraryResource", payload);
        true
    }

    /// Loads a dropped file into `slot` of `node_id`, or the first slot there that takes it.
    pub fn drop_file_on_node(&mut self, path: &Path, node_id: &str, slot: Option<i32>) -> bool {
        self.drag_hover_target = None;

        let Some(kind) = dropped_resource_type(path) else {
            return false;
        };
        let Some(slot) = slot.or_else(|| self.resource_drop_slot_of(node_id, kind)) else {
            return false;
        };

        if self.send_dropped_resource(path, kind, Some((node_id, slot))) {
            self.client.set_toast(tr(if kind == "nam" {
                "app.loadedDroppedNamModel"
            } else {
                "app.loadedDroppedIr"
            }));
        }

        true
    }

    fn import_file_to_library(&mut self, path: &Path, kind: &str) {
        if self.send_dropped_resource(path, kind, None) {
            self.client.set_toast(tr(if kind == "nam" {
                "app.importedNamModelIntoLibrary"
            } else {
                "app.importedIrIntoLibrary"
            }));
        }
    }

    /// Files dropped where nothing took them: neither a chain block nor a resource slot.
    pub fn handle_dropped_files(&mut self, files: &[PathBuf]) {
        let lower = |p: &PathBuf| p.to_string_lossy().to_lowercase();

        if let Some(pack) = files.iter().find(|p| is_preset_pack(&lower(p))) {
            self.ask_import_preset_pack(pack.clone());
            return;
        }

        let paths = files.iter().map(|f| f.to_string_lossy());

        if paths
            .into_iter()
            .any(|f| crate::ui::tones_t3k::audio_search::take_dropped(self, &f))
        {
            return;
        }

        if crate::ui::library::folders::takes_files(self) {
            let mut rest = Vec::new();

            for f in files {
                match library_import_type(f) {
                    Some(kind) => self.import_file_to_library(f, kind),
                    None => rest.push(f),
                }
            }

            for f in rest {
                self.handle_dropped_file(&f.to_string_lossy());
            }

            return;
        }

        // Practice Tool and the riff library take audio before a block does.
        let audio_page =
            self.page == Page::Jam && matches!(self.jam_section, JamSection::PracticeTool | JamSection::RiffLibrary);
        let first_is_audio = files
            .first()
            .is_some_and(|f| lower(f).ends_with(".wav") || lower(f).ends_with(".flac"));
        let mut files = files;

        if !(audio_page && first_is_audio) && self.node_takes_files(&self.selected_node_id, files) {
            let node = self.selected_node_id.clone();
            self.drop_file_on_node(&files[0], &node, None);
            files = &files[1..];
        }

        for f in files {
            match f
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("nam") => self.import_file_to_library(f, "nam"),
                Some("ir") => self.import_file_to_library(f, "ir"),
                _ => self.handle_dropped_file(&f.to_string_lossy()),
            }
        }
    }

    /// Asks before importing a dropped preset pack, by its name (`handleDroppedPresetPack`).
    fn ask_import_preset_pack(&mut self, path: PathBuf) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let lower = name.to_lowercase();
        let session = lower.ends_with(".soundshed.preset")
            || lower.ends_with(".soundshed.presets")
            || std::fs::read(&path).is_ok_and(|b| zip_is_preset_archive(&b));
        let title = if lower.ends_with(".zip") {
            name[..name.len() - 4].to_string()
        } else {
            name
        };
        let message = if session {
            "presets.importPackIntoYourLocalLibrary"
        } else {
            "presets.importPackIntoYourLocal"
        };
        self.ask_confirm(
            tr("presets.presetPackDrop"),
            tr_args(message, &[("title", &title)]),
            tr("common.import2"),
            ConfirmAction::ImportPresetPack(path, session.then_some(title)),
        );
    }

    pub(super) fn import_preset_pack(&mut self, path: &Path) {
        self.proto.send(
            "importPresetArchiveFile",
            serde_json::json!({ "path": path.to_string_lossy() }),
        );
        self.client.set_toast(tr("app.importingPresetArchive"));
    }

    pub(super) fn start_preset_archive_session(&mut self, path: &Path) {
        match std::fs::read(path) {
            Ok(bytes) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.proto.send(
                    "startPresetArchiveSession",
                    serde_json::json!({ "fileName": name, "data": crate::protocol_ext::encode_base64(&bytes) }),
                );
                self.client.set_toast(tr("presets.loadingPresetArchiveSession"));
            }
            Err(e) => self
                .client
                .set_toast(tr_args("app.theFileCouldNotBe", &[("value", &e)])),
        }
    }

    /// Closes the question that is open. Turning down a preset archive's import offers it for
    /// this session only, as its question says.
    pub fn cancel_confirm(&mut self) {
        let question = self.confirm_modal.take();

        if question.as_ref().is_some_and(|q| q.save.is_some()) {
            self.stay_put();
        }

        let asked = question.map(|m| m.action);

        if let Some(ConfirmAction::ImportPresetPack(path, Some(title))) = asked {
            self.ask_confirm(
                tr("presets.useTemporarySession"),
                tr_args("presets.switchToTemporarySessionMode", &[("title", &title)]),
                tr("common.start"),
                ConfirmAction::StartArchiveSession(path),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ExposedResourceInfo;

    fn exposed(resource_type: &str, resource_index: i32) -> ExposedResourceInfo {
        ExposedResourceInfo {
            resource_type: resource_type.into(),
            resource_index,
            ..Default::default()
        }
    }

    #[test]
    fn a_composites_slots_go_by_their_order() {
        let info = EffectTypeInfo {
            exposed_resources: vec![exposed("nam", 0), exposed("ir", 0)],
            ..Default::default()
        };
        assert_eq!(slot_of(&info, "composite:x", "ir"), Some(1));
        assert_eq!(slot_of(&info, "composite:x", "nam"), Some(0));
        assert_eq!(slot_of(&info, "composite:x", "wasm"), None);
    }

    #[test]
    fn an_effect_numbers_its_own_slots() {
        let module = EffectTypeInfo {
            exposed_resources: vec![exposed("wasm", 0), exposed("nam", 1)],
            ..Default::default()
        };
        assert_eq!(slot_of(&module, "x", "nam"), Some(1));
        let amp = EffectTypeInfo {
            resource_type: "nam".into(),
            ..Default::default()
        };
        assert_eq!(slot_of(&amp, "x", "nam"), Some(0));
        assert_eq!(slot_of(&amp, "x", "ir"), None);
    }
}
