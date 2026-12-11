# Tones > Resource Library and Local Folders: UI review

Status: **implemented, 2026-12-11** as the Models & IRs page (design: `models-irs-page.md`); what was
done for each item, and what was left, is under "Outcome" at the end. Reviewed at `b2586e5e`. Covers the
web UI and Nano Q, and looks at usability, simplification and consolidation.

How it was done:
- Both apps were run on a copy of a real profile: about 600 library entries, four saved folders and
  about 25,700 indexed files. The web UI was driven over CDP at 1526x915, 1100x700 and 960x600; Nano Q
  through its script driver at 1472x877 and 957x580.
- The code on both sides was read in full for these pages and for the slot's resource browser,
  which overlaps with them.

How to read an item:
- **Live** means it was seen in the running app. **Code** means it was read and not seen live.
  **Inferred** means it follows from two code paths and was not confirmed either way.
- Sizes: **S** (hours), **M** (a day or two), **L** (several days).
- Paths: web under `core/ui/`, Nano Q under `nanoq/src/ui/`, shared client under `core/src/uiclient/`.

## Summary

1. **The two tabs are one thing shown twice.** "Import to Library" stores a reference to the file
   where it is, tags sync both ways, Edit, play, drag and favourites work on both. What separates
   them is navigation (a flat, filterable list against a folder tree). They can be one page with a
   source rail (item 1).
2. **The header is too heavy for the list it serves.** At 1100x700 with the filters open, the web
   Resource Library list is 200 px tall, two rows. Each page stacks four to six rows of controls
   over the list (items 8 to 12).
3. **The two UIs disagree on the same data.** The web lists 609 resources and 126 unused; Nano Q
   lists 728 and 135, from the same profile (item 20). Their toolbars put different filters up
   front and name the types differently (section 5).
4. **Several actions surprise or destroy without asking**: removing an index entry, starring a
   folder file (it is imported), bulk actions on rows the filter hides, a "Delete Unused" button on
   every pack row in Nano Q (items 21 to 27).
5. **Each UI builds the same list several times.** Nano Q has four row builders and three tag
   bars; the web has three row renderers. The Tones pages and the slot's browser have drifted
   apart in features and wording (items 3 and 4).

## 1. Consolidation

**1. One page for models and IRs, with a source rail (L, both).**
A library entry made from a folder file is a reference to that same file
(`core/src/uiclient/UiCommands.h`, "referenced in place rather than copied"; only a file on a
removable drive is copied). So the user sees one file in two tabs, with an "In Library" badge that
jumps between them. Proposed: one tab, "Models & IRs", laid out as Your Presets is:
- A rail at the left: Library (All, Favourites, each saved filter), then each saved folder as a
  tree, then "Add folder…".
- One toolbar, one row design, one bulk bar, one details panel.
- "In library" is a state of the row (an add button that becomes a tick), not a reason to change tab.
- The Tones strip drops to four tabs.

What it removes: the root select, the trash button, "Add Folder…", the default-folder star and home
buttons, the second copy of every filter, the "In Library" jump, the "Manage Local Folder Tags" /
"Manage Resource Library Tags" pair, and the status filter's library options.

**2. Until then, one toolbar grammar for both tabs (M, both).** Same order (search first, then
type, favourites, sort, then what only that tab has), same labels, the same favourites control, the
same bulk wording and the same place for the result count. Section 6 lists the wording.

**3. One row builder per UI, used by the page and by the slot's browser (M each).**
- Web: `FolderTab` already serves both the Tones tab and the dialog with an id prefix. The library
  list does not: `tonesPanel/resourcesTabRender.ts` and `resourceBrowser.ts` (`renderLibraryList`)
  are separate, with different action order, different delete wording, and different filters.
- Nano Q: four builders (`settings/LibrarySection.cpp:920`, `library/TonesFolders.cpp:1499`,
  `library/ResourceBrowser.cpp:431` and `:1317`). The dialog's rows have thumbnails, a right-click
  menu, keyboard handling and double click. The Tones pages' rows have none of those.

A "pick mode" flag covers the real differences: click previews, double click confirms, no bulk.

