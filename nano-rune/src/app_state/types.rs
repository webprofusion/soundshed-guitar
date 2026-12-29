use super::*;

macro_rules! define_tab_enum {
    ($name:ident { $($variant:ident = $idx:expr),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        #[repr(usize)]
        pub enum $name {
            #[default]
            $($variant = $idx,)+
        }

        impl $name {
            pub const fn as_usize(self) -> usize {
                self as usize
            }

            pub fn from_usize_clamped(v: usize) -> Self {
                const ALL: &[$name] = &[$($name::$variant),+];
                ALL[v.min(ALL.len() - 1)]
            }
        }
    };
}

define_tab_enum!(PresetChooserTab {
    Presets = 0,
    MultiRig = 1,
});

define_tab_enum!(InputLevellingTab {
    Levelling = 0,
    PickupMatch = 1,
});

define_tab_enum!(MidiModalTab {
    Mappings = 0,
    Keyboard = 1,
    MidiLog = 2,
});

define_tab_enum!(TonesTab {
    Community = 0,
    YourPresets = 1,
    Tone3000 = 2,
    Library = 3,
});

define_tab_enum!(CommunitySection {
    Presets = 0,
    Packs = 1,
    Installed = 2,
    MyContent = 3,
    Review = 4,
});

impl CommunitySection {
    pub const fn wire_key(self) -> &'static str {
        match self {
            Self::Presets => "items",
            Self::Packs => "packs",
            Self::Installed => "installed",
            Self::MyContent => "mine",
            Self::Review => "review",
        }
    }
}

define_tab_enum!(T3kMode {
    Discover = 0,
    Search = 1,
    Audio = 2,
    Favorites = 3,
});

define_tab_enum!(ResourcePickerTab {
    Library = 0,
    Tone3000 = 1,
});

define_tab_enum!(RpT3kMode {
    Browse = 0,
    ByAudio = 1,
    Favorites = 2,
});

define_tab_enum!(RpT3kDetailTab {
    Models = 0,
    Details = 1,
});

define_tab_enum!(JamSection {
    BackingTracks = 0,
    ScaleGuide = 2,
    RiffLibrary = 3,
    PracticeTool = 4,
});

define_tab_enum!(PracticeTab {
    Loops = 0,
    Tablature = 1,
    StemsAndBeat = 2,
    Links = 3,
});

define_tab_enum!(RiffFilter {
    All = 0,
    Favorites = 1,
    Unused = 2,
});

define_tab_enum!(SettingsTab {
    General = 0,
    AudioMidi = 1,
    DspPerf = 2,
    Ui = 3,
    Help = 4,
});

define_tab_enum!(PerfSubTab {
    Processing = 0,
    Diagnostics = 1,
});

define_tab_enum!(UiSubTab {
    Interface = 0,
    Features = 1,
});

#[derive(Clone, Debug)]
pub enum PendingPresetAction {
    LoadPreset(String),
    LoadPresetWithScene(String, String),
    /// Loads a saved preset, on a scene when one is given, and plays the demo through it.
    AuditionPreset(String, String),
    PreviewCommunityItem(String, String),
    StepPreset(i32),
    RandomPreset,
    NewPreset(String),
    TrailNav(usize),
    LoadComposite(String),
    /// Open a composite in the chain to edit it, and its properties too when set.
    EditComposite(String, bool),
    CloneComposite(String),
    NewComposite,
    SelectSetlistCursor(usize),
    /// Play a dropped archive's presets for this session only.
    StartArchiveSession(PathBuf),
}

/// The payload a Models & IRs row carries while dragged onto the chain.
#[derive(Clone, Debug, Default)]
pub struct LibraryResourceDrag {
    pub resource_type: String,
    pub library_id: String,
    pub file_path: String,
    pub name: String,
    pub category: String,
    pub indexed_only: bool,
    /// A TONE3000 tone and the model of it to import on the drop; none when its models are still
    /// to be fetched.
    pub remote: Option<Box<(crate::model_ext::Tone3000Tone, Option<crate::model_ext::Tone3000Model>)>>,
}

/// The payload a Your Presets card carries while dragged onto a setlist pad.
#[derive(Clone, Debug)]
pub struct PresetDrag {
    pub preset_id: String,
    pub name: String,
}

