# "Models & IRs" page: target design for both UIs

This is the working brief for implementing every item of
`docs/reviews/tones-library-review-2026-12-11.md` (read that first; item numbers below refer to it).
The web UI (`core/ui`) and Nano Q (`nanoq/src/ui`) must end up with the same structure, the same
wording and the same behaviour. Where this brief and the review differ, this brief wins.

The aim, in the user's words: "an incredible level of usability, simplicity, correctness and
targeted performant functionality". Prefer removing a control to adding one. Every destructive
action confirms. Nothing the user cannot see is acted on. No list work is done twice.

## 1. One page

Tones > "Resource Library" and Tones > "Local Folders" become one tab, **"Models & IRs"**, the
fourth and last tab of the Tones strip. A saved view or deep link that names either old tab opens the
new tab on the matching source. The tab always shows (folders need no feature flag); the rail's
LIBRARY group shows only when the Resource Library feature is on.

```
+-- rail ---------------+-- toolbar ------------------------------------------------------+
| LIBRARY               | [Search models and IRs…] [Kind v] [★] [Tags v] [Sort v]        |
|   All            728  |                              [Filters v] [⋯]        12 of 728  |
|   Favourites      23  +-- chips (only when something is active) ------------------------+
|   <saved filter>   x  | tag: clean ✕   by: Somebody ✕   Unused ✕   Clear all            |
| FOLDERS               +-- path (folder sources only) -----------------------------------+
|   All folders 25,736  | [Up]  Captures > Amps > Plexi          ⚠ 3 not found           |
|   Captures            +-- list ---------------------------------------------------------+
|   IR packs            |  rows                                                           |
|   + Add folder…       +-- bulk bar (only with a selection; part of the layout) ---------+
+-----------------------+  3 selected · Select all 41 · Tags… · Add to library · Delete… · Clear
```

### Rail (the "source")

- **LIBRARY** (feature on): "All" (count), "Favourites" (count), then one entry per saved filter
  (`resources.savedFilters`; selecting one applies it; its ✕ deletes it after a confirm).
- **FOLDERS**: "All folders" (count of indexed files; this is the index-wide view), then one entry
  per saved folder (name, with a marker when its drive is not connected), then "Add folder…".
  A saved folder's entry has a small menu (also on right click): "Rescan", "Show in file manager",
  "Remove from list…" (confirm; say the files stay on disk).
- The rail replaces: the root select, the trash button, "Add Folder…" in the toolbar, the scope
  select, the default-folder star and home buttons on this page (item 7: the default folder stays a
  slot-dialog idea only), the "In Library" jump between tabs, both tag-manager entry points.
- The page reopens on the source and folder it was left on.
- Compact layout (the narrow/small-window layout each UI already has): the rail collapses to one
  drop-down button at the start of the toolbar showing the current source. Follow what Your Presets
  does with its side column in that UI.

The source decides what the list shows:

| Source | List |
| --- | --- |
| Library / All, Favourites, saved filter | every library entry that passes the filters (item 20: all of them, copies included) |
| A saved folder, search box empty and no index-only filter | that directory: subfolders first, then files (as today) |
| A saved folder, with search text, a tag, a status or "copies" active | the index, limited to that folder and everything below it |
| All folders | the index, everything |

There is no scope control: the rail is the scope (item 28).

### Toolbar: one grammar for every source (items 2, 8 to 15)

In this order, and nothing else:

