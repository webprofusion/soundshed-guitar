#![allow(dead_code)]

use crate::theme::argb;
use rune::{Color, Image, ImageCache, Pixels, Waker};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Embedded custom fonts from `core/nativeui/fonts/` so every theme (Inter, Archivo, Oswald, Fraunces)
/// renders identically to Nano Q and the WebView UI.
pub const EMBEDDED_FONTS: &[&[u8]] = &[
    include_bytes!("../../core/nativeui/fonts/Inter-Regular.ttf"),
    include_bytes!("../../core/nativeui/fonts/Inter-Medium.ttf"),
    include_bytes!("../../core/nativeui/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Archivo-Medium.ttf"),
    include_bytes!("../../core/nativeui/fonts/Archivo-SemiBold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Archivo-Bold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Archivo-ExtraBold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Oswald-Medium.ttf"),
    include_bytes!("../../core/nativeui/fonts/Oswald-SemiBold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Oswald-Bold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Fraunces-SemiBold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Fraunces-Bold.ttf"),
    include_bytes!("../../core/nativeui/fonts/Fraunces-ExtraBold.ttf"),
];

#[derive(Clone, Debug)]
pub struct CategoryPresentation {
    pub id: String,
    pub name: String,
    pub colour: Color,
    pub icon: String,
    pub equipment_image: String,
}

#[derive(Clone, Debug, Default)]
pub struct EffectEntry {
    pub icon: String,
    pub equipment_image: String,
}

#[derive(Clone, Debug)]
pub struct EffectPresentation {
    pub default_icon: String,
    pub default_node_class: String,
    pub category_order: Vec<String>,
    pub node_category_aliases: HashMap<String, String>,
    pub node_classes: HashMap<String, String>,
    pub categories: HashMap<String, CategoryPresentation>,
    pub effects_by_guid: HashMap<String, EffectEntry>,
}

impl Default for EffectPresentation {
    fn default() -> Self {
        Self {
            default_icon: "gear".to_string(),
            default_node_class: "utility".to_string(),
            category_order: Vec::new(),
            node_category_aliases: HashMap::new(),
            node_classes: HashMap::new(),
            categories: HashMap::new(),
            effects_by_guid: HashMap::new(),
        }
    }
}

fn parse_hex_color(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            let rgb = u32::from_str_radix(hex, 16).ok()?;
            return Some(argb(0xFF00_0000 | rgb));
        }
    }
    None
}

impl EffectPresentation {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(val) = serde_json::from_str::<Value>(&text) else {
            return Self::default();
        };
        let mut p = Self::default();
        if let Some(s) = val.get("defaultIcon").and_then(|v| v.as_str()) {
            p.default_icon = s.to_string();
        }
        if let Some(s) = val.get("defaultNodeClass").and_then(|v| v.as_str()) {
            p.default_node_class = s.to_string();
        }
        if let Some(arr) = val.get("categoryOrder").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    p.category_order.push(s.to_string());
                }
            }
        }
        if let Some(obj) = val.get("nodeCategoryAliases").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    p.node_category_aliases.insert(k.to_lowercase(), s.to_lowercase());
                }
            }
        }
        if let Some(obj) = val.get("nodeClasses").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    p.node_classes.insert(k.to_lowercase(), s.to_lowercase());
                }
            }
        }
        if let Some(obj) = val.get("categories").and_then(|v| v.as_object()) {
            for (id, c) in obj {
                let name = c.get("name").and_then(|v| v.as_str()).unwrap_or(id).to_string();
                let colour = c
                    .get("color")
                    .and_then(|v| v.as_str())
                    .and_then(parse_hex_color)
                    .unwrap_or(argb(0xFF808080));
                let icon = c.get("icon").and_then(|v| v.as_str()).unwrap_or("gear").to_string();
                let equipment_image = c
                    .get("equipmentImage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                p.categories.insert(
                    id.to_lowercase(),
                    CategoryPresentation {
                        id: id.to_lowercase(),
                        name,
                        colour,
                        icon,
                        equipment_image,
                    },
                );
            }
        }
        if let Some(obj) = val.get("effects").and_then(|v| v.as_object()) {
            for (guid, e) in obj {
                let icon = e.get("icon").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let equipment_image = e
                    .get("equipmentImage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                p.effects_by_guid.insert(guid.to_lowercase(), EffectEntry { icon, equipment_image });
            }
        }
        p
    }

    pub fn alias_category(&self, cat: &str) -> String {
        let lower = cat.to_lowercase();
        self.node_category_aliases
            .get(&lower)
            .cloned()
            .unwrap_or(lower)
    }

    pub fn node_class(&self, category: &str) -> &str {
        let aliased = self.alias_category(category);
        self.node_classes
            .get(&aliased)
            .map(|s| s.as_str())
            .unwrap_or(self.default_node_class.as_str())
    }

    pub fn category_colour(&self, category: &str) -> Color {
        let aliased = self.alias_category(category);
        self.categories
            .get(&aliased)
            .map(|c| c.colour)
            .unwrap_or(argb(0xFF97A1B4))
    }

    pub fn icon_for(&self, effect_type: &str, category: &str) -> String {
        if let Some(e) = self.effects_by_guid.get(&effect_type.to_lowercase()) {
            if !e.icon.is_empty() {
                return e.icon.clone();
            }
        }
        let aliased = self.alias_category(category);
        if let Some(c) = self.categories.get(&aliased) {
            if !c.icon.is_empty() {
                return c.icon.clone();
            }
        }
        self.default_icon.clone()
    }

    pub fn equipment_image(&self, effect_type: &str, category: &str) -> Option<String> {
        if let Some(e) = self.effects_by_guid.get(&effect_type.to_lowercase()) {
            if !e.equipment_image.is_empty() {
                return Some(e.equipment_image.clone());
            }
        }
        let aliased = self.alias_category(category);
        if let Some(c) = self.categories.get(&aliased) {
            if !c.equipment_image.is_empty() {
                return Some(c.equipment_image.clone());
            }
        }
        None
    }
}