/// A row of the IR Cabinet's IR list, dragged onto IR A or IR B.
#[derive(Clone, Debug)]
pub struct IrListDrag {
    pub id: String,
    pub name: String,
}

/// Payload for dragging an assigned setlist pad onto another pad to move/swap it.
#[derive(Clone, Debug)]
pub struct SetlistPadDrag {
    pub bank_id: String,
    pub from_index: usize,
    pub preset_id: String,
    pub name: String,
}

/// Models & IRs audition (WebView signalPath/resourceAudition.ts): ▶ loads a row into its node,
/// and a bar keeps it, puts back what was there, or steps to the list's neighbours.
#[derive(Clone, Debug)]
pub struct AuditionState {
    pub preset_id: String,
    pub node_id: String,
    pub node_label: String,
    pub resource_type: String,
    /// What the slot held before the first listen; an empty id and path is an empty slot.
    pub original: crate::model::ResourceRef,
    pub current_key: String,
    pub current_name: String,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    /// Load, or start on, another preset; the changes of those playing are saved or let go.
    Preset(PendingPresetAction),
    /// Open the bug reports page (the beta notice).
    ReportBug,
    /// Download these missing TONE3000 models again, under their library ids.
    DownloadMissingModels(Vec<crate::model_ext::MissingResource>),
    DeletePreset(String),
    DeleteScene(String),
    DeleteRiff(String),
    DeletePracticeProject(String),
    DeletePracticeLink(String),
    OverwritePracticeProject,
    BrowsePracticeFile,
    LoadPracticeFile(String),
    DeleteFolder(String),
    /// What Tones > Library and the model/IR dialog ask before.
    Library(crate::ui::library::actions::LibraryAction),
    /// Take a model/IR folder (by path) off the library's list; its files stay on disk.
    RemoveLibraryFolder(String),
    /// A saved library filter, by name.
    DeleteSavedFilter(String),
    DeleteLibraryResource(String, String), // (resource_type, resource_id)
    DeleteSetlistBank(String),
    ClearSetlistPad(String, usize),
    /// Take a preset just put on an empty pad off again: (bank_id, index, preset_id).
    UndoFillPad(String, usize, String),
    OverwriteSetlistPad(String, usize, String, String), // (bank_id, index, preset_id, preset_name)
    ClearLooper,
    LoadLooperProject(String),
    DeleteLooperProject(String),
    DeleteCommunityItem(bool, String), // (is_pack, id)
    /// Yes to a question of a tone sharing job (`app_state/sharing`).
    SharingYes,
    /// A moderator turns down an item or pack, saying why.
    RejectShared(bool, String), // (is_pack, id)
    UninstallCommunityPack(String, String), // (id, title)
    DeleteBlend(String),
    DeleteComposite(String),
    DeleteLayout(String, String, String), // (effect_type, layout_id, blend_id)
    DeleteCustomEffect(String),
    DeleteEffectPreset(String, String),            // (effect_type, preset_id)
    OverwriteEffectPreset(String, String, String), // (effect_type, name, node_id)
    DeleteInputLevellingProfile(String),
    Noop,
    RenamePresetFolder(String),
    /// Make a folder in this one ("" for the top); the name comes from the prompt.
    NewPresetFolder(String),
    DeleteMultiRigPreset(String),
    DeleteScaleProgression(String),
    DeleteMidiSlot(String),
    DeleteLooperLayer(String),
    DiscardBlendEditor,
    /// Save the open blend as one for each voicing its models have.
    SplitBlendVoicings,
    DiscardCompositeEditor,
    DiscardLayoutDesigner,
    ResetLayoutDesigner,
    /// Leave composite editing, dropping what was not saved.
    ExitCompositeEdit,
    /// Close New Riff over a take that was not saved.
    DiscardRiffTake,
    /// Close a dialog, dropping what was changed in it.
    DropForm(super::OpenForm),
    /// Take a rig with unsaved edits out of the Multi-Rig mix.
    RemoveRig(String),
    /// Close the Standalone, which asked first.
    CloseApp,
    /// A dropped preset pack.
    ImportPresetPack(PathBuf),
    StartArchiveSession(PathBuf),
}

