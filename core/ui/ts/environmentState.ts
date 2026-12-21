export interface EnvironmentState {
  standalone: boolean;
  /** The engine drives the audio devices itself: Settings shows its own device controls. */
  audioDeviceSettings?: boolean;
  /** The host can draw the app with the native UI instead: Settings shows the switch. */
  nativeEditor?: boolean;
  /** The host can launch the experimental Rust + Rune UI when Native (Nano) UI is selected. */
  runeNativeEditor?: boolean;
  /** The host can show its UIs in tabs, all open at once (a debug setting). */
  compareEditors?: boolean;
  /** The language the engine chose when it started, by its code. */
  language?: string;
  /** The languages to offer in Settings. */
  languages?: { code: string; name: string }[];
  version?: string;
  os?: string;
  cpu?: string;
}