/// Resolves the `core/ui` asset directory from the executable or workspace.
pub fn resolve_ui_asset_root() -> PathBuf {
    if let Ok(env_root) = std::env::var("SOUNDSHED_RUNE_ASSETS") {
        let p = PathBuf::from(env_root);
        if p.join("data/effect-presentation.json").exists() {
            return p;
        }
    }
    // An app bundle (nano-rune/ios/build.sh) carries the UI's files in `ui/` beside the executable.
    if let Some(bundled) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("ui"))) {
        if bundled.join("data/effect-presentation.json").exists() {
            return bundled;
        }
    }
    let candidates = [
        PathBuf::from("core/ui"),
        PathBuf::from("../core/ui"),
        PathBuf::from("../../core/ui"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../core/ui"),
    ];
    for c in candidates {
        if c.join("data/effect-presentation.json").exists() {
            return c.canonicalize().unwrap_or(c);
        }
    }
    PathBuf::from("core/ui")
}

/// Manages cached raster images (theme textures, equipment art, thumbnails) and SVG icons.
pub struct Assets {
    pub root: PathBuf,
    pub presentation: EffectPresentation,
    cache: ImageCache,
    images: RefCell<HashMap<String, Option<Image>>>,
    icons: RefCell<HashMap<String, Option<Image>>>,
    remote_images: RefCell<HashMap<String, Option<Image>>>,
    remote_in_flight: RefCell<HashSet<String>>,
    remote_pending: RefCell<Vec<String>>,
    remote_max_pt: RefCell<HashMap<String, f32>>,
    shell_svgs: HashMap<&'static str, String>,
}

