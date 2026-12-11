/**
 * The folder roots the user has added, per-role default folders, and where each
 * effect role was last browsing inside them.
 *
 * Defaults and persisted last locations live in app settings so they outlive
 * sessions and stay shared with Nano Q. Session last locations live in memory so
 * each new session starts at a role's configured default folder (if set), while
 * returning to the last folder browsed for that role within the session.
 */

import { updateAppSetting } from "../appSettingsStore.js";
import { uiState } from "../state.js";
import type { AppSettingValue } from "../types.js";
import {
  FOLDER_ACTIVE_ROOT_SETTING,
  FOLDER_DEFAULT_LOCATIONS_SETTING,
  FOLDER_LAST_LOCATIONS_SETTING,
  FOLDER_ROOTS_SETTING,
  resourceRoleContextKey,
} from "./settings.js";
import type { FolderLocation, FolderRoot } from "./types.js";

/** In-session last location per context key (e.g. "ir-cab", "ir-cab#1", "nam-amp"). */
const sessionFolderLocations = new Map<string, FolderLocation>();

function parseLocationMap(raw: unknown): Record<string, FolderLocation> {
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return {};
  const locations: Record<string, FolderLocation> = {};
  for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
    if (!value || typeof value !== "object") continue;
    const entry = value as { rootId?: unknown; path?: unknown };
    if (typeof entry.rootId !== "string" || typeof entry.path !== "string") continue;
    locations[key] = { rootId: entry.rootId, path: entry.path };
  }
  return locations;
}

export function getFolderRoots(): FolderRoot[] {
  const raw = uiState.appSettings?.[FOLDER_ROOTS_SETTING];
  if (!Array.isArray(raw)) return [];
  const roots: FolderRoot[] = [];
  for (const item of raw as unknown[]) {
    if (!item || typeof item !== "object") continue;
    const entry = item as { id?: unknown; label?: unknown; path?: unknown };
    if (typeof entry.id !== "string" || typeof entry.path !== "string") continue;
    const label = typeof entry.label === "string" ? entry.label : entry.path;
    roots.push({ id: entry.id, label, path: entry.path });
  }
  return roots;
}

export function setFolderRoots(roots: FolderRoot[]): void {
  const serialized = roots as unknown as AppSettingValue;
  updateAppSetting(FOLDER_ROOTS_SETTING, serialized);
}

export function getActiveRootId(): string {
  const raw = uiState.appSettings?.[FOLDER_ACTIVE_ROOT_SETTING];
  return typeof raw === "string" ? raw : "";
}

export function setActiveRootId(id: string): void {
  updateAppSetting(FOLDER_ACTIVE_ROOT_SETTING, id);
}

export function getActiveRoot(): FolderRoot | null {
  const roots = getFolderRoots();
  if (!roots.length) return null;
  const activeId = getActiveRootId();
  return roots.find((r) => r.id === activeId) ?? roots[0];
}

/** The saved folder at `path`, added under `name` if it is not one yet. */
export function addFolderRoot(path: string, name: string): { root: FolderRoot; added: boolean } {
  const roots = getFolderRoots();
  const existing = roots.find((root) => normalizeFolderPath(root.path) === normalizeFolderPath(path));
  if (existing) return { root: existing, added: false };
  const root: FolderRoot = { id: `folder-${Date.now()}-${Math.floor(Math.random() * 1e6)}`, label: name.trim() || path, path };
  setFolderRoots([...roots, root]);
  return { root, added: true };
}

/**
 * Takes a folder off the list, with every place remembered inside it. Its files stay on disk.
 * Returns the folders that are left.
 */
export function removeFolderRoot(rootId: string): FolderRoot[] {
  const roots = getFolderRoots().filter((root) => root.id !== rootId);
  setFolderRoots(roots);
  clearSessionFolderLocationsForRoot(rootId);
  const without = (map: Record<string, FolderLocation>): Record<string, FolderLocation> | null => {
    const kept = Object.fromEntries(Object.entries(map).filter(([, location]) => location.rootId !== rootId));
    return Object.keys(kept).length === Object.keys(map).length ? null : kept;
  };
  const last = without(getFolderLastLocations());
  if (last) setFolderLastLocations(last);
  const defaults = without(getFolderDefaultLocations());
  if (defaults) setFolderDefaultLocations(defaults);
  return roots;
}

export function getFolderLastLocations(): Record<string, FolderLocation> {
  return parseLocationMap(uiState.appSettings?.[FOLDER_LAST_LOCATIONS_SETTING]);
}

export function setFolderLastLocations(locations: Record<string, FolderLocation>): void {
  const serialized = locations as unknown as AppSettingValue;
  updateAppSetting(FOLDER_LAST_LOCATIONS_SETTING, serialized);
}

export function getFolderDefaultLocations(): Record<string, FolderLocation> {
  return parseLocationMap(uiState.appSettings?.[FOLDER_DEFAULT_LOCATIONS_SETTING]);
}

export function setFolderDefaultLocations(locations: Record<string, FolderLocation>): void {
  const serialized = locations as unknown as AppSettingValue;
  updateAppSetting(FOLDER_DEFAULT_LOCATIONS_SETTING, serialized);
}

