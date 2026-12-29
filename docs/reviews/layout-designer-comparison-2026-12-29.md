# Layout designer: the three UIs compared, 2026-12-29

The layout designer exists in the web UI, Nano Q and Rune. All three edit the same layout format, so they can be given the
same layout, tools and keys without changing any saved layout. This compares them and records why the
[specification](../ui-spec/designers.md#layout-designer) now describes one design taken from all three.

**How it was done.** The code of all three was read at `79825be0`. No UI was run and no product code was changed, so
anything about looks or feel still has to be seen in use. Faults found on the way are in
[open-questions.md](../ui-spec/open-questions.md#layout-designer). The three in step 1 of the
[order of work](#order-of-work) were fixed the same day, and are marked "fixed" below.

**Status: built.** All nine steps of the [order of work](#order-of-work) were done in all three UIs the same day. The
tables below show how each UI was before that, and are kept for the reasons behind the design. What is still open is in
[open-questions.md](../ui-spec/open-questions.md#layout-designer).

## The short version

- **The web UI has the best properties**: every setting, folding groups, a picker with thumbnails, a full colour picker,
  sliders, and the standard controls drawn for real.
- **Nano Q has the best surface**: guides, menus, copy and duplicate, stacking order, panning, wheel zoom, fit to window,
  live preview, and a save that keeps the designer open.
- **Rune is a careful copy of the web UI with better manners**: an Add list that is always in sight, a bypass footswitch
  ready to place, a preview that uses the whole window, a save error that stays on screen, and one-column small windows.
- The agreed design is therefore Nano Q's surface and commands, the web UI's properties, and Rune's Add list and preview.
- No UI is far from it. The web UI and Rune mostly need the surface and commands. Nano Q mostly needs the properties.

## What each UI had

**Yes**, **no**, or what differs. "Specification" is what the design asks for, and what all three now do.

### Window and tools

| | Web | Nano Q | Rune | Specification |
|---|---|---|---|---|
| Frame | Modal | Fills the window | Modal, up to 1400 × 1000 | Fills the window |
| Add tools | Icon rail; its lists replace the properties | One **Add** button with a menu | List always open on the left | Rune's list; Nano Q's button when narrower |
| Bypass footswitch ready to place | No | No | Yes | Yes |
| Add all remaining controls | No | Yes | Yes | Yes |
| New controls go to a free place | No, all in the centre | Yes | Only with add all | Yes |
| File actions | Footer | Toolbar, **More** when narrow | Footer | Toolbar, **More** when narrow |
| Unsaved mark | No | Yes | No | Yes |
| Status line | No | Yes | No | Yes |
| Size, grid step, kind of controls | Size and kind in the toolbar | In the layout's properties | As web | In the layout's properties |
| Small window | Tools above, panels below | Panel stays beside the surface | One scrolling column | Surface on top, tabs below. **No UI has this** |

### Surface

| | Web | Nano Q | Rune | Specification |
|---|---|---|---|---|
| Alignment guides | No | Yes | No | Yes |
| Snapping | Always | Only with the grid on | Always | Only with the grid on |
| Free placing with Alt | Yes | Yes | Yes | Yes |
| Pan by dragging, wheel zoom | No | Yes | No | Yes |
| Opens fitted to the window | No, 100% | Yes | Yes, at most 100% | Rune's |
| Fit button and key | No | Yes | No | Yes |
| Menu on an element | No | Yes | No | Yes |
| Cut, copy, paste, duplicate | Text, copy and paste only | Controls, text, rectangles | Text, copy and paste only | Nano Q's |
| Stacking order | No | Yes | No | Yes |
| Text edited in place | Yes | No | Yes | Yes |
| Standard controls | Drawn for real, not draggable | Draggable and sizable, drawn as a block | Drawn for real, not draggable | Both together |
| Background selected on the surface | Yes | From the list only | Yes | Yes |
| Stays inside the layout by its drawn size | No | Yes | No | Yes |
| Hidden rectangles outlined | No | Yes | No | Yes |

### Layers and properties

| | Web | Nano Q | Rune | Specification |
|---|---|---|---|---|
| Layers | Grouped, front-most first | Flat, back-most first | Grouped, front-most first | Web's |
| Folding groups | Yes, remembered | No | No | Web's |
| Colour | Full picker | Hex and 14 colours | Hue, saturation, lightness, and hex | Rune's sliders with Nano Q's ready-made colours |
| Follows while a colour is chosen | Some fields | Colours are picked at once | Yes | Yes |
| Opacity and scale | Sliders | Numbers | Sliders | Slider and number |
| Exact typed position | No, snaps | Yes | No, snaps | Yes |
| Align buttons | Pictures | Letters | Words | Pictures |
| Background can become an image | No | Yes | No | Yes |
| Background offsets | Yes | Only with a custom size | Yes | Yes |
| Label settings for model and IR selectors | Yes | No | Yes | Yes |
| Semibold, own font name, wider ranges | No | Yes | No | Yes |
| Older-version note | No | Yes | No | Yes |
| Filing an image | Drag to a tab | Chosen from a list | Chosen from a list | Both |

### Preview, undo and saving

| | Web | Nano Q | Rune | Specification |
|---|---|---|---|---|
| Preview plays the effect | No | Yes | Yes, with a note when it cannot | Rune's |
| Preview hides the panels | No | No | Yes | Yes |
| Undo steps | One per selection | One per field | One per field | One per field |
| Selection after undo | Cleared | Kept | Cleared | Kept |
| Step count in the tooltip | Yes | No | Yes | Yes |
| After saving | Closes | Stays open | Closes | Stays open |
| Effect then shows the saved layout | Yes (fixed) | Yes | Yes (fixed) | Yes |
| Failed save | Notification | Notification | Stays in the designer | Stays in the designer |
| Delete removes its rules | Yes (fixed) | Yes | Yes (fixed) | Yes |
| New layout leaves out advanced controls | No | Yes | No | Yes |
| Reset | At once | Asks | At once | At once |
| Ctrl/Cmd+S | No | Yes | No | Yes |

## Choices that could have gone the other way

- **Save keeps the designer open.** Designing is a loop of change, save, look. Closing each time means finding the way back
  in. The save question on closing still saves and closes in one step.
- **The window is filled, with no press outside to close.** The surface needs the room, and a stray press should not end the
  work.
- **Grid off means no snapping.** One control answers "why does it jump?", and touch gets a way to place freely without Alt.
  It changes what the grid button does in the web UI and Rune.
- **Typed numbers are exact.** Somebody who types 37 means 37.
- **Reset does not ask.** It can be undone. A question is kept for what cannot, such as **Delete**.
- **Standard controls became a choice in the layout's properties**, not a toolbar button. It is decided once for each
  design, and its name now matches the effect panel, which says **Standard controls**.
- **Size left the toolbar** for the same reason. The status line shows it.
- **New layouts leave out advanced parameters.** A reverb with forty parameters otherwise opens as a wall of knobs. **All
  remaining controls** puts them back in one press.
- **Small windows get tabs below the surface.** In one scrolling column the drawing scrolls away while its settings are
  changed.
- **Models and IRs can be chosen in preview.** Turning a knob there already changes the real effect, and a face with a
  model selector cannot be judged without a real name in it.

## Order of work

All done. Sizes were for one UI: **S** up to half a day, **M** a few days, **L** more.

1. **Faults that lose or hide work**: the saved layout that does not appear, rules left after deleting, a blend's layout
   without its controls. Fixed in the web UI and Rune the same day. The blend fault was in the web UI only.
2. **Saving and undo** (M): stay open, Ctrl/Cmd+S, the unsaved mark, one step per field, selection kept. Web UI and Rune.
3. **Surface** (L): guides, grid rule, pan, wheel zoom, fit, true-size limits. Web UI and Rune. Nano Q's rules for guides,
   copying and stacking are in `core/src/uiclient/LayoutEditing*`, with no drawing in them, and can be followed closely.
4. **Commands** (M): menu, cut, copy, paste, duplicate, stacking, keys. Web UI and Rune.
5. **Add list** (M): always open, free places, footswitch, all remaining. Web UI most, then Nano Q.
6. **Properties** (M): groups that fold, sliders, colour, selector labels, layer order. Nano Q most. Folding also in Rune.
7. **Preview** (M): live in the web UI, panels hidden in the web UI and Nano Q.
8. **Standard controls** (M): draggable in the web UI and Rune, drawn for real in Nano Q.
9. **Window and small windows** (M): all three, after a trial of the tabs.

## Left out on purpose

No UI has these, so they are not in the specification. In the order they would help:

1. **Selecting several elements**, to move, align and space them evenly. The largest gap left for laying out rows of knobs.
2. **A gradient editor.** In all three a gradient is typed as text.
3. **A list control for parameters with named choices.** They can only be a knob, slider or toggle now.
4. **Locking an element**, so that a large panel is not moved by mistake.
