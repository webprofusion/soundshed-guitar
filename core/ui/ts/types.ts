export type AttachmentType = "audiofx" | "ir" | (string & {});

import type { LayoutLibrary } from "./layoutTypes.js";
import type { CompositeEffectDefinition, CompositeSpec } from "./compositeTypes.js";
import type { PracticeToolState } from "./practiceTool/types.js";
import type { BlendLibrary } from "./blendTypes.js";
import type { ResourceUseItem } from "./resourceBrowser/types.js";

// The Practice Tool's own shapes live with the feature; re-exported here so
// every importer keeps using ./types.js, exactly as practiceTool.ts fronts its
// runtime modules. Type-only, so nothing is imported at runtime, and a new
// shape there is exported here without touching this list.
export type * from "./practiceTool/types.js";

// Blend definitions, as the engine stores them (blendTypes.ts); re-exported the same way.
export type * from "./blendTypes.js";

export interface Attachment {
  type: AttachmentType;
  id?: string;
  filePath?: string;
  hash?: string;
  data?: string;
  downloadUrl?: string;
  url?: string;
  href?: string;
  path?: string;
  customModelPath?: string | null;
  customIrPath?: string | null;
}

export interface AudioFxModelEntry {
  id: string;
  filePath: string;
  hash: string;
}

export interface IrLibraryEntry {
  id: string;
  filePath: string;
  hash: string;
}

export interface Parameter {
  id: string;
  value: number | boolean | string;
  label?: string;
}

export interface ParametersState {
  values: Parameter[];
}

export interface SignalTestResult {
  frequency: number;
  duration: number;
  elapsed: number;
  sampleRate: number;
  inputRMS: number;
  outputLeft: number;
  outputRight: number;
  passed: boolean;
  message: string;
}

export interface Preset {
  id: string;
  name: string;
  category?: string;
  description?: string;
  tags?: string[];
  toneSharingOrigin?: ToneSharingOriginMetadata;
  designedPeakInputDbfs?: number | null;
  attachments?: Attachment[];
  fxChain?: string[];
  audioFxModelId?: string | null;
  irId?: string | null;
  customModelPath?: string | null;
  customIrPath?: string | null;
  formatVersion?: number;
  graph?: SignalGraph;
  scenes?: PresetScene[];
  globals?: GlobalSettings;
  embeddedResources?: EmbeddedResource[];
  composite?: CompositeSpec;
  [key: string]: unknown;
}

export interface ToneSharingOriginMetadata {
  source: "toneSharingApi";
  itemId: string;
  originalPresetId?: string;
  importedAt?: string;
  importedFromPackId?: string;
  creatorId?: string;
  creatorHandle?: string;
  republishBlocked?: boolean;
}

export interface PresetFolder {
  id: string;
  name: string;
  children: PresetFolder[];
  presetIds: string[];
}

export interface SetlistSlot {
  presetId: string;
}

/**
 * A user-saved snapshot of one effect's settings. The factory equivalent is
 * EffectPresetDefinition on EffectTypeInfo (source: "factory"); these are the
 * "custom" half of the same idea, persisted in UI storage so they are available
 * to every preset rather than baked into one. The engine snapshots and applies
 * them (`applyEffectPreset`), resources and config included; entries saved
 * before that have `parameters` only.
 */
export interface StoredEffectPreset {
  id: string;
  name: string;
  parameters: Record<string, number>;
  resources?: ResourceRef[];
  /** Hosted plugin state is scrubbed out, as it is from graphs. */
  config?: Record<string, string>;
}

export interface Setlist {
  id: string;
  name: string;
  bank?: number | null;
  slots: SetlistSlot[];
}

export interface PresetArchiveSessionState {
  active: boolean;
  archiveName?: string;
  archiveKey?: string;
  presetCount?: number;
}

// V2 Preset Format Types
export interface GlobalSettings {
  inputTrim: number;
  outputTrim: number;
  masterVolume: number;
}