export function getFolderDefaultLocation(contextKey: string): FolderLocation | null {
  const defaults = getFolderDefaultLocations();
  const roleKey = resourceRoleContextKey(contextKey);
  return defaults[roleKey] ?? null;
}

export function setFolderDefaultLocation(contextKey: string, rootId: string, path: string): void {
  if (!rootId || !path) return;
  const roleKey = resourceRoleContextKey(contextKey);
  const defaults = getFolderDefaultLocations();
  const existing = defaults[roleKey];
  if (existing && existing.rootId === rootId && existing.path === path) {
    return;
  }
  defaults[roleKey] = { rootId, path };
  setFolderDefaultLocations(defaults);
}

export function clearFolderDefaultLocation(contextKey: string): void {
  const roleKey = resourceRoleContextKey(contextKey);
  const defaults = getFolderDefaultLocations();
  if (!(roleKey in defaults)) return;
  delete defaults[roleKey];
  setFolderDefaultLocations(defaults);
}

export function getSessionFolderLocation(contextKey: string): FolderLocation | null {
  return sessionFolderLocations.get(contextKey)
    ?? sessionFolderLocations.get(resourceRoleContextKey(contextKey))
    ?? null;
}

export function clearSessionFolderLocationsForRoot(rootId: string): void {
  for (const [key, loc] of sessionFolderLocations.entries()) {
    if (loc.rootId === rootId) {
      sessionFolderLocations.delete(key);
    }
  }
}

export function resetSessionFolderLocations(): void {
  sessionFolderLocations.clear();
}

/// Records where this effect role was last browsing, both for the current session
/// and in persisted app settings.
export function rememberFolderLocation(contextKey: string, path: string, explicitRootId?: string): void {
  if (!path) return;
  const roots = getFolderRoots();
  const root = (explicitRootId ? roots.find((r) => r.id === explicitRootId) : null) ?? getActiveRoot();
  if (!root) return;

  const entry: FolderLocation = { rootId: root.id, path };
  sessionFolderLocations.set(contextKey, entry);

  const locations = getFolderLastLocations();
  const existing = locations[contextKey];
  if (existing && existing.rootId === root.id && existing.path === path) {
    return;
  }
  locations[contextKey] = entry;
  setFolderLastLocations(locations);
}

/// A slot handed another slot's folder list reopens its browser in that folder too.
export function copyFolderLocation(fromContextKey: string, toContextKey: string): void {
  const sessionSource = getSessionFolderLocation(fromContextKey);
  const locations = getFolderLastLocations();
  const source = sessionSource ?? locations[fromContextKey] ?? locations[resourceRoleContextKey(fromContextKey)];
  if (!source) return;

  sessionFolderLocations.set(toContextKey, { ...source });

  const existing = locations[toContextKey];
  if (existing && existing.rootId === source.rootId && existing.path === source.path) {
    return;
  }
  locations[toContextKey] = { ...source };
  setFolderLastLocations(locations);
}

export function normalizeFolderPath(value: string): string {
  return value.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
}

export function isPathWithinRoot(path: string, rootPath: string): boolean {
  const normalizedPath = normalizeFolderPath(path);
  const normalizedRoot = normalizeFolderPath(rootPath);
  if (!normalizedPath || !normalizedRoot) return false;
  return normalizedPath === normalizedRoot || normalizedPath.startsWith(`${normalizedRoot}/`);
}

function resolveCandidateLocation(
  candidate: FolderLocation | null | undefined,
  roots: FolderRoot[],
): { root: FolderRoot; path: string } | null {
  if (!candidate) return null;
  const root = roots.find((r) => r.id === candidate.rootId);
  if (!root) return null;
  const path = isPathWithinRoot(candidate.path, root.path) ? candidate.path : root.path;
  return { root, path };
}

/// Resolves the default folder for this effect role if configured and still under a known root.
export function resolveFolderDefaultLocation(contextKey: string): { root: FolderRoot; path: string } | null {
  const roots = getFolderRoots();
  if (!roots.length) return null;
  return resolveCandidateLocation(getFolderDefaultLocation(contextKey), roots);
}

/// Where the folder tab should open for the current effect role:
/// 1. In-session last location for this role/slot
/// 2. Configured default folder for this role
/// 3. Persisted last location for this role/slot (when no default is set)
/// 4. Global active root (or first root)
export function resolveFolderStartLocation(contextKey: string): { root: FolderRoot | null; path: string } {
  const roots = getFolderRoots();
  if (!roots.length) {
    return { root: null, path: "" };
  }

  const fromSession = resolveCandidateLocation(getSessionFolderLocation(contextKey), roots);
  if (fromSession) {
    return fromSession;
  }

  const fromDefault = resolveCandidateLocation(getFolderDefaultLocation(contextKey), roots);
  if (fromDefault) {
    return fromDefault;
  }

  const locations = getFolderLastLocations();
  const persisted = locations[contextKey] ?? locations[resourceRoleContextKey(contextKey)];
  const fromPersisted = resolveCandidateLocation(persisted, roots);
  if (fromPersisted) {
    return fromPersisted;
  }

  const activeRoot = getActiveRoot() ?? roots[0];
  return { root: activeRoot, path: activeRoot.path };
}
