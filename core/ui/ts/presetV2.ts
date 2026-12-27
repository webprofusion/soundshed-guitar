/**
 * Preset V2 TypeScript Utilities
 * 
 * This module provides utilities for working with the new V2 preset format
 * that supports signal graphs with arbitrary effect types.
 */

import type { Preset, GraphNode } from "./types.js";
import type { ParamTaper } from "./paramTaper.js";
import { EffectGuids, migrateLegacyEffectType, resolveEffectType } from "./effectGuids.js";
import { safeImageDataUrl } from "./utils.js";
import { tr } from "./i18n.js";

export interface ParameterDef {
  key: string;
  name: string;
  default: number;
  min: number;
  max: number;
  unit: string;
  step?: number;
  labels?: string[];
  group?: string;
  advanced?: boolean;
  /** How a knob travels across min..max; absent means linear. See paramTaper.ts. */
  taper?: ParamTaper;
  /** Per-label detail for a picker, parallel to labels. See enumPicker.ts. */
  labelInfo?: ParamLabelInfo[];
  /** "picker" draws an enum as a flyout of its choices, "dropdown" as a plain list, not a knob. */
  control?: string;
  /** Shown only while another parameter holds one of these values. See paramVisibility.ts. */
  visibleWhen?: ParamVisibleWhen;
}

/** The enum `key` must hold one of `values` for a parameter to be shown. */
export interface ParamVisibleWhen {
  key: string;
  values: number[];
}

/**
 * The engine's labelInfo, or undefined unless it has one entry per label: a picker indexes the
 * two together. Only string fields are kept.
 */
export function parseParamLabelInfo(raw: unknown, labelCount: number): ParamLabelInfo[] | undefined {
  if (!Array.isArray(raw) || raw.length === 0 || raw.length !== labelCount) {
    return undefined;
  }
  return raw.map((entry) => {
    const source = (entry && typeof entry === "object" ? entry : {}) as Record<string, unknown>;
    const info: ParamLabelInfo = {};
    for (const field of ["group", "subgroup", "icon", "detail"] as const) {
      const value = source[field];
      if (typeof value === "string" && value !== "") {
        info[field] = value;
      }
    }
    return info;
  });
}

/** What a picker shows for one enum choice beyond its label. */
export interface ParamLabelInfo {
  /** Top-level filter, drawn as a tile. */
  group?: string;
  /** Heading within a group. */
  subgroup?: string;
  /** A picture pickerIcons.ts knows by name. */
  icon?: string;
  /** One short line under the label. */
  detail?: string;
}

export interface EffectPresetDefinition {
  id: string;
  name: string;
  source: "factory" | "custom";
  parameters: Record<string, number>;
  parameterOrder?: string[];
}

export interface EffectTypeInfo {
  type: string;
  displayName: string;
  category: string;
  description?: string;
  thumbnailDataUrl?: string;
  catalogHidden?: boolean;
  requiresResource: boolean;
  resourceType?: string;
  resourceFilterHint?: string[];
  parameters: ParameterDef[];
  presets?: EffectPresetDefinition[];
  exposedResources?: Array<{
    resourceId: string;
    displayName: string;
    nodeId: string;
    resourceType: string;
    /**
     * The slot on the graph node itself that this picker reads and writes —
     * always, whatever the effect. A WASM module numbers its blobs from 1
     * because slot 0 is the module; a composite's slots run in declaration
     * order. A composite definition's own `resourceIndex` means the slot on the
     * inner node it forwards to and must be translated, not copied, into this.
     */
    resourceIndex?: number;
    allowBrowseFile?: boolean;
    parameterId?: string;
    parameterValue?: number;
  }>;
}

export interface WasmDescriptorEntry {
  key: string;
  value: string;
}

export const WASM_GUEST_DESCRIPTOR_CONFIG_KEY = "wasmGuestDescriptor";

/**
 * Effect type registry - mirrors the C++ EffectRegistry
 */
class EffectRegistry {
  private types = new Map<string, EffectTypeInfo>();

  register(type: string, info: EffectTypeInfo): void {
    this.types.set(type, info);
  }

