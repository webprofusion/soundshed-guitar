/** Tones > Models & IRs also lists what the player has made: blends, layouts and composite effects. */
import { beforeEach, describe, expect, it, vi } from "vitest";
import { readPagePart } from "./pageParts";
import type { RailModel } from "../ts/tonesPanel/models/view.js";

const on = vi.hoisted(() => ({ features: new Set<string>() }));
const render = vi.hoisted(() => ({ blends: vi.fn(), layouts: vi.fn(), composites: vi.fn() }));
vi.mock("../ts/featureFlags.js", async (original) => ({
  ...(await original<object>()),
  isFeatureEnabled: (id: string) => on.features.has(id),
}));
vi.mock("../ts/blendManager.js", () => ({ initBlendManager: vi.fn(), renderBlendList: render.blends }));
vi.mock("../ts/compositeEditor.js", () => ({ initCompositeEditor: vi.fn(), renderCompositeList: render.composites }));
vi.mock("../ts/layoutManager.js", () => ({ initLayoutManager: vi.fn(), renderLayoutList: render.layouts }));

const { Features } = await import("../ts/featureFlags.js");
const { availableCollections, collectionFromKey, showCollection, shownCollection } = await import("../ts/tonesPanel/models/collections.js");
const { collectionKey, parseSourceKey } = await import("../ts/tonesPanel/models/model.js");
const { railMenuItems, renderRail, sourceLabel } = await import("../ts/tonesPanel/models/view.js");

const rail = (active: RailModel["active"]): RailModel => ({
  library: true, libraryCount: 2, favouriteCount: 0, savedFilters: [], indexCount: null, folders: [],
  collections: availableCollections(), active,
});
const lists = () => Array.from(document.querySelectorAll<HTMLElement>("[data-collection]"));

describe("collections on the Models & IRs page", () => {
  beforeEach(() => {
    document.body.innerHTML = readPagePart("panels/tones-models.html");
    on.features = new Set([Features.BlendTools, Features.EffectLayouts, Features.CompositeEffects]);
    showCollection(null);
  });

  it("offers each list whose feature is on, under a heading of their own", () => {
    expect(availableCollections().map(({ id }) => id)).toEqual(["blends", "layouts", "composites"]);
    on.features = new Set([Features.BlendTools]);
    document.body.innerHTML = renderRail(rail({ group: "library", id: "all" }));
    expect(document.querySelectorAll("[data-source^='collections:']")).toHaveLength(1);
    expect(document.body.textContent).toContain("Collections");
    on.features.clear();
    expect(renderRail(rail({ group: "library", id: "all" }))).not.toContain("Collections");
    expect(railMenuItems(rail({ group: "library", id: "all" })).some((item) => item.label === "Collections")).toBe(false);
  });

  it("shows one list in place of the files, and the files again", () => {
    expect(lists().every((list) => list.hidden)).toBe(true);
    showCollection("layouts");
    expect(shownCollection()).toBe("layouts");
    expect(lists().filter((list) => !list.hidden).map((list) => list.dataset.collection)).toEqual(["layouts"]);
    expect(render.layouts).toHaveBeenCalled();
    expect(document.querySelector(".models-main")?.classList.contains("shows-collection")).toBe(true);
    showCollection(null);
    expect(lists().every((list) => list.hidden)).toBe(true);
    expect(document.querySelector(".models-main")?.classList.contains("shows-collection")).toBe(false);
  });

  it("marks the list on show, and no source of files, in the rail, the menu and its button", () => {
    const model = rail("blends");
    document.body.innerHTML = renderRail(model);
    expect(Array.from(document.querySelectorAll<HTMLElement>("[aria-pressed=true]"), (button) => button.dataset.source)).toEqual(["collections:blends"]);
    expect(railMenuItems(model).filter((item) => item.checked).map((item) => item.id)).toEqual(["collections:blends"]);
    expect(sourceLabel(model)).toBe("Blends");
  });

  it("knows a remembered list, and forgets one that is switched off or unknown", () => {
    expect(collectionFromKey(collectionKey("blends"))).toBe("blends");
    expect(parseSourceKey(collectionKey("blends"))).toBeNull();
    on.features.delete(Features.BlendTools);
    for (const key of ["collections:blends", "collections:other", "collections:", "library:all", 7, null]) {
      expect(collectionFromKey(key)).toBeNull();
    }
  });
});
