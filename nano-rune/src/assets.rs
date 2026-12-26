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
    pub default_blend_category: String,
    pub category_order: Vec<String>,
    pub node_category_aliases: HashMap<String, String>,
    pub blend_categories: HashMap<String, String>,
    pub node_classes: HashMap<String, String>,
    pub categories: HashMap<String, CategoryPresentation>,
    pub effects_by_guid: HashMap<String, EffectEntry>,
}

impl Default for EffectPresentation {
    fn default() -> Self {
        Self {
            default_icon: "gear".to_string(),
            default_node_class: "utility".to_string(),
            default_blend_category: "blend".to_string(),
            category_order: Vec::new(),
            node_category_aliases: HashMap::new(),
            blend_categories: HashMap::new(),
            node_classes: HashMap::new(),
            categories: HashMap::new(),
            effects_by_guid: HashMap::new(),
        }
    }
}

fn parse_hex_color(s: &str) -> Option<Color> {
    let s = s.trim();

    if let Some(hex) = s.strip_prefix('#')
        && hex.len() == 6
    {
        let rgb = u32::from_str_radix(hex, 16).ok()?;
        return Some(argb(0xFF00_0000 | rgb));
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

        if let Some(s) = val.get("defaultBlendCategory").and_then(|v| v.as_str()) {
            p.default_blend_category = s.to_lowercase();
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

        if let Some(obj) = val.get("blendCategories").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    p.blend_categories.insert(k.to_lowercase(), s.to_lowercase());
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
            for (entry_key, e) in obj {
                let icon = e.get("icon").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let equipment_image = e
                    .get("equipmentImage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                // effect-presentation.json keys entries by EffectGuids constant name (e.g.
                // "kDynamicsGate") with the actual UUID inside "guid". Index by guid first so
                // lookups by node.node_type match every built-in effect.
                let guid_key = e
                    .get("guid")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(entry_key.as_str())
                    .to_lowercase();
                p.effects_by_guid
                    .insert(guid_key, EffectEntry { icon, equipment_image });
            }
        }

        p
    }

    pub fn alias_category(&self, cat: &str) -> String {
        let lower = cat.to_lowercase();
        self.node_category_aliases.get(&lower).cloned().unwrap_or(lower)
    }

    pub fn blend_category(&self, cat: &str) -> String {
        let lower = cat.trim().to_lowercase();
        self.blend_categories
            .get(&lower)
            .cloned()
            .unwrap_or_else(|| self.default_blend_category.clone())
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
        let canon = crate::model::canonical_effect_type(effect_type);

        if let Some(e) = self.effects_by_guid.get(&canon.to_lowercase())
            && !e.icon.is_empty()
        {
            return e.icon.clone();
        }

        let aliased = self.alias_category(category);

        if let Some(c) = self.categories.get(&aliased)
            && !c.icon.is_empty()
        {
            return c.icon.clone();
        }

        self.default_icon.clone()
    }

    pub fn equipment_image(&self, effect_type: &str, category: &str) -> Option<String> {
        let canon = crate::model::canonical_effect_type(effect_type);

        if let Some(e) = self.effects_by_guid.get(&canon.to_lowercase())
            && !e.equipment_image.is_empty()
        {
            return Some(e.equipment_image.clone());
        }

        let aliased = self.alias_category(category);

        if let Some(c) = self.categories.get(&aliased)
            && !c.equipment_image.is_empty()
        {
            return Some(c.equipment_image.clone());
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
    if let Some(bundled) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("ui")))
        && bundled.join("data/effect-presentation.json").exists()
    {
        return bundled;
    }

    let candidates = [
        PathBuf::from("core/ui"),
        PathBuf::from("../core/ui"),
        PathBuf::from("../../core/ui"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../core/ui"),
    ];

    for c in candidates {
        if c.join("data/effect-presentation.json").exists() {
            // Not canonicalize(): on Windows that gives a `\\?\` path, and WebView2 then serves
            // nothing from a mapped folder's subfolders (the tab page's music font).
            return std::path::absolute(&c).unwrap_or(c);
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
    remote_image_order: RefCell<Vec<String>>,
    remote_failed: RefCell<HashMap<String, std::time::Instant>>,
    remote_in_flight: RefCell<HashSet<String>>,
    remote_pending: RefCell<Vec<String>>,
    remote_max_pt: RefCell<HashMap<String, f32>>,
}

impl Assets {
    const MAX_REMOTE_IMAGES: usize = 200;
    const FAILED_RETRY_TTL: std::time::Duration = std::time::Duration::from_secs(30);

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
            remote_image_order: RefCell::new(Vec::new()),
            remote_failed: RefCell::new(HashMap::new()),
            remote_in_flight: RefCell::new(HashSet::new()),
            remote_pending: RefCell::new(Vec::new()),
            remote_max_pt: RefCell::new(HashMap::new()),
        }
    }

    pub fn set_waker(&mut self, waker: Waker) {
        self.cache = ImageCache::new(waker);
        self.images.borrow_mut().clear();
        self.icons.borrow_mut().clear();
        self.remote_images.borrow_mut().clear();
        self.remote_image_order.borrow_mut().clear();
        self.remote_failed.borrow_mut().clear();
        self.remote_in_flight.borrow_mut().clear();
        self.remote_pending.borrow_mut().clear();
        self.remote_max_pt.borrow_mut().clear();
    }

    /// Loads a raster image relative to `core/ui/` (e.g. `images/equipment/amp.png` or `images/themes/...`),
    /// downscaled to keep RAM/VRAM usage low. Theme artwork keeps its own size: the stage pictures
    /// fill the window, and the wood and metal textures are drawn 512 to 640 points wide.
    pub fn image(&self, rel: &str) -> Option<Pixels> {
        if rel.starts_with("images/themes/") {
            return self.image_sized(rel, 2400.0, 1.0);
        }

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
            Some(img)
        } else {
            None
        };
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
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
            Some(img)
        } else {
            None
        };
        let px = loaded.as_ref().map(|img| img.pixels().clone());
        map.insert(key, loaded);
        px
    }

    /// Whether every image asked for so far has been read, or cannot be.
    pub fn images_are_read(&self) -> bool {
        self.images
            .borrow()
            .values()
            .flatten()
            .all(|img| img.is_ready() || img.error().is_some())
    }

    /// An image file at full size, and its own size in points once it has been read.
    pub fn image_abs_natural(&self, abs_path: &str) -> Option<(Pixels, Option<[f32; 2]>)> {
        if abs_path.is_empty() {
            return None;
        }

        let mut map = self.images.borrow_mut();
        let img = map
            .entry(format!("abs:{abs_path}@natural"))
            .or_insert_with(|| {
                Path::new(abs_path)
                    .exists()
                    .then(|| self.cache.file(abs_path, 4096.0, 1.0))
            })
            .as_ref()?;
        Some((img.pixels().clone(), img.intrinsic_size()))
    }

    /// Loads a custom effect-panel background (`ui-backgrounds/<16-hex>.<ext>`) stored in the
    /// user's profile data directory (`<profile>/data/v1/ui-backgrounds/`), resolving via the host
    /// bridge first, then `<data_folder>`, then `core/ui/`.
    pub fn ui_background_image(
        &self,
        rel: &str,
        data_folder: &str,
        proto: &crate::protocol::ProtocolClient,
        max_pt: f32,
    ) -> Option<Pixels> {
        if rel.is_empty() || !crate::protocol_ext::is_valid_ui_background_url(rel) {
            return None;
        }

        if let Some(abs) = proto.resolve_layout_image(rel)
            && let Some(px) = self.image_abs_sized(&abs, max_pt)
        {
            return Some(px);
        }

        if !data_folder.is_empty() {
            let base = Path::new(data_folder);

            for candidate in [base.join("data").join("v1").join(rel), base.join(rel)] {
                if candidate.exists()
                    && let Some(s) = candidate.to_str()
                    && let Some(px) = self.image_abs_sized(s, max_pt)
                {
                    return Some(px);
                }
            }
        }

        self.image_sized(rel, max_pt, 1.5)
    }

    /// Decodes a `data:image/...;base64,...` URI (used by custom layout thumbnails) downscaled to `max_pt`.
    pub fn image_cache(&self) -> &ImageCache {
        &self.cache
    }

    pub fn image_data_url(&self, cache_key: &str, data_url: &str, max_pt: f32) -> Option<Pixels> {
        if cache_key.is_empty() || data_url.is_empty() {
            return None;
        }

        // A layout keeps its id when it is saved again with another picture.
        let tail = data_url.get(data_url.len().saturating_sub(64)..).unwrap_or("");
        let key = format!("data:{cache_key}:{}:{tail}", data_url.len());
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

        if let Some(failed_at) = self.remote_failed.borrow().get(url).copied()
            && failed_at.elapsed() < Self::FAILED_RETRY_TTL
        {
            return None;
        }

        self.remote_failed.borrow_mut().remove(url);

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
            Some(img)
        });

        if loaded.is_some() {
            self.remote_failed.borrow_mut().remove(url);
            let mut imgs = self.remote_images.borrow_mut();
            let mut order = self.remote_image_order.borrow_mut();

            if !imgs.contains_key(url) {
                order.push(url.to_string());
            }

            imgs.insert(url.to_string(), loaded);

            while imgs.len() > Self::MAX_REMOTE_IMAGES {
                if let Some(oldest) = order.first().cloned() {
                    order.remove(0);
                    imgs.remove(&oldest);
                    self.remote_max_pt.borrow_mut().remove(&oldest);
                } else {
                    break;
                }
            }
        } else {
            self.remote_failed
                .borrow_mut()
                .insert(url.to_string(), std::time::Instant::now());
        }
    }

    /// Loads a monochrome SVG icon from shared `core/ui/images/icons/ui/<name>.svg` or
    /// `core/ui/images/icons/<name>.svg`, rasterized in white so `.pixels_tint(color)` tints cleanly.
    pub fn icon(&self, name: &str) -> Option<Pixels> {
        if name.is_empty() {
            return None;
        }

        let mut map = self.icons.borrow_mut();

        if let Some(entry) = map.get(name) {
            return entry.as_ref().map(|img| img.pixels().clone());
        }

        let ui_path = self.root.join("images/icons/ui").join(format!("{name}.svg"));
        let raw_svg = std::fs::read_to_string(&ui_path)
            .ok()
            .or_else(|| std::fs::read_to_string(self.root.join("images/icons").join(format!("{name}.svg"))).ok());
        let size_pt = if name.starts_with("ui-im-") { 36.0 } else { 28.0 };
        let loaded = raw_svg.map(|svg| {
            let white_svg = prepare_tintable_svg(&svg);

            self.cache.svg(Arc::<[u8]>::from(white_svg.into_bytes()), size_pt, 2.0)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_referenced_ui_svgs_exist_in_shared_folder() {
        let root = resolve_ui_asset_root();
        let ui_icons_dir = root.join("images/icons/ui");
        assert!(ui_icons_dir.is_dir(), "expected {:?}", ui_icons_dir);
        let src_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/ui");
        let mut missing = Vec::new();
        let mut dirs = vec![src_dir];

        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("read src/ui").flatten() {
                let p = entry.path();

                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }

                if p.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }

                let content = std::fs::read_to_string(&p).unwrap_or_default();
                let mut rest = content.as_str();

                while let Some(idx) = rest.find("\"ui-") {
                    let after = &rest[idx + 1..];

                    if let Some(end) = after.find('"') {
                        let name = &after[..end];

                        if !name.ends_with('-')
                            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                            && !ui_icons_dir.join(format!("{name}.svg")).exists()
                        {
                            missing.push(format!("{} (in {:?})", name, p.file_name().unwrap()));
                        }

                        rest = &after[end + 1..];
                    } else {
                        break;
                    }
                }
            }
        }

        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "Missing shared UI SVGs: {:?}", missing);
    }
}