export interface UiSettings {
  zoom: number;
  bounds?: {
    x: number;
    y: number;
    width: number;
    height: number;
  };
  /** Height in CSS pixels of the signal-path scroll / visualisation area. */
  signalPathHeight?: number;
  /** Wrap the signal chain onto more lines instead of scrolling it sideways: at full density when true, at compact (small displays) unless false. */
  signalPathWrap?: boolean;
  signalPathWrapCompact?: boolean;
  presetRecents?: string[];
  /** The FX library's starred effects and recently used ones, as fxLibrary/favorites.ts keys them. */
  fxFavorites?: string[];
  fxRecents?: string[];
}

export interface UiViewState {
  mainPanel?: string;
  playView?: "visualizer" | "pads";
  /** Which half of the Play panel is showing at compact density. */
  compactStage?: "chain" | "detail";
  presetTab?: string;
  /** The Tones panel's tab: "community", "local" or "tone3000". */
  tonesTab?: string;
  settings?: {
    equipmentTab?: string;
    libraryTab?: string;
    advancedTab?: string;
  };
}

export interface UserInputCalibrationProfile {
  id: string;
  name: string;
  description: string;
  capturedPeakDbfs: number;
  targetPeakDbfs: number;
  gainDb: number;
  createdAt?: string;
  updatedAt?: string;
}

export interface ResourceRef {
  type?: string;
  id?: string;
  resourceType?: string;
  resourceId?: string;
  filePath?: string;
  embeddedId?: string;
  parameterId?: string;
  parameterValue?: number;
  parameters?: Record<string, number>;
  /**
   * What the library said about the resource when the preset or project was last saved (the
   * engine's ResourceRef::source): name, category, provider, providerKey, toneId, modelId,
   * creatorName, hash, contentHash. Kept while the library lacks it, to name it or fetch it again.
   */
  source?: Record<string, string>;
}

export interface GraphNode {
  id: string;
  type: string;
  displayName: string;
  title?: string; // The name the user gave this node; absent or empty shows the automatic one
  channelMode?: string; // "" or absent follows its input; "mono"/"monoLeft"/"monoRight" fold it
  category: string;
  bypassed: boolean;
  params: Record<string, number>;
  config: Record<string, string>;
  resources?: ResourceRef[];
}

export interface GraphEdge {
  from: string;
  to: string;
  fromPort: number;
  toPort: number;
  gain: number;
}

export interface SignalGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface PresetScene {
  id: string;
  title: string;
  graph: SignalGraph;
}

export interface EmbeddedResource {
  id: string;
  type: string;
  name: string;
  hash: string;
  data?: string;
  originalPath?: string;
}

export interface LogEntry {
  timestamp: Date | string;
  message: string;
}

/** A demo audio clip as the engine lists it (state.demoClips, from ui/demo/clips.json). */
export interface DemoClip {
  id: string;
  title: string;
}

export type AppSettingPrimitive = string | number | boolean | null;
export type AppSettingValue = AppSettingPrimitive | AppSettingObject | AppSettingArray;
export interface AppSettingObject {
  [key: string]: AppSettingValue;
}
export type AppSettingArray = AppSettingValue[];

export type AppSettings = Record<string, AppSettingValue>;

export interface Tone3000Session {
  accessToken: string;
  refreshToken: string;
  expiresAt: number;
}

export interface JamVideoSummary {
  videoId: string;
  title: string;
  channelTitle: string;
  thumbnailUrl: string;
}

export interface JamPlayerState {
  open: boolean;
  minimized: boolean;
  x: number;
  y: number;
  width: number;
  currentVideo?: JamVideoSummary | null;
}

export interface JamState {
  activeSection: "backingTracks" | "scales" | "riffs" | "practiceTool";
  activeTab: "search" | "favorites";
  query: string;
  results: JamVideoSummary[];
  favorites: JamVideoSummary[];
  loading: boolean;
  error?: string;
  apiKeyAvailable: boolean;
  player: JamPlayerState;
}

