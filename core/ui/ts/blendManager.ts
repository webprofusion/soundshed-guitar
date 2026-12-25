import { uiState } from "./state.js";
import { openBlendEditorWithDefinition } from "./signalPathBlend.js";
import { postMessage } from "./bridge.js";
import { showNotification } from "./notifications.js";
import { showConfirm } from "./dialogs.js";
import type { BlendDefinition } from "./types.js";
import { escapeHtml } from "./utils.js";
import { collectBlendModelIds } from "./blendUtils.js";
import { findBlendUsage, formatBlendUsageReason, isBlendInUse } from "./blendUsage.js";
import { exportBlendArchive, importBlendArchive } from "./blendArchive.js";
import { tr, trHtml } from "./i18n.js";

const blendList = document.getElementById("blend-list");
const blendSearchInput = document.getElementById("blend-search-input") as HTMLInputElement | null;
const blendImportInput = document.getElementById("blend-import-input") as HTMLInputElement | null;

function newBlendId(): string {
  return typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

let initialized = false;
let searchFilter = "";

export function initBlendManager(): void {
  if (initialized) return;
  initialized = true;

  blendSearchInput?.addEventListener("input", () => {
    searchFilter = blendSearchInput.value.toLowerCase();
    renderBlendList();
  });

  // A new blend is saved only by the editor's Save.
  document.getElementById("blend-new-btn")?.addEventListener("click", () => {
    openBlendEditorWithDefinition({ id: newBlendId(), name: tr("blends.newBlend"), category: "amp", models: [], modelMappings: [], blendMode: "interpolate" });
  });
  document.getElementById("blend-import-btn")?.addEventListener("click", () => blendImportInput?.click());
  blendImportInput?.addEventListener("change", () => {
    const file = blendImportInput.files?.[0];
    blendImportInput.value = "";
    if (file) {
      void importBlendArchive(file, uiState.resourceLibrary).then((name) => {
        showNotification(name ? tr("blends.blendImported") : tr("common.importFailed"), name ?? tr("blends.theFileIsNotA"));
      });
    }
  });

  renderBlendList();
}

export function renderBlendList(): void {
  if (!blendList) return;

  const blends = uiState.blendLibrary ?? [];
  const filtered = (
    searchFilter
      ? blends.filter((blend) => {
          const haystack = [
            blend.id,
            blend.name,
            blend.category,
            blend.toneGroupId ?? "",
            blend.toneGroupTitle ?? "",
            ...(blend.parameters ?? []),
          ]
            .join(" ")
            .toLowerCase();
          return haystack.includes(searchFilter);
        })
      : [...blends]
  ).sort((a, b) =>
    (a.name || a.id).localeCompare(b.name || b.id, undefined, { sensitivity: "base" }) || a.id.localeCompare(b.id),
  );

  if (!filtered.length) {
    blendList.innerHTML = `
      <div class="composite-empty">
        ${searchFilter ? trHtml("blends.noBlendsMatchYourSearch") : trHtml("blends.noBlendsDefinedYet")}
      </div>`;
    return;
  }

  blendList.innerHTML = filtered
    .map((blend) => {
      const modelCount = collectBlendModelIds(blend).length;
      const paramCount = blend.parameters?.length ?? 0;
      const mode = blend.blendMode ?? "interpolate";
      // A factory blend comes back with its archive, so it offers no Delete. Saving an edit
      // makes a copy of the user's own, which can be deleted to go back to the factory one.
      const usage = findBlendUsage(blend.id);
      const inUse = isBlendInUse(usage);
      const inUseReason = inUse ? formatBlendUsageReason(usage) : "";
      const deleteTitle = inUseReason || tr("common.delete");
      const deleteDisabledAttr = inUse ? " disabled" : "";
      const deleteButton = blend.factory
        ? ""
        : `<button class="blend-delete-btn advanced-action-btn danger" data-blend-id="${escapeHtml(blend.id)}" title="${escapeHtml(deleteTitle)}"${deleteDisabledAttr}>${trHtml("common.delete")}</button>`;
      return `
        <div class="composite-list-item" data-blend-id="${escapeHtml(blend.id)}">
          <div class="composite-list-info">
            <span class="composite-list-name">${escapeHtml(blend.name || blend.id)}</span>
            <span class="composite-list-meta">${trHtml("blends.modelsParams", { factory: blend.factory ? trHtml("common.factory2") : "", inUse: inUse ? trHtml("common.inUse") : "", category: escapeHtml(blend.category || "amp"), modelCount, paramCount, mode: escapeHtml(mode) })}</span>
            ${blend.toneGroupTitle ? `<span class="composite-list-desc">${escapeHtml(blend.toneGroupTitle)}</span>` : ""}
          </div>
          <div class="composite-list-actions">
            <button class="blend-edit-btn advanced-action-btn" data-blend-id="${escapeHtml(blend.id)}" title="${trHtml("common.edit")}">${trHtml("common.edit")}</button>
            <button class="blend-export-btn advanced-action-btn" data-blend-id="${escapeHtml(blend.id)}" title="${trHtml("blends.exportAsNamzWithIts")}">${trHtml("common.export")}</button>
            ${deleteButton}
          </div>
        </div>
      `;
    })
    .join("");

  blendList.querySelectorAll(".blend-edit-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const blendId = (btn as HTMLElement).dataset.blendId ?? "";
      if (!blendId) return;
      const blend = (uiState.blendLibrary ?? []).find((entry) => entry.id === blendId);
      if (!blend) {
        showNotification(tr("blends.blendNotFound"));
        return;
      }
      const clone = JSON.parse(JSON.stringify(blend)) as BlendDefinition;
      openBlendEditorWithDefinition(clone);
    });
  });

  blendList.querySelectorAll(".blend-export-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const blend = (uiState.blendLibrary ?? []).find((entry) => entry.id === (btn as HTMLElement).dataset.blendId);
      if (blend) {
        void exportBlendArchive(blend, uiState.resourceLibrary);
      }
    });
  });

  blendList.querySelectorAll(".blend-delete-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const el = btn as HTMLButtonElement;
      if (el.disabled) return;
      const blendId = el.dataset.blendId ?? "";
      if (!blendId) return;
      void confirmDeleteBlend(blendId);
    });
  });
}

async function confirmDeleteBlend(blendId: string): Promise<void> {
  const blend = (uiState.blendLibrary ?? []).find((entry) => entry.id === blendId);
  if (!blend) {
    showNotification(tr("blends.blendNotFound"));
    return;
  }

  const reason = formatBlendUsageReason(findBlendUsage(blendId));
  if (reason) {
    showNotification(tr("common.deleteBlocked"), reason);
    return;
  }

  const confirmed = await showConfirm(
    tr("blends.deleteBlendThisCannotBe", { original: blend.name || blend.id }),
    tr("common.deleteBlend"),
    { ok: tr("common.delete"), danger: true },
  );
  if (!confirmed) {
    return;
  }

  postMessage({
    type: "deleteBlendDefinition",
    blendId,
  });
}


