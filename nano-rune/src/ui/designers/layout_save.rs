//! Saving a layout with a picture of it for the layout picker, exporting it, and copying it
//! (`layoutStore.ts`).

use super::layout_serialization::*;
use super::*;
use crate::app_state::LayoutDesignerState;
use serde_json::Value;
use std::time::{Duration, Instant};

const THUMB: &str = "ld/thumb";
const THUMB_WAKE: rune::WakeKey = rune::WakeKey::new(2);
/// The thumbnail's width in pixels.
const THUMB_W: f32 = 280.0;
const THUMB_QUALITY: u8 = 82;
/// The time from the pictures being read to the thumbnail being taken, so that they are drawn.
const THUMB_SETTLE: Duration = Duration::from_millis(200);
/// A save goes without a new thumbnail when there is none by now.
const THUMB_TIMEOUT: Duration = Duration::from_millis(5000);
const SAVE_ANSWER_TIMEOUT: Duration = Duration::from_millis(15_000);

/// Takes what is typed, an empty name included, and gives the layout to be written.
fn finished(s: &mut AppState) -> Value {
    commit_fields(s);
    let ld = &mut *s.layout_designer;

    if str_at(&ld.doc, "/name").trim().is_empty() {
        let name = json!(ld.fallback_name);
        put(&mut ld.doc, "/name", Some(name));
    }

    ld.doc.clone()
}

/// Saves the draft once its thumbnail is drawn; `poll_layout_designer` does the rest. The designer
/// stays open, and can be worked in meanwhile.
pub(super) fn save_layout(s: &mut AppState) {
    finished(s);

    if s.layout_designer.saving {
        // What changed since the one under way went is saved after it.
        s.layout_designer.save_again = !is_as_sent(&s.layout_designer);
        return;
    }

    s.client.ext.layout_save_status = None;
    let ld = &mut *s.layout_designer;
    ld.save_error.clear();
    ld.saving = true;
    ld.save_sent = None;
    ld.sent_doc = None;
    ld.thumbnail_since = Some(Instant::now());
    ld.thumbnail_read = None;
    ld.thumbnail_asked = false;
}

/// Saves the draft, then closes the designer; a save that fails keeps it open.
pub fn save_layout_and_close(s: &mut AppState) {
    s.layout_designer.close_after_save = true;
    save_layout(s);
}

/// The engine's answer to a save, when there is one.
pub fn take_save_answer(s: &mut AppState) {
    if s.layout_designer.sent_doc.is_none() {
        return;
    }

    let Some(answer) = s.client.ext.layout_save_status.take() else {
        return;
    };
    let ld = &mut *s.layout_designer;
    let sent = ld.sent_doc.take();
    let (close, again) = (ld.close_after_save, ld.save_again);
    stop_saving(ld);

    match answer {
        Ok(layout_id) => {
            ld.save_error.clear();
            ld.saved_doc = sent.unwrap_or_default();
            crate::ui::layout_switch::show_saved_layout(s, &layout_id);

            if again && draft_changed(&s.layout_designer) {
                s.layout_designer.close_after_save = close;
                save_layout(s);
            } else if close && !draft_changed(&s.layout_designer) {
                s.layout_designer.open = false;
            }
        }
        Err(message) => ld.save_error = tr_args("layouts.layoutNotSaved", &[("message", &message)]),
    }
}

/// Forgets the save under way, and what was to come after it.
fn stop_saving(ld: &mut LayoutDesignerState) {
    ld.saving = false;
    ld.save_sent = None;
    ld.save_again = false;
    ld.close_after_save = false;
}

/// The layout drawn small behind the designer, for its thumbnail, while a save is under way.
pub(super) fn build_thumbnail(s: &AppState, theme: &Theme) -> Option<El> {
    s.layout_designer.thumbnail_since?;
    let layout = parsed(&s.layout_designer);
    let scale = (THUMB_W / layout.width).min(1.0);
    Some(
        el().key(THUMB)
            .absolute(0.0, 0.0)
            .size((layout.width * scale).ceil(), (layout.height * scale).ceil())
            .fill(argb(0xFF1C1C1C))
            .child(layout_stage::still_canvas(s, &layout, scale, theme))
            .inert(),
    )
}

/// Runs a save's steps: its thumbnail, then the wait for the engine.
pub fn poll_layout_designer(s: &mut AppState, tx: &mut Tx) {
    let ld = &mut *s.layout_designer;

    if ld.open && std::mem::take(&mut ld.reveal) {
        tx.scroll_into_view(match &ld.image_pick {
            Some(pick) => layout_image_library::image_key(&pick.focused),
            None => layout_layers::layer_key(ld.selected),
        });
    }

    if !ld.saving {
        return;
    }

    if let Some(since) = ld.thumbnail_since {
        // Nothing has asked for the pictures at this size before the first frame.
        if !s.assets.images_are_read() || since.elapsed() < Duration::from_millis(60) {
            ld.thumbnail_read = None;
        } else {
            ld.thumbnail_read.get_or_insert_with(Instant::now);
        }

        if since.elapsed() > THUMB_TIMEOUT {
            send_save(s, None);
        } else if ld.thumbnail_read.is_some_and(|at| at.elapsed() > THUMB_SETTLE) && !ld.thumbnail_asked {
            ld.thumbnail_asked = true;
            tx.capture_subtree(THUMB, |s: &mut AppState, drawn, _| {
                send_save(s, drawn.ok().as_ref().and_then(thumbnail_url));
            });
        }

        tx.wake_after_key(THUMB_WAKE, Duration::from_millis(60));
    } else if ld.save_sent.is_some_and(|at| at.elapsed() > SAVE_ANSWER_TIMEOUT) {
        // Its answer still counts if it comes after all.
        stop_saving(ld);
        ld.save_error = tr("layouts.theLayoutMayNotHave").to_string();
    }
}