export interface LibraryResource {
  id: string;
  name: string;
  category: string;
  description: string;
  filePath: string;
  hash?: string;
  tags?: string[];
  metadata?: Record<string, string>;
  fileMissing?: boolean;
  fileSizeBytes?: number;
  inAppData?: boolean;
  inUse?: boolean;
  usedBy?: string[];
  usedByItems?: ResourceUseItem[];
  usedByCount?: number;
}

export type { ResourceStorageStats, ResourceUseItem } from "./resourceBrowser/types.js";

export interface ResourceLibrary {
  nam?: LibraryResource[];
  ir?: LibraryResource[];
  wasm?: LibraryResource[];
  [key: string]: LibraryResource[] | undefined;
}

export interface CustomEffectDescriptorSummary {
  displayName?: string;
  version?: string;
  category?: string;
  parameterCount?: number;
  resourceCount?: number;
}

export interface CustomEffectLibraryEntry {
  id: string;
  name: string;
  category: string;
  description?: string;
  baseEffectType: string;
  moduleResourceType: string;
  moduleResourceId: string;
  latestRevisionId?: string;
  thumbnailDataUrl?: string;
  tags?: string[];
  defaultParams?: Record<string, number>;
  descriptorSummary?: CustomEffectDescriptorSummary;
  origin?: "generated" | "imported" | "duplicated" | (string & {});
  createdAt?: string;
  updatedAt?: string;
}

export type CustomEffectLibrary = CustomEffectLibraryEntry[];

export type PresetInputSource = "all" | "input1" | "input2";

export interface MixerPresetState {
  id: string;
  name?: string;  // display name from mixer slot config
  mix: number; // 0..1
  pan: number; // -1..1 (L..R)
  mute: boolean;
  solo: boolean;
  inputSource?: PresetInputSource;
}

export interface CompositePresetSlot {
  slotId: string;    // stable DSP instance ID, e.g. "p1"
  presetId: string;  // references a regular Preset by ID
  mix: number;       // 0..1 linear gain
  pan: number;       // -1..1 (L..R)
  mute: boolean;
  solo: boolean;
  inputSource?: PresetInputSource;
}

export interface CompositePreset {
  id: string;
  name: string;
  description?: string;
  tags?: string[];
  createdAt?: string;
  modifiedAt?: string;
  slots: CompositePresetSlot[];
  /**
   * The mix's own level in dB, applied to the summed presets ahead of the global
   * output stage. Files written before this field carried a linear `masterGain`
   * (a copy of the global output gain) and a `limiterEnabled`; the engine ignores
   * both when reading and no longer sends either.
   */
  mixGainDb: number;
}

export interface GlobalSignalChainConfig {
  inputGain: number;      // dB
  monoMode: boolean;
  inputChannel: number;   // which input mono takes: 0 = input 1, 1 = input 2, 2 = both summed
  dualMono?: boolean;     // a stereo input processed as two mono chains
  outputGain: number;     // dB (master volume)
  limiterEnabled: boolean;
  preChainGraph: SignalGraph;
  postChainGraph: SignalGraph;
}

export interface MixerState {
  activePresetIds: string[];
  presets: Record<string, MixerPresetState>;
  /** Linear multiplier the engine derives from the OUT level; 0 while the output is muted. */
  masterGain: number;
  /** The Multi-Rig's own level in dB, applied to the preset mix ahead of the global output stage. */
  mixGainDb: number;
}

/** The engine's `dspPerformance` feed, at kDspPerformanceStatsRateHz while the UI is up.
 *  Both node maps are keyed `<scope>::<nodeId>`; read them through `ts/dspPerformance.ts`
 *  rather than assembling that key at the call site. */
export interface DSPPerformanceStats {
  totalProcessingTimeUs: number;
  realTimeUs: number;
  dspLoadPercent: number;
  peakDspLoadPercent?: number; // the worst block since the previous frame; the fields above are one block each
  nodeProcessingTimesUs: Record<string, number>;
  nodeLatencySamples: Record<string, number>;
  totalLatencySamples?: number;
  sampleRate?: number;
  blockSize?: number;
}

