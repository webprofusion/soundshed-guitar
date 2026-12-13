import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const showConfirmMock = vi.fn(async () => true);
const showPromptMock = vi.fn(async () => null);
const showNotificationMock = vi.fn();

vi.mock("../ts/dialogs.js", () => ({
  isDialogOpen: () => false,
  showConfirm: (...args: unknown[]) => showConfirmMock(...args),
  showPrompt: (...args: unknown[]) => showPromptMock(...args),
}));

vi.mock("../ts/notifications.js", () => ({
  showNotification: (...args: unknown[]) => showNotificationMock(...args),
}));

vi.mock("../ts/bridge.js", () => ({
  postMessage: vi.fn(),
}));

import { STANDARD_TAGS } from "../ts/presetTags.js";
import { showSelectionTagsModal } from "../ts/resourceBrowser/bulkTagModal.js";
import { aggregatedFacets, applyLocalIndexStatus } from "../ts/resourceBrowser/localIndexStore.js";
import { renderCompactTagBar } from "../ts/resourceBrowser/tagBar.js";
import { closeTagManagerModal, openTagManagerModal, refreshTagManagerModal } from "../ts/resourceBrowser/tagManagerModal.js";
import { createTagPillInput } from "../ts/resourceBrowser/tagPillInput.js";
import { openTagsPopover } from "../ts/tonesPanel/models/popovers.js";

describe("alphabetical tag lists and tag manager live refresh", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
    showConfirmMock.mockClear();
    showPromptMock.mockClear();
    showNotificationMock.mockClear();
  });

  afterEach(() => {
    closeTagManagerModal();
  });

  it("keeps STANDARD_TAGS sorted alphabetically", () => {
    const sorted = [...STANDARD_TAGS].sort((a, b) => a.localeCompare(b, undefined, { sensitivity: "base" }));
    expect([...STANDARD_TAGS]).toEqual(sorted);
  });

  it("sorts tag manager tags alphabetically by default and deletes on the first confirm when localIndexStatus arrives", async () => {
    applyLocalIndexStatus({
      facets: {
        categories: [{ resourceType: "nam", category: "amp", count: 3 }],
        tagCounts: [
          ["vintage", 5],
          ["blues", 2],
          ["Ambient", 1],
        ],
        namTagCounts: [
          ["vintage", 5],
          ["blues", 2],
          ["Ambient", 1],
        ],
        irTagCounts: [],
      },
    });

    const deletedTags: string[] = [];
    const active = new Set<string>();

    openTagManagerModal({
      title: "Manage tags",
      getTagCounts: () => aggregatedFacets().tagCounts,
      getActiveTags: () => active,
      onToggleFilter: () => {},
      onClearFilters: () => {},
      onRenameTag: () => {},
      onDeleteTag: (tag) => {
        deletedTags.push(tag);
      },
    });

    const sortSelect = document.querySelector<HTMLSelectElement>("#tag-manager-sort")!;
    expect(sortSelect.value).toBe("alpha");

    const names = (): string[] =>
      Array.from(document.querySelectorAll<HTMLElement>("#tag-manager-list .tag-manager-name")).map((el) => el.textContent ?? "");

    expect(names()).toEqual(["Ambient", "blues", "vintage"]);

    // Click Delete once and confirm.
    const deleteBlues = document.querySelector<HTMLButtonElement>("[data-action='delete'][data-tag='blues']")!;
    deleteBlues.click();
    await Promise.resolve();
    await Promise.resolve();

    expect(showConfirmMock).toHaveBeenCalledTimes(1);
    expect(deletedTags).toEqual(["blues"]);

    // Simulate engine replying with resourceLibrary FIRST (before localIndexStatus updates facets).
    refreshTagManagerModal();
    expect(names()).toEqual(["Ambient", "blues", "vintage"]);

    // Simulate engine replying with localIndexStatus SECOND (facets now updated).
    applyLocalIndexStatus({
      facets: {
        categories: [{ resourceType: "nam", category: "amp", count: 3 }],
        tagCounts: [
          ["vintage", 5],
          ["Ambient", 1],
        ],
        namTagCounts: [
          ["vintage", 5],
          ["Ambient", 1],
        ],
        irTagCounts: [],
      },
    });

    // Tag must disappear immediately without requiring a second Delete click.
    expect(names()).toEqual(["Ambient", "vintage"]);
  });

  it("sorts the Tags filter popover alphabetically including stray active tags", () => {
    const anchor = document.createElement("button");
    document.body.appendChild(anchor);

    openTagsPopover(anchor, {
      tags: () => [
        { tag: "zebra", count: 0, active: true },
        { tag: "vintage", count: 9, active: false },
        { tag: "Ambient", count: 2, active: false },
        { tag: "crunch", count: 4, active: true },
      ],
      toggle: () => {},
      manage: () => {},
    });

    const labels = Array.from(document.querySelectorAll<HTMLElement>(".models-popover-list .popup-menu-label")).map(
      (el) => el.textContent ?? "",
    );
    expect(labels).toEqual(["Ambient", "crunch", "vintage", "zebra"]);
  });

  it("sorts active and inactive chips alphabetically in the compact tag bar", () => {
    const bar = document.createElement("div");
    document.body.appendChild(bar);

    renderCompactTagBar(bar, {
      tagCounts: [
        { tag: "vintage", count: 10 },
        { tag: "lead", count: 7 },
        { tag: "Ambient", count: 3 },
        { tag: "clean", count: 5 },
      ],
      activeTags: new Set(["vintage", "clean"]),
      showManageButton: false,
    });

    const chipTags = Array.from(bar.querySelectorAll<HTMLButtonElement>(".preset-tag-filter-chip"))
      .map((el) => el.dataset.tag ?? "")
      .filter((t) => t && !t.startsWith("__"));
    expect(chipTags).toEqual(["clean", "vintage", "Ambient", "lead"]);
  });

  it("sorts selection tag pills alphabetically in the bulk tag modal", () => {
    void showSelectionTagsModal({
      subject: "3 items",
      total: 3,
      current: [
        { tag: "vintage", count: 3 },
        { tag: "Ambient", count: 1 },
        { tag: "crunch", count: 2 },
      ],
      suggestions: [],
    });

    const pills = Array.from(document.querySelectorAll<HTMLElement>(".models-tags-current .models-tag-toggle")).map(
      (el) => el.dataset.tag ?? "",
    );
    expect(pills).toEqual(["Ambient", "crunch", "vintage"]);

    document.querySelector<HTMLButtonElement>("[data-action='cancel']")?.click();
  });

  it("sorts tag autocomplete suggestions alphabetically in the pill input", () => {
    const container = document.createElement("div");
    document.body.appendChild(container);
    const pill = createTagPillInput({
      container,
      suggestions: ["vintage", "blues", "Ambient", "crunch"],
    });

    pill.focus();
    const suggestions = Array.from(container.querySelectorAll<HTMLElement>(".tag-pill-suggestion")).map(
      (el) => el.dataset.suggestTag ?? "",
    );
    expect(suggestions).toEqual(["Ambient", "blues", "crunch", "vintage"]);
    pill.destroy();
  });
});
