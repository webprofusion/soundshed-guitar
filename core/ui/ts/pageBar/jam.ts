/**
 * The bars over the Jam sections in a phone-sized window (bar.ts). The Scale Guide's three guides are
 * in the menu of the sections, a press less away than its tabs.
 */

import { tr } from "../i18n.js";
import { onScaleGuideClick } from "../scaleGuide/panel.js";
import {
  buttonChoices, choiceButton, closeAfter, iconButton, menuButton, moreButton, offeredButtons, openBarPanel, openChoices,
  searchField, type Choice, type PageBar, type PageBarSpec,
} from "./bar.js";

const SECTIONS_ROW = "#panel-jam .tone-sharing-browse-nav";
const press = (selector: string) => (): void => document.querySelector<HTMLElement>(selector)?.click();

function jamPages(): Choice[] {
  return offeredButtons("#panel-jam .tone-sharing-browse-nav .tone-sharing-nav-btn").flatMap((button): Choice[] => {
    const shown = button.classList.contains("active");
    if (button.id !== "jam-section-scales") {
      return [{ label: button.textContent?.trim() ?? "", shown, press: () => button.click() }];
    }
    return buttonChoices(".sg-tabs [data-sg-mode]").map((guide) => ({
      label: guide.label,
      shown: shown && guide.shown,
      press: () => {
        button.click();
        if (!guide.shown) guide.press();
      },
    }));
  });
}

function jamBar(id: string, label: string, watches: string, fill: (bar: PageBar) => () => void): PageBarSpec {
  return {
    id: `jam-${id}`,
    label,
    host: "#panel-jam .jam-panel",
    watches: [`${SECTIONS_ROW}, .sg-tabs`, watches].filter(Boolean).join(", "),
    fill(bar) {
      const page = choiceButton(bar.lead, tr("jam.jamSections"), jamPages, "page-bar-page");
      const sync = fill(bar);
      const section = document.getElementById(`jam-section-${id}`);
      return () => {
        bar.root.hidden = !section?.classList.contains("active");
        page();
        sync();
      };
    },
  };
}

const backingTracks = jamBar("backing-tracks", tr("jam.backingTracks"), "", (bar) => {
  searchField(bar, "#jam-search-input");
  iconButton(bar.find, "ui-search", tr("common.search"), press("#jam-search-button"));
  return () => undefined;
});

// ── Scales, Chords and Arpeggios ───────────────────────────────────────────────

/** All, or a position by its number and, where it has one, the shape or the string it starts on. */
function positions(): Array<Choice & { hint: string; number: string }> {
  return Array.from(document.querySelectorAll<HTMLElement>("#sg-positions [data-sg-position]")).map((button) => {
    const hint = button.querySelector("small")?.textContent ?? "";
    const number = button.firstChild?.textContent ?? "";
    return { label: `${number} ${hint}`.trim(), hint, number, shown: button.classList.contains("active"), press: () => button.click() };
  });
}

function neckPanel(anchor: HTMLElement): void {
  openBarPanel({
    anchor,
    label: tr("jam.instrumentTuningCapoAndHand"),
    alignEnd: true,
    build(panel) {
      panel.root.classList.add("page-panel-neck");
      panel.borrow(".sg-bar-end");
      panel.borrow("#sg-arp-row");
      panel.borrow("#sg-progression-edit");
      closeAfter(panel, "#sg-progression-edit");
      panel.legend(tr("common.playVolume"));
      panel.borrow("#sg-volume");
      panel.borrow(".sg-setup-panel");
      panel.root.addEventListener("click", onScaleGuideClick);
    },
  });
}

const scales = jamBar("scales", tr("common.scales"), "#sg-positions", (bar) => {
  bar.borrow(".sg-field-key", bar.find);
  bar.borrow("#sg-scale-field", bar.find);
  bar.borrow("#sg-progression-field", bar.find);
  bar.borrow("#sg-chord-field", bar.find);
  const position = menuButton(bar.find, tr("common.position"), (anchor) => openChoices(anchor, tr("common.position"), positions()));
  bar.borrow("#sg-play", bar.tail);
  iconButton(bar.tail, "ui-instrument", tr("jam.instrumentTuningCapoAndHand"), neckPanel);
  // Play is worked by its data attribute, which the guide listens for on itself.
  bar.tail.addEventListener("click", onScaleGuideClick);
  return () => {
    const chords = document.querySelector('.sg-tabs [data-sg-mode="chord"]')?.classList.contains("active");
    const what = chords ? tr("common.shape") : tr("common.position");
    const all = positions();
    const at = all.findIndex((choice) => choice.shown);
    // "All" alone would not say of what.
    position.show(at > 0 ? `${what} ${all[at].number}${all[at].hint ? ` · ${all[at].hint}` : ""}` : `${what}: ${tr("common.all")}`);
    position.button.title = what;
  };
});

// ── Riff Library ───────────────────────────────────────────────────────────────

const riffs = jamBar("riffs", tr("jam.riffLibrary"), "#riff-filter-group, #riff-library-tags-btn", (bar) => {
  searchField(bar, "#riff-library-search");
  const filter = menuButton(bar.find, tr("common.filter"), (anchor) => openBarPanel({
    anchor,
    label: tr("common.filter"),
    build(panel) {
      panel.choices(tr("jam.show"), () => buttonChoices("#riff-filter-group button"));
      panel.borrow("#riff-library-tags-btn");
      panel.borrow(".riff-use-preset-toggle");
    },
  }));
  bar.borrow("#riff-open-capture-modal", bar.tail);
  moreButton(bar.tail, () => [
    { label: tr("common.import2"), press: press("#riff-import-file-btn") },
    { label: tr("common.refresh"), press: press("#riff-library-refresh-btn") },
  ]);
  return () => {
    const tags = Number(document.querySelector("#riff-library-tags-btn .models-count-badge")?.textContent) || 0;
    const all = document.querySelector('[data-riff-filter="all"]')?.classList.contains("active") ?? true;
    filter.show(tr("common.filter"), tags + Number(!all));
  };
});

// ── Practice Tool ──────────────────────────────────────────────────────────────

const PROJECTS = "#practice-tool-project-select";
const SAVE = "#practice-tool-project-save";
const DELETE = "#practice-tool-project-delete";

const practice = jamBar("practice-tool", tr("common.practiceTool"), `${PROJECTS}, ${SAVE}, ${DELETE}`, (bar) => {
  const projects = bar.borrow(PROJECTS, bar.find) as HTMLSelectElement | null;
  const save = menuButton(bar.tail, tr("common.save"), (anchor) => openBarPanel({
    anchor,
    label: tr("common.save"),
    alignEnd: true,
    build(panel) {
      panel.borrow("#practice-tool-project-name");
      panel.borrow(".practice-tool-project-preset-toggle");
      panel.borrow("#practice-tool-project-hint");
      const buttons = document.createElement("div");
      buttons.className = "page-panel-buttons";
      panel.root.append(buttons);
      panel.borrow(DELETE, buttons);
      panel.borrow(SAVE, buttons);
      closeAfter(panel, `${SAVE}, ${DELETE}`);
    },
  }));
  save.show(tr("common.save"));
  const isOn = (selector: string): boolean => document.querySelector<HTMLButtonElement>(selector)?.disabled === false;
  return () => {
    bar.find.hidden = (projects?.options.length ?? 0) < 2;
    // With no track open and no project chosen there is nothing to save or delete.
    save.button.hidden = !isOn(SAVE) && !isOn(DELETE);
  };
});

export const JAM_BARS: readonly PageBarSpec[] = [backingTracks, scales, riffs, practice];