export interface SignalLevelMetrics {
  peakDbfs: number;
  rmsDbfs: number;
  headroomDb: number;
  clipped: boolean;
  clipCount: number;
}

export interface SignalLevelNodeMetrics {
  scope: "pre" | "post" | "preset" | (string & {});
  presetId?: string;
  nodeId: string;
  nodeType: string;
  channelCount?: number;
  levels: SignalLevelMetrics;
  analyzer?: InputAnalyzerTelemetry;
}

export interface InputAnalyzerLevelTelemetry {
  peakPercent: number;
  rmsPercent: number;
  rmsDbu: number;
  rmsDbv: number;
  rmsVolts: number;
  loudnessValid?: boolean;
  momentaryLufs?: number;
  shortTermLufs?: number;
  integratedLufs?: number;
  stereo?: boolean;
  activeChannelCount?: number;
  channelMode?: string;
}

export interface InputAnalyzerSpectrogramTelemetry {
  binsDb: number[];
  minDbfs: number;
  maxDbfs: number;
  minFrequencyHz: number;
  maxFrequencyHz: number;
  generatedAtMs?: number;
}

export interface InputAnalyzerTelemetry {
  levels: InputAnalyzerLevelTelemetry;
  spectrogram: InputAnalyzerSpectrogramTelemetry;
  bark?: InputAnalyzerBarkTelemetry;
}

export interface InputAnalyzerBarkTelemetry {
  bandsDb: number[];
  minDbfs: number;
  maxDbfs: number;
  minFrequencyHz: number;
  maxFrequencyHz: number;
  generatedAtMs?: number;
}

export interface SignalLevelDiagnostics {
  rawInput?: SignalLevelMetrics; // Before any gain/trim/mono processing
  input: SignalLevelMetrics;
  output: SignalLevelMetrics;
  nodes: SignalLevelNodeMetrics[];
  timestamp?: number;
}

/* ── Signal diagnostics wire format ────────────────────────────────────────
 * Levels stream at 20 Hz, so everything static about a node lives in a roster
 * ("sldRoster") that is re-sent only when the node set changes. Each frame
 * ("sld") then carries nothing but numbers, resolved against the roster by
 * matching `seq`. messages.ts reassembles both into SignalLevelDiagnostics.
 */

/**
 * [scope, presetId, nodeId, nodeType, hasAnalyzer]
 *
 * Only properties of the node set belong here — the roster is re-sent whenever it
 * differs from the last one, so a value that tracks the signal would re-send it
 * several times a second. Channel count used to sit here and did exactly that.
 */
export type SignalDiagnosticsRosterNode = [string, string, string, string, number];

/** [minDbfs, maxDbfs, minFrequencyHz, maxFrequencyHz] */
export type SignalDiagnosticsBandRange = [number, number, number, number];

export interface SignalDiagnosticsRoster {
  seq: number;
  nodes: SignalDiagnosticsRosterNode[];
  spectrogramRange: SignalDiagnosticsBandRange;
  barkRange: SignalDiagnosticsBandRange;
}

/** Values per level tuple: [peakDbfs, rmsDbfs, clipCount, clipped]. */
export const SIGNAL_DIAGNOSTICS_TUPLE_LENGTH = 4;

/**
 * Values per node entry in a frame's `d`: a level tuple followed by channelCount
 * (0 = the node did not run this block, 1 = mono, 2 = stereo).
 */
export const SIGNAL_DIAGNOSTICS_NODE_TUPLE_LENGTH = SIGNAL_DIAGNOSTICS_TUPLE_LENGTH + 1;

export interface SignalDiagnosticsFrame {
  seq: number;
  r: number[];
  i: number[];
  o: number[];
  /** Node level tuples, flattened in roster order. */
  d: number[];
}

export interface SignalDiagnosticsAnalyzerFrame {
  seq: number;
  id: string;
  /** generatedAtMs */
  t: number;
  /** [peakPercent, rmsPercent, rmsDbu, rmsDbv, rmsVolts, momentaryLufs, shortTermLufs,
   *   integratedLufs, activeChannelCount, stereo, loudnessValid] */
  l: number[];
  /** Spectrogram bins, whole dBFS. */
  s: number[];
  /** Bark bands, whole dBFS. */
  b: number[];
}