  /** Resolve a legacy alias or retired type to the UUID it runs as (or return unchanged). */
  resolve(type: string): string {
    return resolveEffectType(type);
  }

  get(type: string): EffectTypeInfo | undefined {
    return this.types.get(this.resolve(type));
  }

  getByCategory(category: string): EffectTypeInfo[] {
    return Array.from(this.types.values()).filter(t => t.category === category);
  }

  getAll(): EffectTypeInfo[] {
    return Array.from(this.types.values());
  }
}

export const EffectTypeRegistry = new EffectRegistry();

function parseNumericDescriptorValue(value: string | undefined, fallback: number): number {
  if (typeof value !== "string") {
    return fallback;
  }
  const parsed = Number.parseFloat(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function parseBooleanDescriptorValue(value: string | undefined, fallback: boolean): boolean {
  if (typeof value !== "string") {
    return fallback;
  }
  const normalized = value.trim().toLowerCase();
  if (["1", "true", "yes", "on"].includes(normalized)) {
    return true;
  }
  if (["0", "false", "no", "off"].includes(normalized)) {
    return false;
  }
  return fallback;
}

// <prefix>.<id>.<field>, with the engine's id rule (IsValidGuestId): a numbered ABI 1 key is not one.
function parseIdKeyedDescriptorKey(key: string, prefix: "param" | "resource"): { id: string; field: string } | null {
  const match = /^(param|resource)\.([A-Za-z][A-Za-z0-9_]{0,31})\.(.+)$/.exec(key);
  return match && match[1] === prefix ? { id: match[2], field: match[3] } : null;
}

function parseWasmDescriptorEntries(configValue: unknown): WasmDescriptorEntry[] {
  if (typeof configValue !== "string" || !configValue.trim()) {
    return [];
  }

  try {
    const parsed = JSON.parse(configValue) as unknown;
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed
      .filter((entry): entry is { key?: unknown; value?: unknown } => Boolean(entry) && typeof entry === "object")
      .map((entry) => ({
        key: typeof entry.key === "string" ? entry.key : "",
        value: typeof entry.value === "string" ? entry.value : "",
      }))
      .filter((entry) => entry.key.length > 0);
  } catch {
    return [];
  }
}

function buildWasmNodeEffectInfo(base: EffectTypeInfo, node: Pick<GraphNode, "config">): EffectTypeInfo {
  const entries = parseWasmDescriptorEntries(node.config?.[WASM_GUEST_DESCRIPTOR_CONFIG_KEY]);
  if (entries.length === 0) {
    return base;
  }

  // Keyed by id, in the order each id first appears (Custom Effect ABI 2: param.<id>.<field>,
  // resource.<id>.<field>).
  const paramGroups = new Map<string, Record<string, string>>();
  const resourceGroups = new Map<string, Record<string, string>>();
  let displayName = "";
  let category = "";
  let description = "";
  let thumbnailDataUrl = "";
  let thumbnailBase64 = "";
  let thumbnailMimeType = "image/png";

  for (const entry of entries) {
    if (entry.key === "effect.name" || entry.key === "effect.title") {
      displayName = entry.value;
      continue;
    }
    if (entry.key === "effect.category") {
      // A short plain word, as the engine requires (SanitizeCustomEffectCategory); it ends up in markup.
      category = /^[\w -]{1,40}$/.test(entry.value.trim()) ? entry.value.trim() : "utility";
      continue;
    }
    if (entry.key === "effect.description") {
      description = entry.value;
      continue;
    }
    if (entry.key === "effect.thumbnailDataUrl") {
      thumbnailDataUrl = entry.value;
      continue;
    }
    if (entry.key === "effect.thumbnailBase64") {
      thumbnailBase64 = entry.value;
      continue;
    }
    if (entry.key === "effect.thumbnailMimeType") {
      thumbnailMimeType = entry.value || "image/png";
      continue;
    }

    const paramKey = parseIdKeyedDescriptorKey(entry.key, "param");
    if (paramKey) {
      const group = paramGroups.get(paramKey.id) ?? {};
      group[paramKey.field] = entry.value;
      paramGroups.set(paramKey.id, group);
      continue;
    }

    const resourceKey = parseIdKeyedDescriptorKey(entry.key, "resource");
    if (resourceKey) {
      const group = resourceGroups.get(resourceKey.id) ?? {};
      group[resourceKey.field] = entry.value;
      resourceGroups.set(resourceKey.id, group);
    }
  }

  const hostParamKeys = new Set((base.parameters ?? []).map((param) => param.key));
  const parameters = [...paramGroups.entries()]
    .map(([id, fields]): ParameterDef | null => {
      // The engine refuses a descriptor that reuses a host control's id; never list one twice.
      if (hostParamKeys.has(id)) {
        return null;
      }
      const labels = typeof fields.labels === "string"
        ? fields.labels.split("|").map((label) => label.trim()).filter(Boolean)
        : undefined;
      const unit = fields.unit || (labels && labels.length > 0 ? "enum" : "");
      const min = parseNumericDescriptorValue(fields.min, 0);
      const max = parseNumericDescriptorValue(fields.max, 1);
      return {
        key: id,
        name: fields.title || fields.name || id,
        default: parseNumericDescriptorValue(fields.default, 0),
        min,
        max: max >= min ? max : min,
        unit,
        step: parseNumericDescriptorValue(fields.step, labels && labels.length > 0 ? 1 : 0) || undefined,
        labels,
        group: fields.group,
        advanced: parseBooleanDescriptorValue(fields.advanced, false),
      };
    })
    .filter((param): param is ParameterDef => param !== null);

  // The controller keeps each file at its resource's place in declaration order (the module is
  // slot 0), and keeps it with its id when a new version of the module reorders them.
  const hostResourceIds = new Set((base.exposedResources ?? []).map((resource) => resource.resourceId));
  const exposedResources: NonNullable<EffectTypeInfo["exposedResources"]> = [];
  for (const [id, fields] of resourceGroups.entries()) {
    // The engine refuses a descriptor that takes the module's own resource id.
    if (hostResourceIds.has(id)) {
      continue;
    }
    exposedResources.push({
      resourceId: id,
      displayName: fields.title || fields.name || id,
      nodeId: "",
      resourceType: fields.type || "blob",
      resourceIndex: exposedResources.length + 1,
      allowBrowseFile: parseBooleanDescriptorValue(fields.allowBrowseFile, true),
      parameterId: fields.parameterId,
      parameterValue: typeof fields.parameterValue === "string"
        ? parseNumericDescriptorValue(fields.parameterValue, 0)
        : undefined,
    });
  }

  if (!thumbnailDataUrl && thumbnailBase64) {
    thumbnailDataUrl = `data:${thumbnailMimeType};base64,${thumbnailBase64}`;
  }
  // The module's own word, as is its category; a remote URL here would be fetched on every render.
  thumbnailDataUrl = safeImageDataUrl(thumbnailDataUrl);

  return {
    ...base,
    displayName: displayName || base.displayName,
    category: category || base.category,
    description: description || base.description,
    thumbnailDataUrl: thumbnailDataUrl || base.thumbnailDataUrl,
    parameters: [...parameters, ...(base.parameters ?? [])],
    exposedResources: [...(base.exposedResources ?? []), ...exposedResources],
  };
}

export function getNodeEffectInfo(node: Pick<GraphNode, "type" | "config">): EffectTypeInfo | undefined {
  const base = EffectTypeRegistry.get(node.type);
  if (!base) {
    return undefined;
  }
  if (node.type !== EffectGuids.kWasmHost) {
    return base;
  }
  return buildWasmNodeEffectInfo(base, node);
}

// ─── Effect stub registrations ─────────────────────────────────────────────────
// These seed the EffectTypeRegistry with UI-only flags (catalogHidden).
// All other metadata (displayName, category, requiresResource, parameters) is
// provided authoritatively by the backend via the "effectCatalog" message. Legacy
// IDs resolve through resolveEffectType, which mirrors the engine's aliases.
//
// Exception: "input" / "output" routing nodes are NOT registered effects in the
// backend and retain their full definitions here.
// ───────────────────────────────────────────────────────────────────────────────

interface EffectStub {
  type: string;
  catalogHidden?: boolean;
}

const EFFECT_STUBS: EffectStub[] = [
  // Dynamics
  { type: EffectGuids.kDynamicsGate },
  { type: EffectGuids.kCompressorVca },
  { type: EffectGuids.kCompressorOpto },
  { type: EffectGuids.kLimiterBrickwall },
  { type: EffectGuids.kNoiseReduction },
  { type: EffectGuids.kMultibandGate },
  { type: EffectGuids.kMultibandCompressor },
  // Drive
  { type: EffectGuids.kOverdrive },
  { type: EffectGuids.kDistortion },
  { type: EffectGuids.kMultibandDistortion },
  { type: EffectGuids.kFuzz },
  // Amp
  { type: EffectGuids.kAmpBuiltin },
  { type: EffectGuids.kAmpNamOptimized },
  { type: EffectGuids.kFxNam },
  { type: EffectGuids.kAmpNamBlend, catalogHidden: true },
  // Cabinet
  { type: EffectGuids.kCabIr },
  { type: EffectGuids.kCabSimple },
  // EQ
  { type: EffectGuids.kEqParametric },
  { type: EffectGuids.kEqGraphic },
  { type: EffectGuids.kEqPitchTracking },
  // Only the global chain's (the input calibration flyout's Pickup Match tab) for now; presets
  // that already hold one still load and edit it.
  { type: EffectGuids.kPickupMatch, catalogHidden: true },
  // Utility
  { type: EffectGuids.kGain },
  { type: EffectGuids.kWasmHost },
  { type: EffectGuids.kSplitter },
  { type: EffectGuids.kMixer },
  // Delay
  { type: EffectGuids.kDelayDigital },
  { type: EffectGuids.kDelayTape },
  { type: EffectGuids.kDelayAnalog },
  { type: EffectGuids.kDelayDoubler },
  // Reverb
  { type: EffectGuids.kReverbRoom },
  { type: EffectGuids.kReverbChamber },
  { type: EffectGuids.kReverbSpring },
  { type: EffectGuids.kReverbAdvanced },
  { type: EffectGuids.kReverbIr },
  { type: EffectGuids.kReverbAmbient },
  { type: EffectGuids.kReverbPlate },
  { type: EffectGuids.kReverbHall },
  { type: EffectGuids.kReverbLoFi },
  { type: EffectGuids.kReverbReverse },
  { type: EffectGuids.kReverbVerbal },
  // Modulation
  { type: EffectGuids.kChorus },
  { type: EffectGuids.kFlanger },
  { type: EffectGuids.kPhaser },
  { type: EffectGuids.kTremolo },
  { type: EffectGuids.kRotary },
  { type: EffectGuids.kVibe },
  { type: EffectGuids.kRingMod },
  { type: EffectGuids.kDispersal },
  // Pitch
  { type: EffectGuids.kPitchShift },
  { type: EffectGuids.kTranspose },
  { type: EffectGuids.kTransposeStft },
  { type: EffectGuids.kOctave },
  { type: EffectGuids.kHarmonizer },
  // Synth
  { type: EffectGuids.kSynthSaw },
];

// Routing nodes — not registered in the backend, need full definitions here. The engine declares the gain range a second time, as kBoundaryGainMinDb/kBoundaryGainMaxDb in presets/PresetTypes.h, which is what automation maps a MIDI or DAW value onto; move one and move the other.
const ROUTING_NODE_EFFECTS: EffectTypeInfo[] = [
  {
    type: "input",
    displayName: tr("common.input"),
    category: "utility",
    catalogHidden: true,
    requiresResource: false,
    parameters: [
      { key: "gainDb", name: "Gain", default: 0, min: -24, max: 24, unit: "dB" }
    ]
  },
  {
    type: "output",
    displayName: tr("common.output"),
    category: "utility",
    catalogHidden: true,
    requiresResource: false,
    parameters: [
      { key: "gainDb", name: "Gain", default: 0, min: -24, max: 24, unit: "dB" }
    ]
  },
];

// Seed registry: stubs for backend effects, full defs for routing nodes.
// The backend "effectCatalog" message will hydrate displayName, category,
// requiresResource and parameters for all EFFECT_STUBS entries.
EFFECT_STUBS.forEach(stub =>
  EffectTypeRegistry.register(stub.type, {
    type: stub.type,
    catalogHidden: stub.catalogHidden,
    displayName: "",
    category: "",
    requiresResource: false,
    parameters: [],
  })
);
ROUTING_NODE_EFFECTS.forEach(effect => EffectTypeRegistry.register(effect.type, effect));

// Keep a reference to routing nodes for callers that need them.
export const BUILTIN_EFFECTS: EffectTypeInfo[] = ROUTING_NODE_EFFECTS;

export function generateUserPresetId(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `user-${crypto.randomUUID()}`;
  }
  const rand = Math.random().toString(36).slice(2, 8);
  return `user-${Date.now()}-${rand}`;
}

/**
 * Migrate a preset's graph node types from legacy string IDs to canonical UUIDs.
 * Safe to call on presets that are already migrated — UUIDs pass through unchanged,
 * retired ones included (see RETIRED_EFFECT_TYPES).
 */
export function migratePresetNodeTypes(preset: Preset): Preset {
  if (!preset.graph?.nodes) return preset;
  for (const node of preset.graph.nodes) {
    node.type = migrateLegacyEffectType(node.type);
  }
  return preset;
}

/**
 * Add a node to the preset's signal graph
 */
export function addNodeToGraph(
  preset: Preset,
  afterNodeId: string,
  nodeType: string,
  displayName: string | null = null
): GraphNode {
  if (!preset.graph) {
    throw new Error(tr("presets.presetDoesNotHaveA"));
  }

  const typeInfo = EffectTypeRegistry.get(nodeType);
  if (!typeInfo) {
    throw new Error(tr("presets.unknownEffectType", { nodeType }));
  }

  const newNode: GraphNode = {
    id: `${nodeType}_${Date.now()}`,
    type: nodeType,
    displayName: displayName || typeInfo.displayName,
    category: typeInfo.category,
    bypassed: false,
    params: {},
    config: {}
  };

  // Initialize default parameter values
  typeInfo.parameters.forEach(param => {
    newNode.params[param.key] = param.default;
  });

  // Find the edge to split
  const edgeIndex = preset.graph.edges.findIndex(e => e.from === afterNodeId);
  if (edgeIndex < 0) {
    throw new Error(tr("presets.noOutgoingEdgeFromNode", { afterNodeId }));
  }

  const oldEdge = preset.graph.edges[edgeIndex];
  const nextNodeId = oldEdge.to;

  // Update the edge to point to the new node
  oldEdge.to = newNode.id;

  // Add new edge from new node to the next node
  preset.graph.edges.push({
    from: newNode.id,
    to: nextNodeId,
    fromPort: 0,
    toPort: 0,
    gain: 1
  });

  // Add the node
  preset.graph.nodes.push(newNode);

  preset.modifiedAt = new Date().toISOString();

  return newNode;
}

/**
 * Remove a node from the preset's signal graph
 */
export function removeNodeFromGraph(preset: Preset, nodeId: string): void {
  if (!preset.graph) {
    throw new Error(tr("presets.presetDoesNotHaveA"));
  }

  // Find incoming and outgoing edges
  const incomingEdge = preset.graph.edges.find(e => e.to === nodeId);
  const outgoingEdge = preset.graph.edges.find(e => e.from === nodeId);

  if (!incomingEdge || !outgoingEdge) {
    throw new Error(tr("presets.cannotRemoveNodeMissingEdges", { nodeId }));
  }

  // Reconnect: incoming -> outgoing
  incomingEdge.to = outgoingEdge.to;

  // Remove the outgoing edge
  preset.graph.edges = preset.graph.edges.filter(e => e.from !== nodeId);

  // Remove the node
  preset.graph.nodes = preset.graph.nodes.filter(n => n.id !== nodeId);

  preset.modifiedAt = new Date().toISOString();
}

/**
 * Update a node's parameter
 */
export function setNodeParam(preset: Preset, nodeId: string, key: string, value: number): void {
  if (!preset.graph) {
    throw new Error(tr("presets.presetDoesNotHaveA"));
  }

  const node = preset.graph.nodes.find(n => n.id === nodeId);
  if (!node) {
    throw new Error(tr("presets.nodeNotFound", { nodeId }));
  }

  node.params[key] = value;
  preset.modifiedAt = new Date().toISOString();
}

/**
 * Bypass or enable a node
 */
export function setNodeBypassed(preset: Preset, nodeId: string, bypassed: boolean): void {
  if (!preset.graph) {
    throw new Error(tr("presets.presetDoesNotHaveA"));
  }

  const node = preset.graph.nodes.find(n => n.id === nodeId);
  if (!node) {
    throw new Error(tr("presets.nodeNotFound", { nodeId }));
  }

  node.bypassed = bypassed;
  preset.modifiedAt = new Date().toISOString();
}

/**
 * Get the processing order of nodes (topological sort)
 */
export function getProcessingOrder(preset: Preset): GraphNode[] {
  if (!preset.graph) {
    return [];
  }

  const order: GraphNode[] = [];
  const visited = new Set<string>();
  const inDegree = new Map<string, number>();

  // Calculate in-degrees
  preset.graph.nodes.forEach(n => inDegree.set(n.id, 0));
  inDegree.set("__input__", 0);
  inDegree.set("__output__", 0);

  preset.graph.edges.forEach(e => {
    const current = inDegree.get(e.to) || 0;
    inDegree.set(e.to, current + 1);
  });

  // Start with nodes that have no incoming edges
  const queue = ["__input__"];

  while (queue.length > 0) {
    const nodeId = queue.shift()!;
    if (visited.has(nodeId)) continue;
    visited.add(nodeId);

    if (nodeId !== "__input__" && nodeId !== "__output__") {
      const node = preset.graph.nodes.find(n => n.id === nodeId);
      if (node) order.push(node);
    }

    // Find all outgoing edges
    preset.graph.edges
      .filter(e => e.from === nodeId)
      .forEach(e => {
        const deg = inDegree.get(e.to)! - 1;
        inDegree.set(e.to, deg);
        if (deg === 0) {
          queue.push(e.to);
        }
      });
  }

  return order;
}

export interface ValidationResult {
  valid: boolean;
  errors: string[];
}

/**
 * Validate a preset structure
 */
export function validatePresetV2(preset: Preset): ValidationResult {
  const errors: string[] = [];

  if (!preset.id) errors.push(tr("presets.missingPresetId"));
  if (!preset.name) errors.push(tr("presets.missingPresetName"));
  if (preset.formatVersion !== 2) errors.push(tr("presets.invalidFormatVersion"));

  if (!preset.graph) {
    errors.push(tr("presets.missingSignalGraph"));
  } else {
    // Check for cycles
    try {
      const order = getProcessingOrder(preset);
      if (order.length !== preset.graph.nodes.length) {
        errors.push(tr("presets.signalGraphContainsCyclesOr"));
      }
    } catch (e) {
      errors.push(tr("presets.graphValidationError", { message: (e as Error).message }));
    }

    // Check that all edge endpoints exist
    const nodeIds = new Set(preset.graph.nodes.map(n => n.id));
    nodeIds.add("__input__");
    nodeIds.add("__output__");

    preset.graph.edges.forEach((edge, i) => {
      if (!nodeIds.has(edge.from)) {
        errors.push(tr("presets.edgeSourceNodeNotFound", { value: i, from: edge.from }));
      }
      if (!nodeIds.has(edge.to)) {
        errors.push(tr("presets.edgeTargetNodeNotFound", { value: i, edge: edge.to }));
      }
    });

    // Check node types
    preset.graph.nodes.forEach(node => {
      if (!EffectTypeRegistry.get(node.type)) {
        errors.push(tr("presets.unknownEffectType", { nodeType: node.type }));
      }
    });
  }

  return {
    valid: errors.length === 0,
    errors
  };
}
