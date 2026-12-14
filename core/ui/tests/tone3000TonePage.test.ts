/**
 * The Tone 3000 tab's tone page (ts/tone3000TonePage.ts) and what it works out without the DOM
 * (ts/tone3000TonePageModel.ts): the "Similar tones" search, the description's markup, the
 * licence label, which models start ticked, the rows' cache, and the race the old Details dialog
 * had, where a slow model list for an earlier tone replaced the list of the tone now shown.
 */
// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import type { Tone3000Model, Tone3000Tone } from "../ts/tone3000ApiTypes";

vi.mock("../ts/notifications.js", () => ({ showNotification: vi.fn() }));
vi.mock("../ts/tone3000Discover.js", () => ({ getTone3000HotListRank: () => null }));
vi.mock("../ts/tone3000.js", () => ({
  ensureTone3000Session: vi.fn(async () => undefined),
  getTone3000SignedInUsername: () => "",
  isTone3000AuthReady: () => true,
  isTone3000SignedIn: () => false,
  subscribeTone3000OAuthStatus: () => () => undefined,
  tone3000AuthenticatedFetch: vi.fn(async () => ({ ok: true, json: async () => ({ data: [] }) })),
}));

const model = await import("../ts/tone3000TonePageModel.js");
const page = await import("../ts/tone3000TonePage.js");

const tone = (fields: Partial<Tone3000Tone>): Tone3000Tone => ({ id: 1, title: "Tone", ...fields }) as unknown as Tone3000Tone;
const nam = (id: number, name: string): Tone3000Model => ({ id, name }) as unknown as Tone3000Model;

describe("pickTone3000SimilarSearch", () => {
  it("searches for the captured gear first", () => {
    const similar = model.pickTone3000SimilarSearch(tone({ makes: [{ name: " Marshall JCM800 " }], tags: [{ name: "crunch" }], gear: "amp" } as Partial<Tone3000Tone>));
    expect(similar).toEqual({ query: "Marshall JCM800", label: "Marshall JCM800" });
  });

  it("falls back to the first tag that describes a sound, kept to the tone's gear", () => {
    const similar = model.pickTone3000SimilarSearch(tone({ tags: [{ name: "NAM" }, { name: "A2" }, { name: "british crunch" }], gear: "amp-cab" } as Partial<Tone3000Tone>));
    expect(similar).toEqual({ query: "british crunch", gear: "full-rig", label: "british crunch" });
  });

  it("gives nothing when there is no gear or useful tag", () => {
    expect(model.pickTone3000SimilarSearch(tone({ tags: [{ name: "nam" }] } as Partial<Tone3000Tone>))).toBeNull();
  });
});

describe("formatTone3000Description", () => {
  it("escapes, links URLs and keeps paragraphs", () => {
    const html = model.formatTone3000Description("Hi <b>there</b>\nsee https://example.com/a?b=1.\r\n\r\nSecond");
    expect(html).toBe(
      "<p>Hi &lt;b&gt;there&lt;/b&gt;<br />see <a href=\"https://example.com/a?b=1\" rel=\"noopener\">https://example.com/a?b=1</a>.</p><p>Second</p>",
    );
  });

  it("does not link other schemes or break out of the attribute", () => {
    const html = model.formatTone3000Description("javascript:alert(1) https://x.test/\"onmouseover=1");
    expect(html).not.toContain("href=\"javascript");
    expect(html).not.toMatch(/href="[^"]*"onmouseover/);
  });

  it("is empty for no text", () => {
    expect(model.formatTone3000Description("  \n ")).toBe("");
    expect(model.formatTone3000Description(null)).toBe("");
  });
});

describe("describeTone3000Licence", () => {
  it("names the licences Tone3000 uses", () => {
    expect(model.describeTone3000Licence("t3k")).toBe("Tone3000 licence");
    expect(model.describeTone3000Licence("cc0")).toBe("CC0");
    expect(model.describeTone3000Licence(null)).toBeNull();
  });
});

describe("initialTone3000ModelSelection", () => {
  const models = [nam(1, "a"), nam(2, "b"), nam(3, "c")];

  it("ticks the models not in the library yet", () => {
    expect([...model.initialTone3000ModelSelection(models, new Set(["2"]))]).toEqual(["1", "3"]);
  });

  it("ticks all of them when every one is in the library", () => {
    expect([...model.initialTone3000ModelSelection(models, new Set(["1", "2", "3"]))]).toEqual(["1", "2", "3"]);
  });
});

