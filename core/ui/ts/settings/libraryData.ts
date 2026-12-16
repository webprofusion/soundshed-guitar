/**
 * The library list as data: flattening the NAM/IR/FX libraries into one shape,
 * deduplicating it, and deriving the facets the filters offer.
 */

import { getAudioFxLibrary, getIrLibrary } from "../dataLibraries.js";
import { uiState } from "../state.js";
import type { LibraryResource } from "../types.js";
import { escapeHtml } from "../utils.js";
import { Links } from "../generated/appConfig.js";
import { tr, trHtml } from "../i18n.js";

export type LibraryItem = {
  type: string;
  id: string;
  name: string;
  category: string;
  description: string;
  filePath: string;
  tags?: string[];
  metadata?: Record<string, string>;
  fileMissing?: boolean;
  fileSizeBytes?: number;
  inAppData?: boolean;
  inUse?: boolean;
  usedBy?: string[];
  usedByCount?: number;
};

export function normalizeLibraryFilterValue(value: string): string {
  return value.trim().replace(/\s+/g, " ").toLowerCase();
}

export function splitLibraryTags(raw: string): string[] {
  return raw
    .split(/[,;/|]/g)
    .map((tag) => tag.trim())
    .filter((tag) => Boolean(tag));
}

export const RESOURCE_TAG_MAX_CHARS = 24;

export function truncateTagLabel(tag: string, maxChars = RESOURCE_TAG_MAX_CHARS): string {
  const chars = Array.from(tag);
  if (chars.length <= maxChars) {
    return tag;
  }
  return `${chars.slice(0, maxChars).join("")}…`;
}

/**
 * Replaces `oldTag` (matched case-insensitively) with `newTag` in `tags`, or removes it
 * when `newTag` is null/blank. Deduplicates case-insensitively while preserving order.
 */
export function replaceTagInList(
  tags: string[],
  oldTag: string,
  newTag: string | null,
): { tags: string[]; changed: boolean } {
  const targetNorm = normalizeLibraryFilterValue(oldTag);
  const replacement = newTag?.trim() ?? "";
  const seen = new Set<string>();
  const out: string[] = [];
  let changed = false;

  for (const raw of tags) {
    const trimmed = raw.trim();
    if (!trimmed) {
      continue;
    }
    const norm = normalizeLibraryFilterValue(trimmed);
    if (norm === targetNorm) {
      changed = true;
      if (replacement) {
        const repNorm = normalizeLibraryFilterValue(replacement);
        if (!seen.has(repNorm)) {
          seen.add(repNorm);
          out.push(replacement);
        }
      }
      continue;
    }
    if (!seen.has(norm)) {
      seen.add(norm);
      out.push(trimmed);
    }
  }

  return { tags: out, changed };
}

/**
 * Returns true when any built-in library resource carries `tag` (case-insensitively).
 * Built-in resources are read-only, so only non-built-in tags can be renamed library-wide.
 */
export function isBuiltInTag(items: LibraryItem[], tag: string): boolean {
  const targetNorm = normalizeLibraryFilterValue(tag);
  if (!targetNorm) {
    return false;
  }
  return items.some(
    (item) =>
      inferResourceOrigin(item.filePath, item.metadata) === "built-in"
      && getLibraryItemTags(item).some((t) => normalizeLibraryFilterValue(t) === targetNorm),
  );
}

export function getLibraryItemTags(item: LibraryItem): string[] {
  const tags = new Set<string>();

  (item.tags ?? []).forEach((tag) => {
    const value = tag.trim();
    if (value) {
      tags.add(value);
    }
  });

  const metadataTags = item.metadata?.tags;
  if (typeof metadataTags === "string") {
    splitLibraryTags(metadataTags).forEach((tag) => tags.add(tag));
  }

  return Array.from(tags);
}

export function getLibraryItemCreator(item: LibraryItem): string {
  const metadata = item.metadata ?? {};
  return (
    metadata.creatorName
    ?? metadata.authorUsername
    ?? metadata.modeledBy
    ?? metadata.creator
    ?? metadata.provider
    ?? ""
  ).trim();
}

