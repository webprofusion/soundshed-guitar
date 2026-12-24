//! Discover's showcase: the tone of the chart that is up, on its picture (`heroSlideMarkup` of
//! `tone3000Discover.ts`).

use super::*;

const INK: u32 = 0xFFFFFFFF;
const INK_DIM: u32 = 0xC7FFFFFF;
/// The WebView's `--t3k-hero-shade`, and the same colour with nothing of it left.
const SHADE: u32 = 0xE008080C;
const SHADE_NONE: u32 = 0x0008080C;

/// A round-ended button on a picture: an accent ring, or frosted glass.
#[allow(clippy::too_many_arguments)]
pub(super) fn pill_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    face: Face,
    icon: Option<(&str, Color)>,
    label: &str,
    help: &str,
    off: bool,
    act: impl Fn(&mut AppState) + 'static,
) -> El {
    let (fill, border, ink) = match face {
        Face::Solid => (theme.accent(), theme.accent(), theme.on_accent()),
        Face::Ring => (argb(0x9E08080C), theme.accent(), argb(INK)),
        Face::Glass => (argb(0x29FFFFFF), argb(0x59FFFFFF), argb(INK)),
    };

    let button = row()
        .key(key)
        .role("button")
        .h(35.0)
        .min_w(108.0)
        .px(20.0)
        .gap(6.0)
        .center()
        .radius(17.5)
        .fill(fill)
        .border(if face == Face::Ring { 1.5 } else { 1.0 }, border)
        .children(icon.map(|(name, color)| icon_el(&s.assets, name, 12.0, color)))
        .child(text(label).font(theme.ui_font(12.0, 700.0)).color(ink));
    let button = if off {
        button.opacity(0.5).disabled(true)
    } else {
        button
            .focusable(true)
            .hover_border(argb(INK))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| act(s))
    };

    if help.is_empty() {
        button
    } else {
        button.help(help.to_string())
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Solid,
    Ring,
    Glass,
}

/// The favourite button of a picture's buttons, for an account that is signed in.
pub(super) fn favourite_pill(s: &AppState, theme: &Theme, key: &str, tone: &Tone3000Tone) -> Option<El> {
    if !signed_in(s) {
        return None;
    }

    let on = s.client.ext.t3k_favorites_ids.contains(&tone.id);
    let id = tone.id.clone();
    Some(pill_button(
        s,
        theme,
        key,
        Face::Glass,
        Some(if on {
            ("ui-heart-filled", theme.preset_favorite())
        } else {
            ("ui-heart", argb(INK))
        }),
        if on {
            tr("common.favourited")
        } else {
            tr("common.favourite")
        },
        if on {
            tr("tone3000.removeFromTone3000Favourites")
        } else {
            tr("tone3000.addToTone3000Favourites")
        },
        s.client.ext.t3k_favorites_pending.contains(&tone.id),
        move |s| s.proto.toggle_tone3000_favorite(&mut s.client, &id),
    ))
}

