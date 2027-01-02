# Rune bugs to report upstream

Problems found in [Rune](https://github.com/anomalyco/rune) while using it in `nano-rune/`, kept here until someone
files them. Add one when you find it, with the revision, the smallest code that shows it, and our workaround.
Check it against the latest upstream before filing, then put the issue's link in **Status**. When upstream fixes
it, remove the workaround and the entry. Line numbers are for the revision named.

## To file

### 1. A child pinned to the end of a padded scroller makes it scroll

- **Status:** not filed.
- **Seen at:** `09d65b0d` (2027-01-02), macOS. Not at `953f2b44` (2026-12-13), so it is a regression.
- **What happens:** a scroller with padding and a child pinned to its bottom edge can be scrolled by exactly its
  end padding, although everything fits. A pinned child is placed against the padding box, so the padding should
  not be added after it.

```rust
// 200 x 100, 8 of padding, 20 of content: Runtime::scroll_max_f64("a") should be (0.0, 0.0).
col().key("a").w(200.0).h(100.0).padding(8.0).scroll(ScrollSpec::default())
    .child(el().w_full().h(20.0))
    .child(el().pin(None, Some(0.0), Some(0.0), Some(0.0)).w(11.0))
```

| Range down, in points | `953f2b44` | `09d65b0d` |
|---|---|---|
| Padding 8, no pinned child | 0 | 0 |
| Padding 8, child pinned to the bottom | 0 | **8** |
| Padding 20, child pinned to the bottom | 0 | **20** |
| Padding 8, small child at the top (`absolute(0, 0)`) | 0 | 0 |
| Padding 8, content of 200, with or without the pinned child | 108 | 116 |

- **Where to look:** the last row shows that the scroll range now includes the end padding after the content, as
  browsers do, which is right. The pinned child seems to get the same padding. `finish_flex` in
  `crates/rune-layout/src/flex/mod.rs` adds the padding, and `crates/rune-layout/src/solver/oof.rs` adds the
  pinned child's box. We have not traced which step counts it twice.
- **Effect here:** a full-height scroll bar beside pages with nothing to scroll, and a form on a phone that
  scrolled by 7.
- **Workaround:** `nano-rune/src/ui/scroll_bar.rs` lays the bar out 10,000 points before the start of what it scrolls
  (`pin(None, Some(-AWAY), Some(0.0), Some(AWAY))`) and brings it into view with `live_offset`.

### 2. Embedded hosts on Apple platforms present frames that have not changed

- **Status:** not filed.
- **Seen at:** `09d65b0d`, by reading the code. Its cost there has not been measured.
- **What happens:** `EmbedSurface` (`crates/rune/src/platform/embed_frame/inner.rs:97`) has
  `skips_unchanged_before_acquire` and `is_unchanged`, so a host can skip a frame that matches what is on screen.
  The Android and web hosts use such a check. `LayerHost` (`crates/rune/src/platform/embed.rs`) and
  `ErasedLayerHost` (`embed/erased.rs`, which runs iOS apps) keep the defaults, which return `false`, so every wake
  acquires a drawable and presents, in an embedded macOS view and on iOS.
- **Effect here:** our engine wakes the UI many times a second. On an iPad mini 2 with an older Rune this was worth
  patching (`docs/reviews/nano-q-vs-rune-benchmark-2026-12-15.md`).
- **Workaround:** part of `nano-rune/ios/patches/rune-legacy.patch`, for the iOS 12 build only.

## To check again before filing

Seen at `09d65b0d`, but only with our iOS 12 patch, which keeps the last frame to redraw part of a full window. Rune
itself does that only for small windows on Apple silicon:

- In an embedded host, a page with a scroller redraws whole for a change as small as a level meter: 35 of 38 frames in
  the Simulator. The reasons given were `spatial`, `spatial gap`, `most of it changed` and `kept behind`. With
  `set_spatial_nodes_enabled(false)` and the unchanged-frame check of issue 2, 57 of 61 redrew 1% of the window. We have
  not tried the two apart, or other hosts.
- Embedded hosts draw the whole window once 60% of it changed, whatever the GPU. The desktop host asks
  `most_pct_for_policy`, which allows 88% on slow GPUs (`crates/rune/src/platform/embed_frame/damage.rs`).

Seen with an older Rune and not tried at `09d65b0d`:

- `row().wrap()` inside a vertical `.scroll(...)` does not wrap cleanly. We split such rows by hand.
- Windows (MSVC) debug builds overflow the default 1 MB stack in layout and paint. We link with `/STACK:8388608`.
- Without the `media` feature, Rune did not compile on Windows. We keep the feature on, though nothing uses it.

## Not bugs: what we patch for old devices

Rune's Metal renderer needs iOS 16 or macOS 13. `rune-legacy.patch` brings it down to iOS 12 and the Apple A7 for the
iPad mini 2 (see "iOS 12" in `nano-rune/README.md`). Upstream dropped those systems on purpose, so this is ours to carry.