export function getLibraryItemFacets(items: LibraryItem[]): { tags: string[]; creators: string[] } {
  const tags = new Set<string>();
  const creators = new Set<string>();

  items.forEach((item) => {
    getLibraryItemTags(item).forEach((tag) => tags.add(tag));
    const creator = getLibraryItemCreator(item);
    if (creator) {
      creators.add(creator);
    }
  });

  return {
    tags: Array.from(tags).sort((a, b) => a.localeCompare(b)),
    creators: Array.from(creators).sort((a, b) => a.localeCompare(b)),
  };
}

export function getLibraryItems(): LibraryItem[] {
  const items: LibraryItem[] = [];
  const builtInModels = getAudioFxLibrary();
  const builtInIrs = getIrLibrary();

  builtInModels.forEach((model) => {
    items.push({
      type: "nam",
      id: model.id,
      name: humanizeId(model.id),
      category: "Built-in",
      description: "",
      filePath: model.filePath,
      metadata: { source: "built-in" },
    });
  });

  builtInIrs.forEach((ir) => {
    items.push({
      type: "ir",
      id: ir.id,
      name: humanizeId(ir.id),
      category: "Built-in",
      description: "",
      filePath: ir.filePath,
      metadata: { source: "built-in" },
    });
  });

  const library = uiState.resourceLibrary ?? {};
  Object.entries(library).forEach(([type, resources]) => {
    if (!Array.isArray(resources)) {
      return;
    }
    resources.forEach((res) => {
      if (!res || typeof res !== "object") {
        return;
      }
      const entry = res as LibraryResource;
      const entryFilePath = entry.filePath ?? "";
      items.push({
        type,
        id: entry.id ?? "",
        name: entry.name ?? entry.id ?? "",
        category: entry.category ?? "Imported",
        description: entry.description ?? "",
        filePath: entryFilePath,
        tags: entry.tags ?? undefined,
        metadata: entry.metadata ?? { source: "imported" },
        fileMissing: entry.fileMissing ?? entryFilePath.length === 0,
        fileSizeBytes: entry.fileSizeBytes,
        inAppData: entry.inAppData,
        inUse: entry.inUse,
        usedBy: entry.usedBy,
        usedByCount: entry.usedByCount,
      });
    });
  });
  return dedupeLibraryItems(items);
}

export type ToneGroup = {
  groupId: string;
  title: string;
  count: number;
  types: Set<string>;
  categories: Set<string>;
  origins: Set<string>;
  modelIds: string[];
  items: LibraryItem[];
  gear?: string;
};

export function groupLibraryItemsByTone(items: LibraryItem[]): ToneGroup[] {
  const groups = new Map<string, ToneGroup>();
  items.forEach((item) => {
    const toneId = item.metadata?.toneId ?? item.metadata?.groupId;
    const toneTitle = item.metadata?.toneTitle ?? item.metadata?.groupName;
    if (!toneId || !toneTitle) {
      return;
    }

    const key = `${toneId}:${toneTitle}`;
    const existing = groups.get(key);
    const origin = resourceOriginLabel(inferResourceOrigin(item.filePath, item.metadata));
    const gear = item.metadata?.gear ?? item.category;
    if (existing) {
      existing.count += 1;
      existing.types.add(item.type);
      existing.categories.add(item.category || "Uncategorized");
      existing.origins.add(origin);
      if (item.type === "nam") {
        existing.modelIds.push(item.id);
      }
      existing.items.push(item);
      if (!existing.gear && gear) {
        existing.gear = gear;
      }
    } else {
      groups.set(key, {
        groupId: toneId,
        title: toneTitle,
        count: 1,
        types: new Set([item.type]),
        categories: new Set([item.category || "Uncategorized"]),
        origins: new Set([origin]),
        modelIds: item.type === "nam" ? [item.id] : [],
        items: [item],
        gear: gear,
      });
    }
  });

  return Array.from(groups.values()).sort((a, b) => a.title.localeCompare(b.title));
}

/** Where a library entry came from. */
export type ResourceOrigin = "tone3000" | "built-in" | "imported" | "local" | "unknown";