/// "by <creator>", which shows the creator's tones.
pub(super) fn byline(s: &AppState, theme: &Theme, key: &str, tone: &Tone3000Tone) -> El {
    let label = creator_label(tone);
    let (user, name) = (tone.creator.clone(), label.clone());
    row()
        .gap(6.0)
        .center_y()
        .child(creator_avatar(s, theme, &tone.creator_avatar_url, &label, 22.0))
        .child(
            text(tr("tone3000.by"))
                .font(theme.ui_font(13.0, 400.0))
                .color(argb(INK_DIM)),
        )
        .child(
            row()
                .key(key)
                .role("button")
                .focusable(true)
                .gap(4.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .help(tr_args("tone3000.moreTonesBy", &[("label", &label)]))
                .on_press(move |s: &mut AppState| browse_creator(s, user.clone(), name.clone()))
                .child(text(label).font(theme.ui_font(13.0, 600.0)).color(argb(INK)))
                .children(
                    tone.creator_verified.then(|| {
                        icon_el(&s.assets, "ui-verified", 12.0, argb(INK)).help(tr("tone3000.verifiedCreator"))
                    }),
                ),
        )
}

/// "↓ 1,234 downloads   ♥ 56 favourites".
pub(super) fn stats(theme: &Theme, tone: &Tone3000Tone) -> El {
    let stat = |mark: &str, count: i64, what: &str| {
        row()
            .gap(4.0)
            .center_y()
            .child(text(mark).font(theme.ui_font(12.0, 400.0)).color(argb(INK_DIM)))
            .child(
                text(format_thousands(count))
                    .font(theme.ui_font(12.0, 700.0))
                    .color(argb(INK)),
            )
            .child(text(what).font(theme.ui_font(12.0, 400.0)).color(argb(INK_DIM)))
    };
    row()
        .gap(16.0)
        .center_y()
        .flex_wrap()
        .child(stat("↓", tone.downloads, tr("tone3000.downloads")))
        .child(stat("♥", tone.favorites, tr("tone3000.favourites")))
}

/// Darkens a picture from the left, where the text is, and along the bottom for the dots.
fn shades(h: f32) -> [El; 2] {
    let layer = || el().absolute(0.0, 0.0).w_full().h(h);
    let (right, up) = (std::f32::consts::FRAC_PI_2, 0.0);
    [
        layer().linear_gradient(
            right,
            [
                (0.0, argb(SHADE)),
                (0.42, set_alpha(argb(SHADE), 0.63)),
                (0.78, argb(SHADE_NONE)),
            ],
        ),
        layer().linear_gradient(up, [(0.0, set_alpha(argb(SHADE), 0.7)), (0.38, argb(SHADE_NONE))]),
    ]
}

pub(super) fn build_hero(s: &AppState, theme: &Theme, tone: &Tone3000Tone, at: usize, slides: usize, h: f32) -> El {
    let status = T3kOwnedIndex::from_state(s).import_status(tone);
    let importing = import::is_importing(s, &tone.id);
    let layer = || el().absolute(0.0, 0.0).w_full().h(h);

    let picture = match s.assets.remote_image(&tone.thumbnail_url, 720.0) {
        Some(px) => layer().pixels_fit(&px, SurfaceFit::Fill),
        None => layer().center().fill(set_alpha(theme.accent(), 0.14)).child(
            text(tone_initials(&tone.title))
                .font(theme.title_font(110.0))
                .color(argb(0x24FFFFFF)),
        ),
    };

    let dots = row().gap(6.0).center_y().children((0..slides).map(|i| {
        let on = i == at;
        el().key(format!("t3k/hero-dot/{i}"))
            .role("button")
            .w(if on { 24.0 } else { 8.0 })
            .h(8.0)
            .radius(4.0)
            .fill(argb(if on { INK } else { 0x6BFFFFFF }))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.t3k_discover_hero_idx = i)
    }));
    let badge = (status != "none").then(|| {
        el().px(8.0)
            .py(2.0)
            .radius(9.0)
            .fill(set_alpha(theme.success(), 0.26))
            .border(1.0, set_alpha(theme.success(), 0.6))
            .child(
                text(if status == "imported" {
                    tr("library.inYourLibrary")
                } else {
                    tr("common.partlyImported")
                })
                .font(theme.ui_font(10.0, 700.0))
                .color(argb(INK)),
            )
    });
    let (open, taken) = (tone.clone(), tone.clone());
    let actions = row()
        .gap(10.0)
        .center_y()
        .flex_wrap()
        .child(pill_button(
            s,
            theme,
            "t3k/hero-details",
            Face::Ring,
            None,
            tr("common.details"),
            "",
            false,
            move |s| open_tone_detail(s, open.clone(), false),
        ))
        .child(pill_button(
            s,
            theme,
            "t3k/hero-import",
            Face::Glass,
            None,
            if importing {
                tr("common.importing4")
            } else if status == "none" {
                tr("common.import2")
            } else {
                tr("common.reImport")
            },
            "",
            importing,
            move |s| import::import_tone(s, &taken),
        ))
        .children(favourite_pill(s, theme, "t3k/hero-fav", tone));
    let words = col()
        .w_full()
        .h(h)
        .px(28.0)
        .pt(24.0)
        .pb(22.0)
        .gap(6.0)
        .child(spacer())
        .child(
            text(tone.title.trim())
                .key("t3k/hero-title")
                .font(theme.title_font(26.0))
                .color(argb(INK))
                .w_full()
                .max_w(560.0)
                .max_lines(2),
        )
        .child(byline(s, theme, "t3k/hero-creator", tone))
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(format!(
                        "{} · {}",
                        describe_t3k_contents(tone),
                        describe_t3k_gear(&tone.gear)
                    ))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(argb(INK_DIM)),
                )
                .children(badge),
        )
        .child(stats(theme, tone))
        .child(
            row()
                .w_full()
                .pt(8.0)
                .gap(10.0)
                .center_y()
                .child(actions)
                .child(spacer())
                .child(dots),
        );
    el().key("t3k/hero")
        .w_full()
        .h(h)
        .radius(14.0)
        .clip_rounded(14.0)
        .border(1.0, theme.border())
        .child(picture)
        .children(shades(h))
        .child(words)
}