export interface SignalPeakHoldEntry {
  peakDbfs: number;
  windowStartedAt: number;
}

export interface SignalPeakHold {
  presetId: string | null;
  rawInput: SignalPeakHoldEntry;
  input: SignalPeakHoldEntry;
  output: SignalPeakHoldEntry;
  nodes: Record<string, SignalPeakHoldEntry>;
}

export interface EnvironmentState {
  standalone: boolean;
  /** The engine drives the audio devices itself: Settings shows its own device controls. */
  audioDeviceSettings?: boolean;
  /** The host can draw the app with the native UI instead: Settings shows the switch. */
  nativeEditor?: boolean;
  /** The host can launch the experimental Rust + Rune UI when Native (Nano) UI is selected. */
  runeNativeEditor?: boolean;
  version?: string;
  os?: string;
  cpu?: string;
}

export interface MetronomeClickTypeOption {
  id: string;
  label?: string;
  lowPath?: string;
  highPath?: string;
  /** Optional quieter one-shot for subdivision ticks. */
  subPath?: string;
}

export interface MetronomeSubdivisionOption {
  id: string;
  ticksPerBeat: number;
}

export interface MetronomeState {
  bpm: number;
  enabled: boolean;
  editable: boolean;
  source: "app" | "host";
  volumeDb: number;
  pan: number;
  clickType: string;
  clickTypes?: MetronomeClickTypeOption[];
  /** One character per beat: H accent, L normal, M soft, S silent. */
  beatPattern?: string;
  timeSigNum?: number;
  timeSigDen?: number;
  /** Beat clusters of an odd meter, e.g. "2+2+3". Empty when it divides evenly. */
  grouping?: string;
  subdivision?: string;
  subdivisions?: MetronomeSubdivisionOption[];
}

export interface RiffTake {
  id: string;
  filePath: string;
  durationSec: number;
  fullDurationSec?: number;
  trimStartRatio?: number;
  trimEndRatio?: number;
  bars: number;
  tempoBpm: number;
  timeSigNum: number;
  timeSigDen: number;
  metronomeClickEnabled?: boolean;
  patternType?: string;
  patternId?: string;
  beatPattern?: string;
  presetId?: string;
  presetName?: string;
  sampleRate?: number;
  bitsPerSample?: number;
  createdAt?: string;
}

export interface RiffEntry {
  id: string;
  title: string;
  categories: string[];
  tags: string[];
  notes?: string;
  favorite?: boolean;
  used?: boolean;
  usedSongTitle?: string;
  usedAt?: string;
  preferredTakeId?: string;
  createdAt?: string;
  updatedAt?: string;
  takes: RiffTake[];
}

export interface RiffLibrary {
  path: string;
  riffs: RiffEntry[];
}

export interface RiffCaptureState {
  active: boolean;
  complete: boolean;
  armed?: boolean;
  takeId: string;
  bars: number;
  tempoBpm: number;
  timeSigNum: number;
  timeSigDen: number;
  metronomeClickEnabled?: boolean;
  capturedSamples: number;
  sampleRate: number;
  hasAudio?: boolean;
  waveformPeaks?: number[];
  /** Samples from recording start to nearest bar boundary in arm mode (auto-sets trim start). */
  barAlignOffsetSamples?: number;
}