export function inferResourceOrigin(filePath: string, metadata?: Record<string, string>, inAppData?: boolean): ResourceOrigin {
  const provider = (metadata?.provider ?? metadata?.archiveProvider ?? metadata?.source ?? "").trim().toLowerCase();
  if (provider === "tone3000") {
    return "tone3000";
  }
  if (provider === "built-in" || provider === "builtin" || provider === "factory") {
    return "built-in";
  }
  if (provider === "local" || (metadata?.origin ?? "").trim().toLowerCase() === "folder-browser") {
    return "local";
  }

  const importedProviders = new Set([
    "presetarchive",
    "blendarchive",
    "factory-archives",
    "remote",
    "generatedpack",
    "zipimport",
    "tonesharingapi",
    "imported",
    "manual",
  ]);
  if (provider && importedProviders.has(provider)) {
    return "imported";
  }

  if (!filePath) {
    return "unknown";
  }
  const normalized = filePath.toLowerCase().replace(/\\/g, "/");
  if (normalized.includes("/content/tone3000/")) {
    return "tone3000";
  }
  if (normalized.includes("/content/presetarchive/")
    || normalized.includes("/content/blendarchive/")
    || normalized.includes("/content/factory-archives/")
    || normalized.includes("/content/remote/")
    || normalized.includes("/imports/")) {
    return "imported";
  }
  if (inAppData) {
    return "imported";
  }
  if (normalized.includes("/assets/") || normalized.includes("/factory/") || normalized.includes("/bundled/")) {
    return "built-in";
  }
  return "local";
}

/** An origin's name, as shown. */
export function resourceOriginLabel(origin: ResourceOrigin): string {
  switch (origin) {
    case "tone3000": return "Tone3000";
    case "built-in": return tr("library.builtIn");
    case "imported": return tr("common.imported2");
    case "local": return tr("library.local");
    default: return tr("common.unknown");
  }
}

export function buildMetadataBadges(metadata?: Record<string, string>): string {
  if (!metadata) {
    return "";
  }

  const badges: string[] = [];
  const provider = metadata.provider;
  const toneTitle = metadata.toneTitle;
  const groupId = metadata.groupId;
  const groupName = metadata.groupName;
  const gear = metadata.gear;
  const modelName = metadata.modelName;
  const entryName = metadata.entryName;
  const sourceUrl = metadata.sourceUrl;
  const authorUsername = metadata.authorUsername;

  if (provider) badges.push(`<span>${escapeHtml(provider)}</span>`);
  if (toneTitle) badges.push(`<span>${trHtml("library.tone", { toneTitle: escapeHtml(toneTitle) })}</span>`);
  if (groupName) badges.push(`<span>${trHtml("library.group", { groupName: escapeHtml(groupName) })}</span>`);
  if (groupId) badges.push(`<span>${trHtml("library.groupid", { groupId: escapeHtml(groupId) })}</span>`);
  if (gear) badges.push(`<span>${trHtml("library.gear", { gear: escapeHtml(gear) })}</span>`);
  if (modelName) badges.push(`<span>${trHtml("library.model", { modelName: escapeHtml(modelName) })}</span>`);
  if (entryName) badges.push(`<span>${trHtml("library.file", { entryName: escapeHtml(entryName) })}</span>`);
  if (authorUsername) badges.push(`<span>${trHtml("library.by", { authorUsername: escapeHtml(authorUsername) })}</span>`);
  const safeTone3000Url = sourceUrl?.startsWith(`${Links.tone3000}/`) ? sourceUrl : null;
  if (safeTone3000Url) badges.push(`<a href="${escapeHtml(safeTone3000Url)}" target="_blank" rel="noopener noreferrer">${trHtml("library.tone3000")}</a>`);

  return badges.join("");
}

export function dedupeLibraryItems(items: LibraryItem[]): LibraryItem[] {
  const map = new Map<string, LibraryItem>();
  const originRank = (origin: ResourceOrigin): number => {
    if (origin === "imported") return 3;
    if (origin === "local") return 2;
    if (origin === "built-in") return 1;
    return 0;
  };

  items.forEach((item) => {
    const key = `${item.type}:${item.id}`;
    const existing = map.get(key);
    if (!existing) {
      map.set(key, item);
      return;
    }
    const existingOrigin = inferResourceOrigin(existing.filePath, existing.metadata);
    const currentOrigin = inferResourceOrigin(item.filePath, item.metadata);
    if (originRank(currentOrigin) > originRank(existingOrigin)) {
      map.set(key, item);
    }
  });
  return Array.from(map.values());
}

export function humanizeId(value: string): string {
  if (!value) {
    return tr("common.resource");
  }
  return value
    .replace(/[_-]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .replace(/\b\w/g, (char) => char.toUpperCase());
}
