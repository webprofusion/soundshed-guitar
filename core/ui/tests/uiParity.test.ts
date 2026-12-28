import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { SHARED_PRACTICE_FADER_SPECS } from "../ts/generated/uiShared";

// Tables the native UIs still keep by hand. Until each is generated from one file, this reads
// their sources and holds them to the web UI's (docs/reviews/ui-duplication-review-2026-12-16.md).
const source = (path: string): string => readFileSync(resolve(__dirname, "../../..", path), "utf8");

describe("shared values", () => {
  it("give the Practice Tool speed the engine's range", () => {
    const support = source("core/src/controller/internal/PracticeToolSupport.h");
    const limit = (name: string): number => Number(new RegExp(`${name} = ([\\d.]+);`).exec(support)?.[1]);
    expect(SHARED_PRACTICE_FADER_SPECS.speed.min).toBe(limit("kPracticeToolMinSpeed"));
    expect(SHARED_PRACTICE_FADER_SPECS.speed.max).toBe(limit("kPracticeToolMaxSpeed"));
  });
});

describe("the Help page", () => {
  const { assembleHtml } = createRequire(import.meta.url)("../scripts/assemble-html.js") as { assembleHtml: () => { html: string } };
  const shared = JSON.parse(source("core/ui/data/ui-shared.json")) as {
    helpTopics: { title: string; body: string; only?: string[]; linkUrl?: string }[];
  };

  it("shows the shared topics meant for the web, in order, with their links", () => {
    // Only this panel: parsing the whole page takes seconds on a busy machine.
    const panel = '<div class="equipment-tab-panel"';
    const { html } = assembleHtml();
    const start = html.indexOf(`${panel} id="equipment-tab-help"`);
    const end = html.indexOf(panel, start + 1);
    expect(start).toBeGreaterThan(-1);
    document.body.innerHTML = html.slice(start, end < 0 ? undefined : end);
    const sections = [...document.querySelectorAll("#equipment-tab-help .help-section")].map((section) => ({
      title: section.querySelector("h3")?.textContent,
      body: section.querySelector("p")?.textContent,
      link: section.querySelector("a")?.getAttribute("href") ?? undefined,
    }));
    expect(sections).toEqual(shared.helpTopics
      .filter((topic) => !topic.only || topic.only.includes("web"))
      .map(({ title, body, linkUrl }) => ({ title, body, link: linkUrl })));
  });
});
