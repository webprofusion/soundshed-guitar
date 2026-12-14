/**
 * A NAM model's gear category, as Tone3000 and the library file it: pedal, preamp ("outboard"
 * on Tone3000), amp, full rig or cab; "" for anything else. A leaf module, so the Tone3000
 * lookup and the chain rules can both use it without importing each other's features.
 */
export function normalizeNamGearCategory(raw: string): "pedal" | "preamp" | "amp" | "full-rig" | "cab" | "" {
  const value = raw.trim().toLowerCase();
  if (!value) {
    return "";
  }
  if (value === "outboard") {
    return "preamp";
  }
  if (value === "pedal" || value === "preamp" || value === "amp" || value === "full-rig" || value === "cab") {
    return value;
  }
  return "";
}