impl Assets {
    pub fn new(root: PathBuf, waker: Waker) -> Self {
        let presentation = EffectPresentation::load(&root.join("data/effect-presentation.json"));
        let cache = ImageCache::new(waker);
        Self {
            root,
            presentation,
            cache,
            images: RefCell::new(HashMap::new()),
            icons: RefCell::new(HashMap::new()),
            remote_images: RefCell::new(HashMap::new()),
            remote_in_flight: RefCell::new(HashSet::new()),
            remote_pending: RefCell::new(Vec::new()),
            remote_max_pt: RefCell::new(HashMap::new()),
            shell_svgs: build_shell_svgs(),
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        self.cache = ImageCache::new(waker);
        self.images.borrow_mut().clear();
        self.icons.borrow_mut().clear();
        self.remote_images.borrow_mut().clear();
        self.remote_in_flight.borrow_mut().clear();
        self.remote_pending.borrow_mut().clear();
    }

    /// Loads a raster image relative to `core/ui/` (e.g. `images/equipment/amp.png` or `images/themes/...`),
    /// downscaled to keep RAM/VRAM usage low.
    pub fn image(&self, rel: &str) -> Option<Pixels> {
        self.image_sized(rel, 384.0, 1.5)
    }

    /// Loads a raster image relative to `core/ui/` scaled to at most `size_pt * scale` pixels.
    pub fn image_sized(&self, rel: &str, size_pt: f32, scale: f32) -> Option<Pixels> {
        if rel.is_empty() {
            return None;
        }
        let bucket = (size_pt * scale).round() as u32;
        let key = format!("{rel}@{bucket}");
        let mut map = self.images.borrow_mut();
        if let Some(entry) = map.get(&key) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let path = self.root.join(rel);
        let loaded = if path.exists() {
            let img = self.cache.file_scaled(&path, size_pt, scale);
            let _ = img.wait();
            Some(img)
        } else {
            None
        };
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Loads an arbitrary image file from an absolute path (for custom layout thumbnails/backgrounds).
    pub fn image_abs(&self, abs_path: &str) -> Option<Pixels> {
        self.image_abs_sized(abs_path, 1200.0)
    }

    /// Loads an arbitrary image file from an absolute path downscaled to `max_pt` (at 1.5x).
    pub fn image_abs_sized(&self, abs_path: &str, max_pt: f32) -> Option<Pixels> {
        if abs_path.is_empty() {
            return None;
        }
        let bucket = max_pt.round() as u32;
        let key = format!("abs:{abs_path}@{bucket}");
        let mut map = self.images.borrow_mut();
        if let Some(entry) = map.get(&key) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let path = Path::new(abs_path);
        let loaded = if path.exists() {
            let img = self.cache.file_scaled(path, max_pt, 1.5);
            let _ = img.wait();
            Some(img)
        } else {
            None
        };
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Decodes a `data:image/...;base64,...` URI (used by custom layout thumbnails) downscaled to `max_pt`.
    pub fn image_data_url(&self, cache_key: &str, data_url: &str, max_pt: f32) -> Option<Pixels> {
        if cache_key.is_empty() || data_url.is_empty() {
            return None;
        }
        let key = format!("data:{cache_key}");
        let mut map = self.images.borrow_mut();
        if let Some(entry) = map.get(&key) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let loaded = data_url.split_once(";base64,").and_then(|(_, b64)| {
            let bytes = decode_base64_inline(b64);
            if bytes.is_empty() {
                return None;
            }
            let img = self.cache.load_scaled(Arc::<[u8]>::from(bytes), max_pt, 1.5);
            let _ = img.wait();
            Some(img)
        });
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Returns cached pixels for a remote HTTP/HTTPS image URL, or queues a one-time async fetch
    /// via the engine HTTP bridge (drained in `AppState::poll_engine`).
    pub fn remote_image(&self, url: &str, max_pt: f32) -> Option<Pixels> {
        let url = url.trim();
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return None;
        }
        if let Some(entry) = self.remote_images.borrow().get(url) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let target_pt = max_pt.clamp(128.0, 768.0);
        {
            let mut mp = self.remote_max_pt.borrow_mut();
            let cur = mp.entry(url.to_string()).or_insert(target_pt);
            if target_pt > *cur {
                *cur = target_pt;
            }
        }
        let mut inflight = self.remote_in_flight.borrow_mut();
        if !inflight.contains(url) {
            inflight.insert(url.to_string());
            self.remote_pending.borrow_mut().push(url.to_string());
        }
        None
    }

    /// Drains remote image URLs queued during view construction so `AppState` can issue GETs.
    pub fn drain_pending_remote_urls(&self) -> Vec<String> {
        let mut q = self.remote_pending.borrow_mut();
        std::mem::take(&mut *q)
    }

    /// Decodes and caches bytes returned from a remote image fetch (or caches `None` on failure).
    pub fn insert_remote_image(&self, url: &str, bytes: Option<Vec<u8>>) {
        self.remote_in_flight.borrow_mut().remove(url);
        let max_pt = self
            .remote_max_pt
            .borrow()
            .get(url)
            .copied()
            .unwrap_or(384.0)
            .clamp(128.0, 768.0);
        let loaded = bytes.and_then(|b| {
            if b.is_empty() {
                return None;
            }
            let img = self.cache.load_scaled(Arc::<[u8]>::from(b), max_pt, 1.5);
            let _ = img.wait();
            Some(img)
        });
        self.remote_images.borrow_mut().insert(url.to_string(), loaded);
    }

    /// Loads a monochrome SVG icon (either built-in `ui-*` or `core/ui/images/icons/<name>.svg`),
    /// rasterized in white so `.pixels_tint(color)` tints it cleanly to any theme color.
    pub fn icon(&self, name: &str) -> Option<Pixels> {
        if name.is_empty() {
            return None;
        }
        let mut map = self.icons.borrow_mut();
        if let Some(entry) = map.get(name) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }
        let raw_svg = if let Some(s) = self.shell_svgs.get(name) {
            Some(s.clone())
        } else {
            let p = self.root.join("images/icons").join(format!("{name}.svg"));
            std::fs::read_to_string(&p).ok()
        };
        let size_pt = if name.starts_with("ui-im-") { 36.0 } else { 28.0 };
        let loaded = raw_svg.map(|svg| {
            let white_svg = prepare_tintable_svg(&svg);
            let img = self.cache.svg(Arc::<[u8]>::from(white_svg.into_bytes()), size_pt, 2.0);
            let _ = img.wait();
            img
        });
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(name.to_string(), loaded);
        px
    }
}

/// Ensures an SVG with `currentColor` (or default black strokes/fills) renders as crisp white
/// so Rune's `.pixels_tint(color)` multiplies it cleanly to any ink color.
fn prepare_tintable_svg(svg: &str) -> String {
    let mut s = svg.replace("currentColor", "#ffffff");
    // Ensure xmlns is present for usvg
    if !s.contains("xmlns=") {
        s = s.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1);
    }
    // Replace pure black strokes/fills in icon SVGs that don't use currentColor
    s = s
        .replace("stroke=\"#000\"", "stroke=\"#ffffff\"")
        .replace("stroke=\"#000000\"", "stroke=\"#ffffff\"")
        .replace("stroke=\"black\"", "stroke=\"#ffffff\"")
        .replace("fill=\"#000\"", "fill=\"#ffffff\"")
        .replace("fill=\"#000000\"", "fill=\"#ffffff\"")
        .replace("fill=\"black\"", "fill=\"#ffffff\"");
    // If an icon has neither fill nor stroke on <svg>, add fill="#ffffff" if no explicit stroke
    if !s.contains("stroke=") && !s.contains("fill=") {
        s = s.replacen("<svg ", "<svg fill=\"#ffffff\" ", 1);
    }
    s
}

fn stroke_svg(vb: &str, sw: f32, body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" fill="none" stroke="currentColor" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"##
    )
}