1. **Search**, placeholder "Search models and IRs…". Matches name, tags, gear, creator, file name
   (both UIs: Nano Q's library search must look at gear too).
2. **Kind** (item 10), one drop-down replacing Type and Category: "All kinds"; "Models"; then the
   model categories present in the data, indented, with counts ("Amps", "Pedals", "Preamps",
   "Full rigs", any custom category as written); "IRs"; then the IR categories present ("Cabs",
   "Reverbs", custom). A category belongs to the type most of its entries have. For folder sources
   only "All kinds", "Models", "IRs" (plus categories if the index rows carry them reliably;
   otherwise leave them out). Under the hood this is still `type` + `category`, so saved filters
   keep their shape.
3. **★ Favourites**, one toggle button, identical for library and folder sources. (Hidden on the
   "Favourites" rail entry, where it is implied.)
4. **Tags** (item 9): a button "Tags" (with a count badge when some are active) opening a list with
   a search box, every tag with its count, multi-select, and "Manage tags…" at the bottom. No
   permanent chip row. Active tags show as chips in the chips row.
5. **Sort**: "Name (A–Z)", "Newest first", "Largest first"; library sources add "Creator" and "In
   use first". "Name (A–Z)" is plain A to Z in both UIs (item 30: no favourites-first).
6. **Filters**: a small popover holding what is rarely needed: Architecture (A1/A2, models only),
   Source (Built-in / Local / Tone3000 / Imported; library only), Status (library: Any / In use /
   Unused / File not found; folders: Any / In library / Not in library), "Group packs" (library;
   one setting, `resources.library.groupPacks`, shared with the slot dialog, item 6), "Save these
   filters…" and "Reset". The button shows a dot or count when anything inside is set.
   There is no Creator list (item 11): "by <creator>" on a row is a click-to-filter, shown as a chip.
7. **⋯ tools menu**: "Import files…" (library sources; both UIs, item 34), "Rescan folders"
   ("Scanning…" while running), "Identify on Tone3000 (next 10 of N)" (item 32, only with the
   Tone3000 feature on), "Remove not-found entries (N)…" (confirm), "Remove unused (N, 65.7 MB)…"
   (only with the Resource Cleanup feature on; confirm; then show the result), "Manage tags…", and
   a disabled last line "Stored by the app: 190.5 MB". In a plugin, where the index is not
   maintained, the scan entries are replaced by one disabled line "Folders are scanned by the
   standalone app".
8. **Result count** at the right end: "728" or "12 of 728". For paged index results the total is
   the engine's total, never the page size.

Removed outright: the status row and its permanent instructions (item 8), the cleanup scope select
(item 12), "Select all" as a permanent checkbox (it lives in the bulk bar), the tag chip row, the
"25736 indexed" text.

### Chips row

Shown only when something is active: each active tag, "by: <creator>", status, architecture, source,
"Copies of <name>" (see copies below), then "Clear all". Each chip has ✕.

### Path row (folder sources)

"Up" and a clickable breadcrumb whose first segment is the saved folder's name. At the right end,
problem chips that appear only when something is wrong: "N not found" and "Drive not connected"
(each switches to the index view filtered to that state). "N copies" is not a permanent chip.

## 2. Rows: one builder per UI (items 3, 16, 29, 33, 38)

One row builder per UI serves the page (library and folder sources) and the slot's resource
dialog. A "pick mode" flag covers the dialog's differences: click previews, double click confirms,
no tick boxes, no bulk. Delete the other builders.

Row content, left to right:

- tick box (page only; a real check box in Nano Q whose ticked state does not move the row's text,
  item 33)
- thumbnail (both UIs, item 34: Nano Q's page rows get the thumbnails its dialog rows have)
- name; under it one meta line: kind ("Model" or "IR" plus the category), "by <creator>"
  (click filters), A1/A2, gear, tone type, source, size, then tag pills (click filters).
  **Placeholder gear is never shown** (item 29): use the same rule tag suggestions use
  (`isPlaceholderGear` in `tagSuggestions.ts`, `IsPlaceholderGear` in `LibraryManager.cpp`), also
  for the folder meta line built in `core/src/uiclient/ResourceIndex.cpp`.
- state badges: "N copies" (click shows them, see below), "Not found", "Moved", "Drive not
  connected", "In use".
- actions, the same four everywhere: **▶ listen**, **★ favourite**, **ℹ details**, **⋯ menu**.
  A folder file that is not in the library also shows **＋** ("Add to library"), which becomes a
  quiet "✓ In library" mark once it is.
- The ⋯ menu, which is also the right-click menu: "Edit…", "Add to library" (folder file not in
  it), "Show in folder", "Copy path" (toast "Path copied"), then "Delete…" (library entry) or
  "Remove from index…" (an index entry whose file is not found). Built-in entries offer no Edit
  and no Delete. Nothing else: Nano Q's "Rename..." and "Change category..." go (Edit does both).
- Enter and double click listen (page) or confirm (pick mode). Arrow keys move the highlight in
  both UIs; the highlight has one style, distinct from "selected". Shift-click selects a range.
- ▶ tooltip: one line that is true for that UI, e.g. "Listen to it in the first node of the chain
  that takes one. Keep or revert afterwards."

Pack groups (library, when "Group packs" is on): the header shows name, count and the pack's ⋯
menu ("Delete unused (N)…" only when N > 0 and the pack is not built-in, item 24). "Create blend" is in
the pack's Models tab, where the UI has it. No button on the header itself.

## 3. Behaviour that must be right

- **Item 20, same library in both UIs.** The page lists every entry; the web's de-duplication stays
  only in pick mode (the dialog). Entries sharing a content hash each show "N copies". Both UIs
  must show the same counts for the same profile.
- **Copies are actionable (item 31).** Clicking "N copies" (library or folder row) filters the list
  to the copies of that file: for the index this is a query by content hash returning one row per
  location; for the library, the entries with that hash. A chip "Copies of <name> ✕" shows it.
  Each copy is an ordinary row with the ordinary menu.
- **Item 21.** "Remove from index…" confirms ("Remove <name> from the index? Its tags and its
  Tone3000 match are forgotten. The file is not touched."). It is not offered when the drive is
  not connected.
- **Item 22.** Starring a folder file that is not in the library adds it and says so: toast "Added
  to your library and favourites". Dragging a not-yet-added folder file onto the chain behaves as
  ▶ does: it is auditioned by path with Keep/Revert and added only on Keep.
- **Item 23.** When the filter, the source or the folder changes, the selection is pruned to the
  rows still listed. Bulk actions only ever act on listed rows.
- **Item 25.** After a delete, a bulk delete or a cleanup, both UIs show the engine's result
  (`resourceCleanupResult`): "Removed 12. Skipped 3 that are in use." Nano Q has to start reading it.
- **Item 26.** Nano Q's Edit must not write "Local" (or anything) into an empty category.
- **Item 27, paging.** Index views (All folders, or a folder with search/filter) use the extended
  `queryLocalIndex` (section 5): status, sort and paging happen in the engine. The UI asks for a
  page of 200, shows the engine's total, and fetches the next page when the list is scrolled near
  its end (web) or from a "Show more (200 of 893)" row (acceptable in Nano Q if scroll detection
  is awkward). Never "(truncated)".
- **Item 35.** Empty states say what to do: an empty library ("Nothing in your library yet. Add a
  folder on the left, or import files from the ⋯ menu."), no match ("Nothing matches. Clear
  filters"), a folder with nothing in it, and a real "Loading…" state while a listing or query is
  outstanding (Nano Q's folders page has none today).
- **Item 36.** Nano Q: the toolbar's counts, tags and menu figures must follow library content
  (after a bulk tag, rename, delete, import), not only filter state.
- **Item 37.** The bulk bar is a docked row under the list in both UIs: it neither floats over rows
  nor pushes the list down from above.
- Tag matching is case-insensitive everywhere. One tag-list parser per UI (split on commas,
  semicolons and new lines; trim; drop empties; de-duplicate case-insensitively).

### Bulk bar (item 19)

"N selected", "Select all M", "Tags…", "Set category…" (library), "★ Favourite", "Add to library"
(folder files not in it), "Identify on Tone3000" (folder files, feature on; say how many will be
looked up), "Create blend" (where it exists today), "Delete…" (library; confirm with the count),
"Clear". "Tags…" is one dialog: the tags on the selection as removable pills (a pill on only some
of the selection is shown as partial), and a box with suggestions to add. Nano Q gets pills and
suggestions, not comma-separated text.

### Details (items 17, 18)

First the curated facts: picture, name, kind, path (with "Show in folder" and "Copy path"), size,
"Used by" (presets), tags (editable), then the capture's own facts (creator, gear, tone type,
architecture once, sample rate, date). Then a closed "All metadata" disclosure with everything
else as stored. Tone3000: when matched, one action "Open on Tone3000"; when not, one action
"Identify on Tone3000". Never both, never three.

## 4. Wording: one term per thing

| Thing | Use |
| --- | --- |
| The two types | "Models", "IRs" (row label "Model", "IR"). Not "NAM Models", "Amp Models", "IR / Cab". |
| Kinds | "Amps", "Pedals", "Preamps", "Full rigs", "Cabs", "Reverbs" |
| Make a folder file a library entry | "Add to library" |
| Take away a library entry | "Delete…"; cleanup is "Remove unused…" |
| Take a saved folder off the list | "Remove from list…" |
| The index | "Rescan folders", "Scanning…", "N files" |
| Index states | "N copies", "Not found", "Moved", "Drive not connected" |
| Tone3000 lookup | "Identify on Tone3000" |
| Status filter | "Status": "Any", … |
| Search box | "Search models and IRs…" |
| Path copied | "Path copied" |
| Storage | "Stored by the app" |

British spelling in user-visible text ("Favourites"). No third-party product names in code,
comments or docs other than Tone3000 as the integrated service.

## 5. Engine contract (lane C implements; the UIs code against it)

`queryLocalIndex` gains optional fields; without them it behaves as before.

Request additions:
- `library`: `""` (default) | `"in"` | `"notIn"`: keep entries that are / are not in the library.
- `favorites`: bool: keep entries whose library entry is a favourite (`resources.favorites`).
- `contentHash`: string: only that entry, **one row per location** (present, offline and missing).
- `sort`: `"name"` (default) | `"modified"` | `"size"`; `sortDescending`: bool (default: false
  for name, true for modified and size).
- `offset`: int (default 0); `limit`: page size (existing; default stays 500, clamp 1..2000).

Reply (`localIndexResults`) additions: `total` (matches before paging), `offset`, `hasMore`.
Filtering, sorting and the total are computed over all matches before the page is cut.

No new message types. Removal of one index entry, tag edits, rescan and "remove missing" keep their
existing messages. `resourceCleanupResult` is unchanged; Nano Q's client starts handling it.

## 6. Out of scope

The Tone 3000 tab, Community Presets, Your Presets, and the slot dialog's own layout (it shares the
row builder and the wording, and gets item 39's small fixes; nothing else changes there).

## 7. Ground rules for implementers

- Read `CLAUDE.md`, `docs/agent-quickstart.md` and `.github/copilot-instructions.md` first.
- **Never commit, never stage, never stash, never `git checkout`/`restore` a file.** Leave changes
  in the working tree. Other implementers are editing other folders of this same checkout at the
  same time: touch only the paths your brief gives you. If you need a change outside them, say so
  in your report instead of making it.
- Windows, PowerShell. Temporary files go under `D:\t\<your lane>\` (never the repo, never C:);
  delete them when you finish. Long builds: write output to a log file, never pipe a build into
  `Select-Object -First` or `head`.
- Never run a format tool with `--changed` or with no paths; format only files you changed, by path
  (`node tools/format-cpp.mjs <paths>`).
- Live testing must never touch the real profile at `%APPDATA%\Soundshed Guitar`. Work on a copy
  (your brief says how). Never sign in or out of anything. Do not trigger Tone3000 lookups in a
  live test beyond a single one, and only if needed to prove a path works.
- Stop only processes you started, by process id. If a Soundshed app the user started is running,
  do not close it; work around it and say so.
- File-size gates: `npm run check:sizes` (UI; pins sit exactly on each file's size, raise a single
  pin by hand in `core/ui/scripts/file-size-allowlist.json` when a pinned file must grow, and
  lower pins of files that shrank) and `node tools/check-cpp-file-sizes.js` (C++; new files under
  800 lines; edit single pins by hand in `tools/cpp-file-size-allowlist.json`, never `--update` or
  `--repin`). Prefer splitting a file to raising a pin.
- Report at the end: a table of review items (number, done / partly / not done, one line on what
  was built), every deviation from this brief with the reason, exactly what you verified and how
  (commands, what you saw), what you could not verify, and the list of files changed.

## 8. Settled while building (2026-12-11)

- **One name order.** "Name (A–Z)" is the same in both UIs: `compareNames` in
  `core/ui/ts/resourceBrowser/nameOrder.ts` and `CompareNames` in `core/src/uiclient/NameOrder.h`,
  with the same test cases on each side. Spaces at the ends do not count, ASCII letters compare
  without case, and a run of digits compares as a number. With packs grouped, a pack stands where
  its title falls. A folder source listed from the index is in the engine's order instead.
- **Where the page was left** is `resources.modelsIrs.source`, read and written by both UIs.
- **A copy shows its own name.** An index entry keeps one display name for every copy of a file.
  A copy whose file name differs from the one the name came from shows its own file name
  (`DisplayNameForLocation`), so identical files under different names do not repeat one name.
- **Placeholders.** Gear or a tone type that is a "…-make …-model", a "…-Null", or a word for
  nothing is not shown on a row or in details, and is never suggested as a tag.
- **Confirm buttons say what they do**: Delete, Remove.
- **Details and Tone3000.** When the panel has "Open on Tone3000", the card's title is its one
  link to the site.