export interface UiState {
  presets: Preset[];
  filteredPresets: Preset[];
  activePresetId: string | null;
  activePresetIsNew?: boolean;
  presetLoadingId?: string | null;
  presetCache: Map<string, Preset>;
  activePresetSnapshot?: Preset | null;
  activePresetDraft?: Preset | null;
  activePresetSceneId?: string | null;
  presetDirty?: boolean;
  presetFolders?: PresetFolder[];
  activePresetFolderId?: string | null;
  presetFavorites?: Set<string>;
  presetRatings?: Record<string, number>;
  setlists?: Setlist[];
  activeSetlistId?: string | null;
  setlistCursorIndex?: number;
  /** User-saved per-effect parameter snapshots, keyed by effect type. */
  effectPresets?: Record<string, StoredEffectPreset[]>;
  presetArchiveSession?: PresetArchiveSessionState | null;
  parameters: ParametersState;
  signalTest: SignalTestResult | null;
  demoAudioSelectedId: string | null;
  demoAudioRepeat: boolean;
  logs: LogEntry[];
  resourceLibrary: ResourceLibrary;
  blendLibrary?: BlendLibrary;
  customEffectLibrary?: CustomEffectLibrary;
  appSettings: AppSettings;
  tone3000Session?: Tone3000Session | null;
  jam?: JamState;
  mixer?: MixerState;
  uiSettings?: UiSettings;
  dspPerformance?: DSPPerformanceStats;
  /** Rolling DSP load percentages for the performance plot, oldest first. Only the load
   *  is kept: retaining whole frames pinned a node map per point for a line that reads
   *  one number from each. */
  dspLoadHistoryPercent: number[];
  globalSignalChain?: GlobalSignalChainConfig;
  signalDiagnostics?: SignalLevelDiagnostics | null;
  signalPeakHold?: SignalPeakHold | null;
  environment?: EnvironmentState;
  metronome?: MetronomeState;
  riffLibrary?: RiffLibrary;
  riffCapture?: RiffCaptureState;
  practiceTool?: PracticeToolState;
  missingNodeResources?: Array<{ nodeId: string; resourceType?: string; resourceId?: string; filePath?: string }>;
  layoutLibrary?: LayoutLibrary;
  compositeLibrary?: CompositeEffectDefinition[];
  /** Which mixer slot's signal chain is shown in the signal path bar (UI-only, no DSP effect). */
  focusedMixerPresetId?: string | null;
  /** Saved composite (multi-rig) presets. */
  compositePresets?: CompositePreset[];
  /** Id of the composite (Multi-Rig) preset the current mixer session was loaded from or
   * last saved as, if any — drives the mixer toolbar's Save-as-edit/Delete behavior. Cleared
   * whenever the active mixer's preset membership changes (add/remove a slot). */
  activeCompositePresetId?: string | null;
  /** Available software update, populated when update check finds a newer version. */
  availableUpdate?: { version: string; downloadUrl: string; releaseNotes: string } | null;
  /** Automation & MIDI mapping state */
  automation?: {
    slots: AutomationSlot[];
    registry: AutomationRegistryEntry[];
    maxCustomSlots: number;
  };
}

export interface AutomationMidiMap {
  eventType: number;
  channel: number;
  controller: number;
  mode: number;
  sensitivity: number;
  pickupRange: number;
}

export interface AutomationKeyMap {
  key: string;
  mode: number;
  value: number;
}

export interface AutomationSlot {
  slotId: string;
  label: string;
  address: string;
  nodeSelector?: string;
  isDefault: boolean;
  presetId?: string; // a per-preset MIDI mapping, live only while that preset is active
  value: number;
  midiMap?: AutomationMidiMap;
  keyMap?: AutomationKeyMap[];
}

export interface AutomationRegistryEntry {
  address: string;
  label: string;
  unit: string;
  min: number;
  max: number;
  isStepped: boolean;
  isTrigger: boolean;
}

declare global {
  interface Window {
    NAMBridge: { postMessage: (payload: unknown) => void };
    IPlugSendMsg?: (payload: unknown) => void;
    IPlugReceiveData?: (message: string) => void;
    SoundshedDebug?: {
      captureSnapshot: (reason?: string) => Record<string, unknown>;
      getUiSnapshot: (reason?: string) => Record<string, unknown>;
      getPresetSummary: () => Record<string, unknown>;
    };
    AUDIOFX_REMOTE_BASE_URL?: string;
    SOUNDSHED_BUILD_FLAGS?: {
      jamEnabled?: boolean;
    };
  }
}

export {};