fn build_shell_svgs() -> HashMap<&'static str, String> {
    let mut m = HashMap::new();
    m.insert("ui-chain", stroke_svg("0 0 24 24", 1.8, r#"<rect x="2" y="9" width="5" height="6" rx="1.2"/><rect x="9.5" y="7" width="5" height="10" rx="1.2"/><rect x="17" y="9" width="5" height="6" rx="1.2"/><path d="M7 12h2.5M14.5 12H17"/>"#));
    m.insert("ui-effect", stroke_svg("0 0 24 24", 1.8, r#"<circle cx="12" cy="13.5" r="7"/><path d="M12 13.5 16 9.5"/><path d="M12 3v1.5M4.2 6.2l1.1 1.1M19.8 6.2l-1.1 1.1"/>"#));
    m.insert("ui-tones", stroke_svg("0 0 24 24", 1.8, r#"<path d="M9 17.5V5.5l11-2v12"/><circle cx="6.5" cy="17.5" r="2.5"/><circle cx="17.5" cy="15.5" r="2.5"/>"#));
    m.insert("ui-jam", stroke_svg("0 0 24 24", 1.8, r#"<path d="M4 17v-5a8 8 0 0 1 16 0v5"/><rect x="3" y="14" width="4.5" height="6.5" rx="1.5"/><rect x="16.5" y="14" width="4.5" height="6.5" rx="1.5"/>"#));
    m.insert("ui-pads", stroke_svg("0 0 24 24", 1.8, r#"<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>"#));
    m.insert("ui-gear", stroke_svg("0 0 24 24", 1.6, r#"<path d="M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7z"/><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.86l.03.03a2 2 0 0 1-2.83 2.83l-.03-.03A1.7 1.7 0 0 0 15 19.4a1.7 1.7 0 0 0-1 1.53V21a2 2 0 0 1-4 0v-.07a1.7 1.7 0 0 0-1-1.53 1.7 1.7 0 0 0-1.86.34l-.03.03a2 2 0 1 1-2.83-2.83l.03-.03A1.7 1.7 0 0 0 4.6 15a1.7 1.7 0 0 0-1.53-1H3a2 2 0 0 1 0-4h.07a1.7 1.7 0 0 0 1.53-1 1.7 1.7 0 0 0-.34-1.86l-.03-.03a2 2 0 1 1 2.83-2.83l.03.03A1.7 1.7 0 0 0 9 4.6 1.7 1.7 0 0 0 10 3.07V3a2 2 0 0 1 4 0v.07a1.7 1.7 0 0 0 1 1.53 1.7 1.7 0 0 0 1.86-.34l.03-.03a2 2 0 1 1 2.83 2.83l-.03.03A1.7 1.7 0 0 0 19.4 9c0 .46.17.9.46 1.24.3.33.74.53 1.21.56H21a2 2 0 0 1 0 4h-.07a1.7 1.7 0 0 0-1.53 1z"/>"#));
    m.insert("ui-prev", stroke_svg("0 0 24 24", 2.0, r#"<line x1="19" y1="12" x2="5" y2="12"/><polyline points="12 19 5 12 12 5"/>"#));
    m.insert("ui-next", stroke_svg("0 0 24 24", 2.0, r#"<line x1="5" y1="12" x2="19" y2="12"/><polyline points="12 5 19 12 12 19"/>"#));
    m.insert("ui-new", stroke_svg("0 0 24 24", 2.0, r#"<rect x="3" y="3" width="18" height="18" rx="4"/><line x1="12" y1="7" x2="12" y2="17"/><line x1="7" y1="12" x2="17" y2="12"/>"#));
    m.insert("ui-edit", stroke_svg("0 0 24 24", 2.0, r#"<path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>"#));
    m.insert("ui-pencil", stroke_svg("0 0 24 24", 2.0, r#"<path d="M17 3a2.83 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z"/>"#));
    m.insert("ui-save", stroke_svg("0 0 24 24", 2.0, r#"<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/>"#));
    m.insert("ui-save-as", stroke_svg("0 0 24 24", 2.0, r#"<path d="M19 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h7"/><line x1="18" y1="2" x2="18" y2="8"/><line x1="15" y1="5" x2="21" y2="5"/>"#));
    m.insert("ui-random", stroke_svg("0 0 24 24", 2.0, r#"<path d="M16 3h5v5"/><path d="M4 20L21 3"/><path d="M21 16v5h-5"/><path d="M15 15l6 6"/><path d="M4 4l5 5"/>"#));
    m.insert("ui-share", stroke_svg("0 0 24 24", 2.0, r#"<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><path d="M8.6 10.7l6.8-4.4"/><path d="M8.6 13.3l6.8 4.4"/>"#));
    m.insert("ui-more", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><circle cx="5" cy="12" r="1.75"/><circle cx="12" cy="12" r="1.75"/><circle cx="19" cy="12" r="1.75"/></svg>"#.to_string());
    m.insert("ui-caret", stroke_svg("0 0 24 24", 2.0, r#"<polyline points="6 9 12 15 18 9"/>"#));
    m.insert("ui-caret-up", stroke_svg("0 0 24 24", 2.0, r#"<polyline points="6 15 12 9 18 15"/>"#));
    m.insert("ui-chevron-down", stroke_svg("0 0 16 16", 1.75, r#"<path d="M3.5 5.75 8 10.25l4.5-4.5"/>"#));
    m.insert("ui-chevron-left", stroke_svg("0 0 24 24", 2.0, r#"<polyline points="15 6 9 12 15 18"/>"#));
    m.insert("ui-chevron-right", stroke_svg("0 0 24 24", 2.0, r#"<polyline points="9 6 15 12 9 18"/>"#));
    m.insert("ui-close", stroke_svg("0 0 24 24", 2.0, r#"<path d="M6 6l12 12M18 6L6 18"/>"#));
    m.insert("ui-plus", stroke_svg("0 0 24 24", 2.2, r#"<line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/>"#));
    m.insert("ui-heart", stroke_svg("0 0 24 24", 1.8, r#"<path d="M12 20.5s-7.5-4.7-9.2-9C1.5 8.1 3.7 5 7.2 5c2 0 3.7 1.1 4.8 2.7C13.1 6.1 14.8 5 16.8 5c3.5 0 5.7 3.1 4.4 6.5-1.7 4.3-9.2 9-9.2 9Z"/>"#));
    m.insert("ui-heart-filled", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M12 20.5s-7.5-4.7-9.2-9C1.5 8.1 3.7 5 7.2 5c2 0 3.7 1.1 4.8 2.7C13.1 6.1 14.8 5 16.8 5c3.5 0 5.7 3.1 4.4 6.5-1.7 4.3-9.2 9-9.2 9Z"/></svg>"#.to_string());
    m.insert("ui-undo", stroke_svg("0 0 24 24", 1.8, r#"<path d="M9 7 4 12l5 5"/><path d="M4 12h9a6 6 0 0 1 0 12h-1"/>"#));
    m.insert("ui-redo", stroke_svg("0 0 24 24", 1.8, r#"<path d="M15 7l5 5-5 5"/><path d="M20 12h-9a6 6 0 0 0 0 12h1"/>"#));
    m.insert("ui-swap", stroke_svg("0 0 24 24", 1.8, r#"<path d="M4 8h13l-3.5-3.5"/><path d="M20 16H7l3.5 3.5"/>"#));
    m.insert("ui-play", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="5 3 19 12 5 21 5 3"/></svg>"#.to_string());
    m.insert("ui-stop", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><rect x="6" y="6" width="12" height="12" rx="1.5"/></svg>"#.to_string());
    m.insert("ui-record", stroke_svg("0 0 24 24", 1.8, r#"<circle cx="12" cy="12" r="7"/>"#));
    m.insert("ui-loop", stroke_svg("0 0 24 24", 1.8, r#"<path d="M18.5 12a6.5 6.5 0 1 1-2-4.7"/><path d="M17 3.5v4h-4"/>"#));
    m.insert("ui-midi", stroke_svg("0 0 24 24", 1.8, r#"<circle cx="12" cy="12" r="9"/><path d="M10 20v-2h4v2"/><circle cx="7.5" cy="10.5" r="1.15" fill="currentColor"/><circle cx="9.6" cy="7.6" r="1.15" fill="currentColor"/><circle cx="12" cy="6.6" r="1.15" fill="currentColor"/><circle cx="14.4" cy="7.6" r="1.15" fill="currentColor"/><circle cx="16.5" cy="10.5" r="1.15" fill="currentColor"/>"#));
    m.insert("ui-repeat", stroke_svg("0 0 24 24", 1.6, r#"<path d="M7 6h9a4 4 0 0 1 0 8h-3"/><path d="M7 6L4 9l3 3"/><path d="M17 18H8a4 4 0 0 1 0-8h3"/><path d="M17 18l3-3-3-3"/>"#));
    // The WebView's Cards / List layout switch (sharing-panel.html).
    m.insert("ui-grid", stroke_svg("0 0 24 24", 1.8, r#"<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><rect x="13" y="13" width="7" height="7" rx="1.5"/>"#));
    m.insert("ui-list", stroke_svg("0 0 24 24", 1.8, r#"<path d="M9 6h11M9 12h11M9 18h11"/><circle cx="5" cy="6" r="1.2"/><circle cx="5" cy="12" r="1.2"/><circle cx="5" cy="18" r="1.2"/>"#));
    m.insert("ui-dot", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><circle cx="12" cy="12" r="7"/></svg>"#.to_string());
    m.insert("ui-camera", stroke_svg("0 0 24 24", 1.8, r#"<path d="M4 8h3l2-2.5h6L17 8h3a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1Z"/><circle cx="12" cy="13" r="3.5"/>"#));
    m.insert("ui-tuner", stroke_svg("0 0 24 24", 1.8, r#"<path d="M9 3v7a3 3 0 0 0 6 0V3"/><path d="M12 13v8"/>"#));
    m.insert("ui-metronome", stroke_svg("0 0 24 24", 1.8, r#"<path d="M9 3.5h6L19 20.5H5L9 3.5Z"/><path d="M10 7.5h4"/><path d="M12 8.5v7"/><path d="M12 10.5l2.75-1.75"/>"#));
    m.insert("ui-theme", stroke_svg("0 0 24 24", 1.8, r#"<path d="M12 3.5a8.5 8.5 0 0 0 0 17c1.2 0 1.9-.8 1.9-1.8 0-.5-.2-.9-.5-1.3-.3-.3-.5-.7-.5-1.2 0-1 .8-1.7 1.8-1.7h2.1a4.2 4.2 0 0 0 4.2-4.2C21 6.9 17 3.5 12 3.5Z"/><circle cx="7.6" cy="11.2" r="1.1"/><circle cx="10.4" cy="7.4" r="1.1"/><circle cx="15" cy="7.6" r="1.1"/>"#));
    m.insert("ui-out-speaker", stroke_svg("0 0 24 24", 2.0, r#"<path d="M4 9v6h4l5 4V5L8 9H4z"/><path d="M16.5 9.5c1.6 1 2.5 2.6 2.5 4.5s-.9 3.5-2.5 4.5"/>"#));
    m.insert("ui-out-muted", stroke_svg("0 0 24 24", 2.0, r#"<path d="M4 9v6h4l5 4V5L8 9H4z"/><path d="M5 5l14 14" stroke-width="2.2"/><path d="M16.5 9.5c1.6 1 2.5 2.6 2.5 4.5s-.9 3.5-2.5 4.5" opacity="0.25"/>"#));
    m.insert("ui-eq-bars", stroke_svg("0 0 24 24", 2.0, r#"<path d="M4 21v-7M12 21V3M20 21v-11"/>"#));
    m.insert("ui-wrap", stroke_svg("0 0 16 16", 1.5, r#"<path d="M2 3.5h12M2 8h9.25a2.25 2.25 0 0 1 0 4.5H7.5M9.25 10.75 7.5 12.5l1.75 1.75M2 12.5h3"/>"#));
    m.insert("ui-power", stroke_svg("0 0 24 24", 2.2, r#"<path d="M12 3v8"/><path d="M6.3 6.3a8 8 0 1 0 11.4 0"/>"#));
    m.insert("ui-check", stroke_svg("0 0 24 24", 2.4, r#"<polyline points="5 12 10 17 19 7"/>"#));
    m.insert("ui-search", stroke_svg("0 0 24 24", 2.0, r#"<circle cx="11" cy="11" r="7"/><line x1="20" y1="20" x2="16.2" y2="16.2"/>"#));
    m.insert("ui-eye", stroke_svg("0 0 24 24", 1.8, r#"<path d="M2 12s3.8-6.5 10-6.5S22 12 22 12s-3.8 6.5-10 6.5S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>"#));
    m.insert("ui-download", stroke_svg("0 0 24 24", 1.9, r#"<path d="M12 4v11"/><polyline points="7 11 12 16 17 11"/><path d="M4 19h16"/>"#));
    m.insert("ui-external", stroke_svg("0 0 24 24", 1.9, r#"<path d="M14 4h6v6"/><path d="M10 14 20 4"/><path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>"#));
    m.insert("ui-verified", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M12 2l2.4 2.1 3.2-.3.9 3.1 2.8 1.5-.8 3.1.8 3.1-2.8 1.5-.9 3.1-3.2-.3L12 22l-2.4-2.1-3.2.3-.9-3.1-2.8-1.5.8-3.1-.8-3.1 2.8-1.5.9-3.1 3.2.3L12 2zm-1.1 13.6l5.3-5.3-1.4-1.4-3.9 3.9-1.8-1.8-1.4 1.4 3.2 3.2z"/></svg>"#.to_string());
    m.insert("ui-waveform", stroke_svg("0 0 24 24", 2.0, r#"<path d="M3 12h2M7 8v8M11 5v14M15 9v6M19 11v2M21 12h0"/>"#));
    m.insert("ui-globe", stroke_svg("0 0 24 24", 1.8, r#"<circle cx="12" cy="12" r="9"/><path d="M3.6 9h16.8M3.6 15h16.8"/><path d="M12 3a13 13 0 0 1 0 18M12 3a13 13 0 0 0 0 18"/>"#));
    m.insert("ui-refresh", stroke_svg("0 0 24 24", 1.9, r#"<path d="M20 11a8 8 0 1 0-2.3 5.7"/><polyline points="20 4 20 11 13 11"/>"#));
    m.insert("ui-trash", stroke_svg("0 0 24 24", 2.0, r#"<path d="M3 6h18"/><path d="M8 6V4h8v2"/><path d="M19 6l-1 14H6L5 6"/><path d="M10 11v6M14 11v6"/>"#));
    m.insert("ui-gauge", stroke_svg("0 0 24 24", 1.8, r#"<path d="M4.5 16.5a8.5 8.5 0 1 1 15 0"/><path d="M12 13l4-4"/><circle cx="12" cy="13" r="1.3" fill="currentColor"/>"#));
    m.insert("ui-input-jack", stroke_svg("0 0 24 24", 1.8, r#"<path d="M14.5 6.5 17.5 9.5"/><path d="m6 18 3-3 8-8a2.1 2.1 0 0 0-3-3l-8 8-3 3"/><path d="M5 19l-1 1"/>"#));
    m.insert("ui-folder", stroke_svg("0 0 24 24", 1.8, r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/>"#));
    m.insert("ui-star", stroke_svg("0 0 24 24", 1.8, r#"<polygon points="12 2.5 14.9 8.4 21.4 9.3 16.7 13.9 17.8 20.4 12 17.3 6.2 20.4 7.3 13.9 2.6 9.3 9.1 8.4 12 2.5"/>"#));
    m.insert("ui-star-filled", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="none"><polygon points="12 2.5 14.9 8.4 21.4 9.3 16.7 13.9 17.8 20.4 12 17.3 6.2 20.4 7.3 13.9 2.6 9.3 9.1 8.4 12 2.5"/></svg>"#.to_string());
    m.insert("ui-clock", stroke_svg("0 0 24 24", 1.8, r#"<circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15.5 14"/>"#));
    m.insert("ui-sliders", stroke_svg("0 0 24 24", 1.8, r#"<line x1="4" y1="6" x2="20" y2="6"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="18" x2="20" y2="18"/><circle cx="9" cy="6" r="2" fill="currentColor"/><circle cx="15" cy="12" r="2" fill="currentColor"/><circle cx="11" cy="18" r="2" fill="currentColor"/>"#));
    // Input mode routing diagrams (30x20 viewBox, identical to core/ui/ts/inputModeIcons.ts)
    let im_open = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">"##;
    let in_1 = r##"<circle cx="3" cy="5" r="2.2" fill="currentColor" stroke="none"/>"##;
    let in_2 = r##"<circle cx="3" cy="15" r="2.2" fill="currentColor" stroke="none"/>"##;
    let in_1_unused = r##"<circle cx="3" cy="5" r="1.7" stroke-width="1.3" opacity="0.4"/>"##;
    let in_2_unused = r##"<circle cx="3" cy="15" r="1.7" stroke-width="1.3" opacity="0.4"/>"##;
    let in_centre = r##"<circle cx="3" cy="10" r="2.2" fill="currentColor" stroke="none"/><path d="M5.2 10h6.3"/>"##;
    let from_1 = r##"<path d="M5.2 5c3.3 0 3 5 6.3 5"/>"##;
    let from_2 = r##"<path d="M5.2 15c3.3 0 3-5 6.3-5"/>"##;
    let mono_chain = r##"<rect x="11.5" y="6.5" width="7" height="7" rx="1.8"/><path d="M18.5 10c2.6 0 2.6-5 5.2-5H27M18.5 10c2.6 0 2.6 5 5.2 5H27"/>"##;
    let lanes = r##"<path d="M5.2 5h6.3M18.5 5H27M5.2 15h6.3M18.5 15H27"/>"##;
    let stereo_chain = r##"<rect x="11.5" y="1.5" width="7" height="17" rx="2"/>"##;
    let dual_chains = r##"<rect x="11.5" y="1.5" width="7" height="7" rx="1.8"/><rect x="11.5" y="11.5" width="7" height="7" rx="1.8"/>"##;
    m.insert("ui-im-mono1", format!("{im_open}{in_1}{in_2_unused}{from_1}{mono_chain}</svg>"));
    m.insert("ui-im-mono2", format!("{im_open}{in_1_unused}{in_2}{from_2}{mono_chain}</svg>"));
    m.insert("ui-im-monoSum", format!("{im_open}{in_1}{in_2}{from_1}{from_2}{mono_chain}</svg>"));
    m.insert("ui-im-stereo", format!("{im_open}{in_1}{in_2}{lanes}{stereo_chain}</svg>"));
    m.insert("ui-im-dualMono", format!("{im_open}{in_1}{in_2}{lanes}{dual_chains}</svg>"));
    m.insert("ui-im-mono", format!("{im_open}{in_centre}{mono_chain}</svg>"));
    m
}

fn decode_base64_inline(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((s.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\r' | b'\n' | b'\t' => continue,
            _ => continue,
        };
        buf = (buf << 6) | (v as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}