impl ConfirmAction {
    /// Whether it takes something away for good; its button is drawn as a warning.
    pub fn is_destructive(&self) -> bool {
        if let Self::Library(a) = self {
            return a.is_destructive();
        }

        !matches!(
            self,
            Self::ReportBug
                | Self::Preset(_)
                | Self::DownloadMissingModels(..)
                | Self::OverwriteSetlistPad(..)
                | Self::OverwriteEffectPreset(..)
                | Self::OverwritePracticeProject
                | Self::BrowsePracticeFile
                | Self::LoadPracticeFile(_)
                | Self::LoadLooperProject(..)
                | Self::RenamePresetFolder(..)
                | Self::NewPresetFolder(..)
                | Self::SharingYes
                | Self::ExitCompositeEdit
                | Self::DiscardRiffTake
                | Self::DropForm(_)
                | Self::RemoveRig(_)
                | Self::CloseApp
                | Self::ImportPresetPack(..)
                | Self::StartArchiveSession(..)
                | Self::SplitBlendVoicings
                | Self::Noop
        )
    }
}

#[derive(Clone, Debug)]
pub struct ConfirmModalState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
    pub danger: bool,
    /// What Save keeps, when it is asked about work not saved: `action` is Don't save then.
    pub save: Option<super::SaveFirst>,
    /// The other button, and what it does. None is Cancel, which does nothing.
    pub other: Option<(String, ConfirmAction)>,
    /// A second way on, between Cancel and the main button.
    pub also: Option<(String, ConfirmAction)>,
    pub prompt: Option<(String, TextEdit)>,
}

impl ConfirmModalState {
    /// What is typed in the prompt.
    pub fn typed(&self) -> String {
        self.prompt
            .as_ref()
            .map(|(_, edit)| edit.text.trim().to_string())
            .unwrap_or_default()
    }