**4. Nano Q: shared pieces that exist three times (S to M).** The tag chip bar
(`LibrarySection.cpp:242`, `TonesFolders.cpp:1068`, `ResourceBrowser.cpp:866`), the drop-down
helper (three copies and one hand-rolled), the active-chain scan (`LibrarySection.cpp:859` and
`TonesFolders.cpp:701`, identical), the folder sort comparator (identical in two files), saved
roots and default-folder logic, and tag list parsing (four copies that split on different
characters, so a semicolon separates tags on one page and not the other).

**5. Nano Q: the Resource Library page lives in `settings/` (S).** `BuildLibrarySection` is in
`settings/LibrarySection.cpp` and its header, like `LibraryManager.h`'s, still says "Settings >
Library". Its only caller is `library/TonesPage.cpp`. Move it beside the other Tones pages.

**6. Two pack-grouping switches in Nano Q (S).** The dialog's group button writes the setting
`resources.library.groupPacks`, as the web does. The page's "Group by Tone" is separate state held
in memory, so the two do not follow each other and the page's choice is lost on restart.

**7. Default folder: keep it for slots, drop it from the Tones page (S, both).** The default is a
per-slot idea ("default for Amp Models"). On the Tones page the role is the vague "Resources", the
page already reopens where it was left, and the control costs two buttons.

## 2. Simplification

Measured list heights, web UI (CSS px):

| Window | Resource Library: header / list | Local Folders: header / list |
| --- | --- | --- |
| 1526x915 | 113 / 487 (filters closed) | 121 / 479 |
| 1100x700 | 159 / 200 (filters open) | 121 / 238 |
| 960x600 (compact) | 159 / 301 | 157 / 303 |

Nano Q at 1472x877 gives the list about 370 px with the filters closed; the chain strip above the
tabs takes about 80 px of the rest.