describe("the rows' cache", () => {
  it("keeps a row for an hour", () => {
    model.clearTone3000RowCache();
    const tones = [tone({ id: 5 })];
    model.storeTone3000Row("creator:a", tones, 1_000);
    expect(model.getCachedTone3000Row("creator:a", 1_000 + 59 * 60_000)).toBe(tones);
    expect(model.getCachedTone3000Row("creator:a", 1_000 + 61 * 60_000)).toBeNull();
  });

  it("drops the oldest rows past its limit", () => {
    model.clearTone3000RowCache();
    for (let i = 0; i < 30; i += 1) {
      model.storeTone3000Row(`similar:${i}`, [], 1_000);
    }
    expect(model.getCachedTone3000Row("similar:0", 1_000)).toBeNull();
    expect(model.getCachedTone3000Row("similar:29", 1_000)).toEqual([]);
  });
});

describe("the tone page", () => {
  document.body.innerHTML = `<div id="page" hidden></div>`;
  const root = document.getElementById("page") as HTMLElement;
  let finishA: (models: Tone3000Model[]) => void = () => undefined;
  const fetchModels = vi.fn((which: Tone3000Tone) =>
    which.id === 1
      ? new Promise<Tone3000Model[]>((resolve) => { finishA = resolve; })
      : Promise.resolve([nam(20, "B model")]));
  const importModels = vi.fn(async () => undefined);
  const onClose = vi.fn();
  page.initTone3000TonePage(root, {
    fetchModels,
    importModels,
    browseCreator: vi.fn(),
    searchFor: vi.fn(),
    backLabel: () => "Back to Discover",
    onClose,
  });

  it("keeps a slow model list for an earlier tone off the tone now shown", async () => {
    page.openTone3000TonePage(tone({ id: 1, title: "Tone A", license: "cc-by", models_count: 2 }));
    expect(root.hidden).toBe(false);
    expect(root.querySelector(".t3k-back")?.textContent).toContain("Back to Discover");
    expect(root.querySelector(".t3k-page-facts")?.textContent).not.toContain("CC BY");

    page.openTone3000TonePage(tone({ id: 2, title: "Tone B", license: "t3k", models_count: 1 }));
    await vi.waitFor(() => expect(root.querySelector(".t3k-page-models")?.textContent).toContain("B model"));
    expect(root.querySelector(".t3k-back")?.textContent).toContain("Back to Tone A");
    expect(root.querySelector(".t3k-page-facts")?.textContent).not.toContain("Tone3000 licence");
    expect(root.querySelector('[data-t3k-action="blend"]')).toBeNull();

    finishA([nam(10, "A model one"), nam(11, "A model two")]);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(root.querySelector(".t3k-page-models")?.textContent).not.toContain("A model");

    (root.querySelector('[data-t3k-action="import"]') as HTMLButtonElement).click();
    await vi.waitFor(() => expect(importModels).toHaveBeenCalled());
    const [importedTone, importedModels] = importModels.mock.calls[0] as unknown as [Tone3000Tone, Tone3000Model[]];
    expect(importedTone.id).toBe(2);
    expect(importedModels.map((m) => m.id)).toEqual([20]);
  });

  it("steps back to the earlier tone with its own list, then closes", async () => {
    const fetchesBefore = fetchModels.mock.calls.length;
    (root.querySelector('[data-t3k-action="back"]') as HTMLButtonElement).click();
    expect(root.querySelector(".t3k-page-title")?.textContent).toBe("Tone A");
    expect(root.querySelector(".t3k-page-models")?.textContent).toContain("A model one");
    expect(root.querySelector('[data-t3k-action="blend"]')).not.toBeNull();
    expect(fetchModels.mock.calls.length).toBe(fetchesBefore);

    (root.querySelector('[data-t3k-action="back"]') as HTMLButtonElement).click();
    expect(page.isTone3000TonePageOpen()).toBe(false);
    expect(root.hidden).toBe(true);
    expect(onClose).toHaveBeenCalled();
  });
});