    /// A name asked for has to be there. A moderator's reason is optional.
    pub fn can_confirm(&self) -> bool {
        self.prompt.is_none() || matches!(self.action, ConfirmAction::RejectShared(..)) || !self.typed().is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct KnobValueEdit {
    pub key: String,
    pub edit: TextEdit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqHandleKind {
    Main,
    QLeft,
    QRight,
}

#[derive(Clone, Debug)]
pub struct EqDragState {
    /// Which EQ, as `eq_picked_bands` names them.
    pub eq: String,
    pub band_idx: usize,
    pub kind: EqHandleKind,
    pub start_x: f32,
    pub start_y: f32,
    /// Past a tap's wobble: a tap picks a band and changes nothing.
    pub moved: bool,
    pub tooltip: String,
}

/// One entry of a [`DropdownMenu`]: a pickable row, or a group heading when `header` is set.
#[derive(Clone, Debug, Default)]
pub struct DropdownItem {
    pub label: String,
    pub header: bool,
    /// A fact under the items, in its own words and small.
    pub note: bool,
    pub selected: bool,
    pub disabled: bool,
    pub icon: Option<String>,
    /// A count or a word at the end of the line.
    pub subtitle: Option<String>,
}

impl DropdownItem {
    pub fn new(label: impl Into<String>, selected: bool) -> Self {
        Self {
            label: label.into(),
            header: false,
            note: false,
            selected,
            disabled: false,
            icon: None,
            subtitle: None,
        }
    }
    pub fn header(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            header: true,
            note: false,
            selected: false,
            disabled: false,
            icon: None,
            subtitle: None,
        }
    }
    pub fn note(label: impl Into<String>) -> Self {
        Self {
            note: true,
            ..Self::header(label)
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn is_pickable(&self) -> bool {
        !self.header && !self.disabled
    }
}

pub type DropdownPickFn = std::rc::Rc<dyn Fn(&mut AppState, usize)>;

/// The open list of a `widgets::dropdown` (the WebView's `<select>`), drawn above everything,
/// under its trigger. `on_pick` gets the index into `items`.
pub struct DropdownMenu {
    pub key: String,
    pub anchor: [f32; 4],
    pub items: Vec<DropdownItem>,
    pub highlighted: Option<usize>,
    pub on_pick: DropdownPickFn,
}

impl DropdownMenu {
    pub fn initial_highlight(items: &[DropdownItem]) -> Option<usize> {
        items
            .iter()
            .position(|it| it.selected && it.is_pickable())
            .or_else(|| items.iter().position(|it| it.is_pickable()))
    }

    pub fn move_highlight(&mut self, delta: isize) {
        let pickable: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.is_pickable().then_some(i))
            .collect();

        if pickable.is_empty() {
            self.highlighted = None;
            return;
        }

        let cur_pos = self.highlighted.and_then(|h| pickable.iter().position(|&i| i == h));

        let next_pos = match cur_pos {
            Some(pos) => ((pos as isize + delta).rem_euclid(pickable.len() as isize)) as usize,
            None => {
                if delta >= 0 {
                    0
                } else {
                    pickable.len() - 1
                }
            }
        };

        self.highlighted = Some(pickable[next_pos]);
    }

    pub fn jump_first(&mut self) {
        self.highlighted = self.items.iter().position(|it| it.is_pickable());
    }

    pub fn jump_last(&mut self) {
        self.highlighted = self.items.iter().rposition(|it| it.is_pickable());
    }

    pub fn jump_typeahead(&mut self, ch: char) -> bool {
        let lower = ch.to_ascii_lowercase();
        let n = self.items.len();

        if n == 0 {
            return false;
        }

        let start = self.highlighted.map(|h| (h + 1) % n).unwrap_or(0);

        for offset in 0..n {
            let idx = (start + offset) % n;
            let it = &self.items[idx];

            if it.is_pickable() && it.label.chars().next().is_some_and(|c| c.to_ascii_lowercase() == lower) {
                self.highlighted = Some(idx);
                return true;
            }
        }

        false
    }
}

/// Top-level application state owned by Rune's `Runtime<AppState>`.
#[derive(Default)]
pub struct PracticeTabSync {
    pub viewport: Option<[f32; 4]>,
    pub scroll_viewport: Option<[f32; 4]>,
    pub last_bounds_sig: String,
    pub last_loaded_gen: u64,
    pub last_track_idx: usize,
    pub last_staves: String,
    pub last_pos_ms: i64,
    pub last_playing: bool,
    /// The open score's sync points, as `syncPoints.ts` keeps them; null with none.
    pub points: serde_json::Value,
    /// The points the page has.
    pub last_points: serde_json::Value,
}

pub struct BlendEditorState {
    pub open: bool,
    /// The blend to open; setting it and `open` is enough, the editor's poll does the rest.
    pub draft: crate::model_ext::BlendDefinition,
    /// The node it is opened from; empty when it is not.
    pub node_id: String,
    pub name: TextEdit,
    pub edit: Option<Box<crate::ui::designers::BlendEdit>>,
}

impl Default for BlendEditorState {
    fn default() -> Self {
        Self {
            open: false,
            draft: crate::model_ext::BlendDefinition::default(),
            node_id: String::new(),
            name: TextEdit::new(""),
            edit: None,
        }
    }
}

pub struct CompositeEditorState {
    pub open: bool,
    pub id: String,
    pub name: TextEdit,
    pub category: String,
    pub desc: TextEdit,
    pub author: TextEdit,
    pub tags: TextEdit,
    pub show_advanced: bool,
    pub params: Vec<crate::model_ext::CompositeExposedParam>,
    pub resources: Vec<crate::model_ext::CompositeExposedResource>,
    /// The rows' fields while they are typed in.
    pub cells: std::collections::HashMap<String, LayoutField>,
    /// Whether this is the composite open in the chain, whose changes go to the engine as they
    /// are made; else nothing changes until it is saved.
    pub live: bool,
    /// The composite as the engine last had it, or as the editor opened.
    pub synced: crate::model_ext::CompositeDefinition,
    /// The newest change not sent yet, and when it was made.
    pub changing: Option<(crate::model_ext::CompositeDefinition, std::time::Instant)>,
}

impl Default for CompositeEditorState {
    fn default() -> Self {
        Self {
            open: false,
            id: String::new(),
            name: TextEdit::new(""),
            category: "channel".to_string(),
            desc: TextEdit::new(""),
            author: TextEdit::new(""),
            tags: TextEdit::new(""),
            show_advanced: false,
            params: Vec::new(),
            resources: Vec::new(),
            cells: std::collections::HashMap::new(),
            live: false,
            synced: crate::model_ext::CompositeDefinition::default(),
            changing: None,
        }
    }
}

/// What the layout designer has picked to edit: the layout itself, or an element by its place in
/// its list in the layout's JSON.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutPick {
    #[default]
    Layout,
    Control(usize),
    Label(usize),
    Overlay(usize),
    Background(usize),
}

/// Takes what was typed or picked.
pub type LayoutTextCommit = std::rc::Rc<dyn Fn(&mut AppState, &str)>;

/// A property field while it is typed in; the layout changes when it is committed.
pub struct LayoutField {
    pub edit: TextEdit,
    pub was: String,
    pub commit: LayoutTextCommit,
}

/// A picture being chosen from the image library.
#[derive(Clone)]
pub struct LayoutImagePick {
    pub current: String,
    pub apply: LayoutTextCommit,
}

pub struct LayoutDesignerState {
    pub open: bool,
    /// The layout as a save would write it. Every edit changes this and nothing else, so what the
    /// designer does not know stays as it came.
    pub doc: serde_json::Value,
    /// `doc` as it was opened or last saved, to tell whether anything changed.
    pub saved_doc: serde_json::Value,
    /// What the layout is called when its name is left empty.
    pub fallback_name: String,
    pub title: String,
    pub preview: bool,
    /// The panel size shown by "Preview at panel size".
    pub size_preview: Option<usize>,
    pub zoom: f32,
    pub show_grid: bool,
    pub selected: LayoutPick,
    /// Drawn sizes in the layout's pixels, for aligning; and the canvas's width as measured.
    pub sizes: std::collections::HashMap<LayoutPick, [f32; 2]>,
    pub canvas_w: f32,
    /// Physical pixels to a point, of the screen the designer is on.
    pub pixel_ratio: f32,
    pub fields: std::collections::HashMap<String, LayoutField>,
    /// The colour field whose sliders show.
    pub colour_open: String,
    /// The text label edited on the canvas.
    pub label_edit: Option<(usize, TextEdit)>,
    pub copied_label: Option<serde_json::Value>,
    pub image_pick: Option<LayoutImagePick>,
    pub image_category: String,
    /// The Browse request whose image is awaited, and where it goes.
    pub image_browse: Option<(String, LayoutTextCommit)>,
    pub undo: Vec<serde_json::Value>,
    pub redo: Vec<serde_json::Value>,
    /// The last edit's name and time: a run of the same edit is one undo step.
    pub last_edit: Option<(String, std::time::Instant)>,
    /// The layout as a drag found it.
    pub drag_from: Option<serde_json::Value>,
    /// Set while the thumbnail of a layout being saved is drawn.
    pub thumbnail_since: Option<std::time::Instant>,
    /// When its pictures were first found read, and whether it has been asked for.
    pub thumbnail_read: Option<std::time::Instant>,
    pub thumbnail_asked: bool,
    /// When the save went to the engine, whose answer closes the designer.
    pub save_sent: Option<std::time::Instant>,
    pub saving: bool,
    pub save_error: String,
    /// The effect's model and IR slots, for the controls that place one.
    pub resource_slots: Vec<crate::layouts::LayoutResourceSlot>,
    /// The effect the designer was opened from, which shows the layout once it is saved, and the
    /// preset that was open.
    pub shown_on: Option<(crate::model::GraphNode, String)>,
}

impl Default for LayoutDesignerState {
    fn default() -> Self {
        Self {
            open: false,
            doc: serde_json::json!({}),
            saved_doc: serde_json::Value::Null,
            fallback_name: String::new(),
            title: String::new(),
            preview: false,
            size_preview: None,
            zoom: 1.0,
            show_grid: true,
            selected: LayoutPick::Layout,
            sizes: std::collections::HashMap::new(),
            canvas_w: 0.0,
            pixel_ratio: 1.0,
            fields: std::collections::HashMap::new(),
            colour_open: String::new(),
            label_edit: None,
            copied_label: None,
            image_pick: None,
            image_category: "all".to_string(),
            image_browse: None,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
            drag_from: None,
            thumbnail_since: None,
            thumbnail_read: None,
            thumbnail_asked: false,
            save_sent: None,
            saving: false,
            save_error: String::new(),
            resource_slots: Vec::new(),
            shown_on: None,
        }
    }
}

pub struct WasmDesignerState {
    pub open: bool,
    pub node_id: String,
    pub name: TextEdit,
    pub category: String,
    pub desc: TextEdit,
    pub tags: TextEdit,
}

impl Default for WasmDesignerState {
    fn default() -> Self {
        Self {
            open: false,
            node_id: String::new(),
            name: TextEdit::new(tr("app.customWasmEffect")),
            category: "utility".to_string(),
            desc: TextEdit::new(""),
            tags: TextEdit::new(""),
        }
    }
}