**8. Drop the status row (S, both).** It holds "Select all", "Showing 609 of 609 resources", the
storage figure and a permanent sentence of instructions ("Click ▶, press Enter, or drag onto a
signal chain node · Drop files to import."). Move the count to the end of the toolbar, show "Select
all" with the first ticked row (in the bulk bar), put the storage figure with cleanup (item 12) and
show the instructions once, in the empty state or a tooltip on ▶.

**9. Tags as a drop-down, not a row of chips (M, both).** The chip row is always there and shows
12 to 14 tags. On the test profile the most used tag has 5 entries of 609. Replace it with a
"Tags" button that opens the list with search and counts (the tag manager already has all of it),
and show only the active tags as chips. "Manage Tags…" and "+N more…" go into that list.

**10. One "kind" filter in place of Type and Category (M, both).** Category already implies type:
amp, pedal, preamp and full-rig are models; cab and reverb are IRs. One control (All, then the
model kinds, then the IR kinds) replaces two and brings the most useful filter to the front. Today
the web hides Category behind "Filters" and Nano Q hides it behind "Filters & cleanup".

**11. Demote Architecture and Creator (S, both).**
- Nano Q puts "All Arch" and "All Creators" on the first row and hides Sort; the web does the
  reverse. A1/A2 is a specialist filter and belongs under Filters in both.
- The Creator list had 181 entries on the test profile. Search already matches creators. Make "by
  <creator>" on a row a click-to-filter, as tag pills are, and drop the list.
- Nano Q shows Architecture when the type is IRs; the web hides it then.

**12. One way into cleanup (S, both).**
- The storage figure reads "App Data: 190.5 MB · 126 unused (65.7 MB)" on every visit. With the
  Resource Cleanup feature off, nothing on the page acts on it (**Live**, web: the cleanup row is
  hidden). Make the figure the button: it sets Status to Unused and offers "Remove unused".
- Drop the cleanup scope select. The type filter already says which kind.
- Nano Q's toggle is labelled "Filters & cleanup" whether or not cleanup is there
  (`LibrarySection.cpp:804`, **Live**).

**13. Folder navigation: seven controls to one (M, both).** The root select, trash, "Add Folder…",
Up, the default star, the home button and the breadcrumb all serve "where am I". Make the saved
folder the first breadcrumb segment, with a menu: the saved folders, "Add folder…", "Remove this
folder from the list…". Up stays. This also ends two confusions seen live in the web UI: the trash
icon reads as "delete this folder", and the star beside Up means "default folder" while the star on
every row means "favourite". Nano Q labels it "Set default", which is clearer.

**14. Folder status: eight options to three (S, both).** The select mixes four unrelated things:
library membership, favourites, Tone3000 match and the state of the index. Keep "All", "In
library", "Not in library". Favourites becomes the same control as on the library. Duplicates,
Missing and Offline are already chips beside the list and need no second home. "Tone3000 Matched"
is offered even with the Tone3000 feature off.

**15. Index tools in one menu (S, both).** "25736 indexed", "Reindex", "Remove Missing (N)" and
"Look up details (10 of 554)" are maintenance. Put them in one "…" menu on the folder bar and show
a chip only when something is wrong (missing or offline). In a plugin the row currently reads
"maintained by Standalone" and offers nothing.

**16. Row actions: the same four in both UIs (S, both).**
- Web: ▶ ★ ✎ ℹ 🗑 as icons, half faded until hover. Nano Q: ▶ ★ i "Edit" "More…" as text.
- Nano Q's "More…" holds "Rename..." and "Change category...", which "Edit" already does, and
  offers them and "Delete..." on built-in rows, which cannot be edited
  (`library/ResourceMenus.cpp:89`).
- Proposed for both: ▶ ★ ℹ and one menu (Edit…, Show in folder, Copy path, Delete…). The same menu
  on right click. Double click plays, as Enter does.

**17. Details: a short list, then everything (S to M, both).** The panel prints every metadata key
as it is stored: "ID", "Content Hash", "creator Id", "group Id", "model Id", and "Architecture"
twice (WaveNet, then A1) (**Live**, web). Show path, size, used by, tags and the capture's own
facts (gear, tone type, sample rate, date); put the rest under "All metadata".

**18. One Tone3000 action in details (S, both).** A matched entry shows a link "Open on
tone3000.com ↗", a button `Open "<title>" in Tone3000` and a button "Match on Tone3000"
(**Live**). Offer "Match" only when there is no match.

**19. Bulk bar (S, both).** "Add Tags…" and "Remove Tags…" can be one "Tags…" dialog that shows
the selection's tags as pills to remove and a box to add. Nano Q asks for comma-separated text
where the web has pills and suggestions for both.

## 3. Usability problems

Ordered by how much they can hurt.

**20. The two UIs count different libraries (M).** Same profile: web "Showing 609 of 609
resources", "126 unused (65.7 MB)"; Nano Q "Showing 728 of 728 resources", "135 unused (68.3 MB)"
(**Live**). The web removes duplicates by hash and path before listing
(`tonesPanel/resourcesTabRender.ts:34`); Nano Q's manager lists everything by design
(`LibraryManager.h:10`). On the web, 119 entries cannot be seen, tagged or deleted. A management
page should list them all and mark the copies.

**21. Removing an index entry asks nothing (S, both).** The ✕ on a missing or offline folder row
(web, `resourceBrowser/folderTab.ts:948`) and "Remove" (Nano Q, `TonesFolders.cpp:1675`) delete
the entry with its tags and its Tone3000 match at once. It is offered on offline rows too, where
the drive may only be unplugged, under a title that says "missing". Confirm it, and do not offer it
for offline files.

**22. Starring a folder file imports it (S, both).** The only sign is a toast, "Adding to
favourites" (`folderTab.ts:1079`, `TonesFolders.cpp:1629`). Dragging such a file to the chain also
imports at once, while ▶ imports only on Keep. Say "Added to your library and favourites", and
give drag the same Keep/Revert as ▶.

**23. Bulk actions reach rows the filter hides (S, both).** A ticked library row stays ticked
when the filter changes (`resourcesTab.ts:291`, `LibrarySection.cpp:445`), so "Delete Selected"
can delete what is not on screen. The Folders tab already prunes its selection to the list. Do the
same, or show "12 selected (5 hidden)".

**24. Nano Q: "Delete Unused" on every pack row (S).** It is the only button on a collapsed pack,
it is there for built-in packs and for packs with nothing unused (`LibrarySection.cpp:1258`,
**Live**). The web keeps it in the pack's Details tab, labelled with a count, and hides it at 0.

**25. Nano Q: deletes and cleanup finish silently (S).** The engine answers with
`resourceCleanupResult` (removed, skipped, in use). The web shows it; nothing in
`core/src/uiclient` or `nanoq/src` reads it. A cleanup that skipped everything looks the same as
one that worked.

**26. Nano Q: Edit writes "Local" into an empty category (S).** The popover pre-fills "Local"
(`ResourceMenus.cpp:801`), so Save on an uncategorised entry changes its category.

**27. Searches over all folders stop at 400 and filter after the cut (M, both).** The index query
is capped at 400 rows (`folderTab.ts:337`, `TonesFolders.cpp:492`). "In Library", "Not in
Library", "Favourites", "Matched" and the sort are then applied to those 400 in the UI, so matches
past the cap never show and "Sort: Size" is not the largest files. The web says "(truncated)";
Nano Q says nothing. Seen live: the chip reads "893 duplicates" and the list "400 matches
(truncated)". Send status and sort with the query and page the results.

**28. The same filter has two scopes (S, both).** "Duplicates" picked from the Status select
searches this folder and below; the "N duplicates" chip searches all folders. Turning a chip off
resets scope to "This folder" whatever it was before.

**29. Placeholder gear text in rows (S, both).** Rows read "tz-make tz-model" on both tabs
(**Live**). Tag suggestions skip it since `e9618573`; the row text
(`resourceBrowser/helpers.ts:201`, and the folder meta line in `ResourceIndex.cpp`) does not.

**30. "Sort: Name (A–Z)" is not A to Z (S, web).** It puts favourites first, then names
(`resourcesTabRender.ts:273`); on the test profile the list opened on a screen of starred entries
from across the alphabet (**Live**). Say so, or sort plainly: there is a favourites filter beside
it.

**31. Duplicates can be seen and not acted on (M, both).** A row shows "Dup ×3". The other copies
are listed only inside the row's details. Either group the copies under one row with "Show in
folder" for each, or reduce Duplicates to a line in the tools menu.

**32. "Look up details (10 of 554)" (S, both).** Ten files per click is deliberate, to keep
queries down, but the label does not explain it and the button sits in the header for good. Move
it to the tools menu and to the bulk bar ("Identify on Tone3000" for the ticked files), and say
what a click does.

**33. Nano Q's tick boxes (S).** Unticked, the box is a small text glyph; ticked, it becomes a
large dark tile and the row's text moves right (**Live**).

**34. Nano Q's Resource Library cannot import (S to M).** The web has "Import Files…" and takes
dropped files. The Nano Q page has neither; the ways in are the slot's "File...", Local Folders and
the Tone 3000 tab. The page also has no thumbnails, and the details card's picture was an empty dark square
when seen (**Live**, once; it may load late).

**35. Empty and loading states (S, both).**
- An empty library says "No resources match the current filters." in both UIs. It should say how
  to add something.
- Nano Q's Local Folders has no loading state: a listing that has not arrived reads "No folders or
  matching .nam / IR files here." (`TonesFolders.cpp:1850`). Its dialog shows "Loading...".

**36. Nano Q toolbar can go stale (S, inferred).** The tag chips, the creator and category lists
and the cleanup count rebuild when the page signature changes, and the signature holds filter
state and storage bytes, not library content (`TonesPage.cpp:68`). After a bulk tag or a rename
they may show old counts until the page is rebuilt. Not confirmed live.

**37. Where the bulk bar goes (S, both).** The web's floats over the bottom rows of the list and
covers them (**Live**). Nano Q's is inserted above the list and pushes it down. Use one, with room
left under the list for it.

**38. Things that work and are never shown (S, web).** Shift-click selects a range. Enter plays in
Local Folders, but only the library's hint says so. The keyboard highlight has its own style on the
library list and reuses "selected" on folders. Double click does nothing on a Tones row and
confirms in the dialog. There is no right-click menu on any of these lists.

**39. Small faults in the slot's browser, found on the way (S).**
- Web: the "Search" button does nothing typing has not done (`resourceBrowser.ts:435`). The "In
  Library" badge's tooltip says "click to view in Resource Library" where it is not clickable
  (`folderRows.ts:219`). The library tab hides entries whose file is missing.
- Nano Q: removing a saved folder asks nothing there (`ResourceBrowser.cpp:1620`) and asks on the
  Tones page. The sort button reads "Sort: Library" and its menu "Sort: In Library".

## 4. What each UI has that the other lacks

| | Web | Nano Q |
| --- | --- | --- |
| Library count on the test profile | 609 (copies removed) | 728 (everything) |
| First toolbar row | search, type, All / ★ Favourites, group, sort, Filters, Import Files… | search, type, arch, creators, ☆ Favourites |
| Behind the filters toggle | category, architecture, creator, source, status, cleanup | source, status, sort, grouping, category, cleanup |
| Type names | All Types / NAM Models / IRs | All Types / Amp Models / IRs |
| Folder type names | All Files / NAM Models / IRs (.wav / .ir) | All Files / NAM / IRs |
| Library row text | category, creator, A1/A2, gear, tone type, NAM/IR, origin, size, tag pills | "Amp Model" / "Cab IR", category, origin, creator, #tags |
| Row actions | ▶ ★ ✎ ℹ 🗑 | ▶ ★ i Edit More… |
| Thumbnails on the pages | yes | no |
| Import into the library | Import Files…, drop | none on the page |
| Pack actions | Create Blend, Delete Unused (N), in Details | Delete Unused on the header |
| Tag entry | pills with suggestions | comma-separated text with suggestions |
| Keyboard on rows | arrows and Enter | none |
| Result after delete or cleanup | shown | not shown |
| Add one folder file to the library | via favourite, drag, Keep or the bulk bar | "Add" on the row |
| Bulk bar | floats over the list | a row above the list |
| Result cap notice | "(truncated)" | none |

## 5. Wording

One term per thing, in both UIs and on both tabs.

| Thing | Seen today | Suggested |
| --- | --- | --- |
| The two types | NAM Models, Amp Models, NAM, Amp Model; IRs, IRs (.wav / .ir), IR / Cab, Cab IR | Models, IRs |
| Make a folder file a library entry | Import to Library, Add, "add it to your library", "local file reference(s)" | Add to library |
| Take away a library entry | Delete..., Delete Selected, Delete Unused, Remove unused | Delete (entries), Remove unused (cleanup) |
| Take a saved folder off the list | trash icon, Remove Folder | Remove from list |
| The index | indexed, Local Index, Reindex, Indexing…, Prune, "content hashes" | Scan, Rescan folders, "N files found" |
| Index states | Dup ×N, Missing, Moved, Offline | N copies, Not found, Moved, Drive not connected |
| Tone3000 lookup | Match on Tone3000, Look up details, Tone3000 Matched, "Found by content hash" | Identify on Tone3000 |
| Status filter | "All status" (Folders), "All Status" (Library) | one spelling |
| Search box | "Search models, IRs, gear, creators, tags…", "Filter name, tags, gear, creator…", "Search models and IRs…" | one placeholder |
| Path copied | "Path copied" (Library), "Copied path" (Folders) | Path copied |
| Play | "Load into selected or first compatible signal chain node" (web), "Listen to it in the first node of the chain that takes one" (Nano Q) | the Nano Q line |
| Storage | App Data, CLEANUP APP DATA | "Stored by the app" |

Nano Q's search does not look at gear; the web's does (`LibraryManager.cpp:387`). Tag matching is
case-insensitive on the library and exact on a Nano Q folder listing (`TonesFolders.cpp:817`).

## 6. Suggested order

1. **Safety and correctness, all S:** items 21, 22 (wording), 23, 24, 25, 26, 29, 30, then 20.
2. **Room for the list:** items 8, 12, 9, 16, 17, 18.
3. **Folders:** items 13, 14, 15, 28, then 27.
4. **Parity:** section 4's rows that are plain gaps (34, 33, 35), and the wording table.
5. **Structure:** items 3 to 6, then item 2, then item 1. Item 1 is far cheaper once each UI has
   one row builder.

## Not covered

- The Tone 3000 tab, Community Presets and Your Presets.
- Touch and the compact sheets beyond the two window sizes above.
- Plugin hosts: everything was seen in the standalone apps.
- Light and other themes.

## Outcome (2026-12-11)

Both tabs became one, **Models & IRs**, in both UIs. **Seen** means it was checked in the running
app on a copy of a real profile (web at 1280x800, 1100x700 and 960x600, Dark and Light; Nano Q at
1300x790 and 960x600). **Built** means the code is there and its tests pass, and it was not
exercised live.

| Item | Outcome |
| --- | --- |
| 1, 2 | Done, seen in both. One page with a source rail (Library: All, Favourites, saved filters; Folders: All folders, each saved folder) and one toolbar for every source. The rail is a drop-down at compact sizes. |
| 3 | Done. Web: `resourceBrowser/resourceRow.ts` draws the page's rows and the slot dialog's (seen in both). Nano Q: `library/ResourceRow.h` and `ResourceRows.cpp` (seen on the page and in the dialog). |
| 4, 5, 6 | Done, built. Nano Q's shared pieces are in `library/ModelsIrsWidgets.h`, the page is in `library/`, and both pack-grouping switches write `resources.library.groupPacks`. |
| 7 | Done, seen. The page has no default folder; a saved folder's menu is Rescan, Show in file manager, Remove from list…. |
| 8, 9, 10, 11 | Done, seen in both. No status row (the count ends the toolbar), Tags is a drop-down, one Kind filter, Architecture under Filters, a creator is a click on the row. |
| 12 | Built. "Remove unused…" is one entry in the tools menu and stays behind the `ResourceCleanup` feature, which is off. |
| 13, 14, 15 | Done, seen in both. Rail, Up and a breadcrumb; folder status is Any, In library, Not in library; Rescan, Identify on Tone3000, Manage tags and the storage figure are in the ⋯ menu. |
| 16 | Done, seen in both: listen, favourite, details, ⋯ (and add to library on a file). The ⋯ menu is also the right-click menu. |
| 17, 18 | Done, seen in both. A short details list with "All metadata" closed under it, and one Tone3000 action. |
| 19, 37 | Done, seen in both. One "Tags…" dialog; the bulk bar is docked under the list and the listen bar sits above it. |
| 20 | Done, seen: both UIs count the same library (models and IRs only). |
| 21, 22 | Built. Removing an index entry asks first; starring a file says it is being added to the library. |
| 23 | Done, seen on the web (a filter drops hidden rows from the selection); built in Nano Q. |
| 24, 25, 26 | Done. A pack row has no delete button (seen). A delete or a clean-up says what it removed and what it left (seen on the web; Nano Q's text is tested). Edit no longer writes "Local" into an empty category (built), and an edited entry whose file is gone stays "Not found" (seen). |
| 27, 28 | Done, seen. The engine filters, sorts and pages the index (`queryLocalIndex` with `offset`, `total`, `hasMore`), so a search over all folders is complete: 3,378 of 25,736 for one word, fetched 200 at a time. The source picked in the rail is the scope. |
| 29 | Done, seen in both, and widened: a "…-Null" gear or tone type is hidden too, and never suggested as a tag. |
| 30 | Done, seen. Name (A–Z) is A to Z, and both UIs now use one name order (`nameOrder.ts`, `NameOrder.h`): digits as numbers, no case. |
| 31 | Done, seen on the web: "N copies" opens every location of the file. Built in Nano Q (the badge was seen). A copy with its own file name now shows that name. |
| 32 | Done, seen in both: "Identify on Tone3000 (next 10 of N)". The lookup itself was not run. |
| 33, 34 | Done. Nano Q's tick boxes are one size and do not move the row (seen); "Import files…" is in its tools menu (built) and rows show their pictures (seen). |
| 35, 36 | Built, with the web's "Nothing matches" and its Clear filters seen. |
| 38 | Done on the web: right-click menu, keyboard highlight and Space to tick were seen. |
| 39 | Done. The web dialog's Search button is gone (seen); the rest is built. |

Left as it is, on purpose or for later:

- Nano Q's Edit takes tags as text separated by commas, where the web's has pills.
- The rail lists saved folders flat. Depth is the breadcrumb's job.
- The slot dialog keeps its own toolbar; only its rows are shared with the page.
- A folder source listed from the index is in the engine's order (by character, no case); the
  library and a folder's own listing use the shared name order.
- "Select all N" on the web counts the rows listed, so not the members of a closed pack.
- Not tried live: dragging a row onto a node, and Identify on Tone3000 (it queries Tone3000).