fn send_save(s: &mut AppState, thumbnail: Option<String>) {
    let ld = &mut *s.layout_designer;

    // The capture can answer after the save went without it.
    if !ld.saving || ld.thumbnail_since.take().is_none() {
        return;
    }

    ld.thumbnail_asked = false;

    if let Some(url) = thumbnail {
        put(&mut ld.doc, "/thumbnailDataUrl", Some(json!(url)));
    }

    ld.sent_doc = Some(ld.doc.clone());
    ld.save_sent = Some(Instant::now());
    s.client.ext.layout_save_status = None;
    // Saved whole: a patch would keep what was removed from the layout.
    s.proto.save_effect_layout(
        str_at(&ld.doc, "/effectType"),
        str_at(&ld.doc, "/blendId"),
        str_at(&ld.doc, "/layoutId"),
        stamped(ld.doc.clone(), &iso_now()),
    );
}

fn thumbnail_url(drawn: &rune::Pixels) -> Option<String> {
    let (w, h, rgba) = drawn.to_rgba()?;
    let (width, height, rgba) = shrunk(w, h, &rgba, THUMB_W as u32);
    let rgb: Vec<u8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, THUMB_QUALITY)
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(format!(
        "data:image/jpeg;base64,{}",
        crate::protocol_ext::encode_base64(&jpeg)
    ))
}

/// A picture averaged down to `to` pixels wide; a high-DPI screen draws it larger than it is kept.
fn shrunk(w: u32, h: u32, rgba: &[u8], to: u32) -> (u32, u32, Vec<u8>) {
    if w <= to || rgba.len() < (w * h * 4) as usize {
        return (w, h, rgba.to_vec());
    }

    let (nw, nh) = (to, (h * to).div_ceil(w).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);

    for y in 0..nh {
        let rows = (y * h / nh)..((y + 1) * h).div_ceil(nh).min(h);

        for x in 0..nw {
            let cols = (x * w / nw)..((x + 1) * w).div_ceil(nw).min(w);
            let mut sum = [0u32; 4];

            for sy in rows.clone() {
                for sx in cols.clone() {
                    let at = ((sy * w + sx) * 4) as usize;

                    for (total, v) in sum.iter_mut().zip(&rgba[at..at + 4]) {
                        *total += u32::from(*v);
                    }
                }
            }

            let n = rows.len() as u32 * cols.len() as u32;
            out.extend(sum.map(|v| (v / n.max(1)) as u8));
        }
    }

    (nw, nh, out)
}

pub(super) fn export_layout(s: &mut AppState) {
    let doc = finished(s);
    let safe: String = str_at(&doc, "/name")
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem = if safe.is_empty() { "layout" } else { safe.as_str() };
    s.proto
        .export_effect_layout(&format!("{stem}.sgfxlayout.zip"), stamped(doc, &iso_now()));
}

/// Goes on with a copy of the draft, which is a layout of its own from its first save.
pub(super) fn duplicate_layout(s: &mut AppState) {
    finished(s);
    let name = draft_copy_name(s);
    let ld = &mut *s.layout_designer;
    as_copy(&mut ld.doc, &name);
    ld.undo.clear();
    ld.redo.clear();
    end_run(ld);
    // Nothing has been saved under its id.
    ld.saved_doc = Value::Null;
    s.client
        .set_toast(tr_args("layouts.nowEditingSaveToKeep", &[("name", &name)]));
}

/// Makes `doc` a new layout called `name`, so saving it cannot replace the one it came from.
pub(super) fn as_copy(doc: &mut Value, name: &str) {
    put(doc, "/layoutId", Some(json!(crate::layout_rules::new_id("layout"))));
    put(doc, "/name", Some(json!(name)));
    put(doc, "/createdAt", Some(json!(iso_now())));
    put(doc, "/modifiedAt", None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thumbnail_is_averaged_down_and_never_up() {
        let grey = |v: u8| [v, v, v, 255];
        let rgba: Vec<u8> = [grey(0), grey(100), grey(50), grey(150)].concat();
        assert_eq!(shrunk(4, 1, &rgba, 2), (2, 1, [grey(50), grey(100)].concat()));
        assert_eq!(shrunk(4, 1, &rgba, 9), (4, 1, rgba));
        let (w, h, out) = shrunk(840, 451, &vec![7; 840 * 451 * 4], 280);
        assert_eq!((w, h, out.len()), (280, 151, 280 * 151 * 4));
        assert!(out.iter().all(|v| *v == 7));
    }
}
