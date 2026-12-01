import { describe, expect, it } from "vitest";
import {
  detectPluginSupportPlatform,
  getPluginFormatChipLabel,
  getUnsupportedPluginSelection,
  inferPluginFormat,
} from "../ts/pluginSupport";

describe("plugin support detection", () => {
  it("detects the host platform from common platform strings", () => {
    expect(detectPluginSupportPlatform("Win32")).toBe("windows");
    expect(detectPluginSupportPlatform("MacIntel")).toBe("mac");
    expect(detectPluginSupportPlatform("Linux x86_64")).toBe("linux");
  });

  it("infers plugin format from metadata before file path", () => {
    expect(inferPluginFormat({ filePath: "C:/Plugins/Amp.vst3", metadata: { pluginFormat: "CLAP" } })).toBe("clap");
  });

  it("allows VST3 on Windows", () => {
    expect(getUnsupportedPluginSelection({ filePath: "C:/Program Files/Common Files/VST3/Amp.vst3" }, "windows"))
      .toBeNull();
  });

  it("warns for Audio Unit resources on Windows", () => {
    expect(getUnsupportedPluginSelection({ filePath: "/Library/Audio/Plug-Ins/Components/Amp.component" }, "windows"))
      .toEqual({ format: "au", label: "Audio Unit" });
  });

  it("allows Audio Unit resources on macOS", () => {
    expect(getUnsupportedPluginSelection({ filePath: "/Library/Audio/Plug-Ins/Components/Amp.component" }, "mac"))
      .toBeNull();
  });

  it("allows LV2 on Windows", () => {
    expect(getUnsupportedPluginSelection({ filePath: "C:/Plugins/Amp.lv2" }, "windows"))
      .toBeNull();
  });

  it("allows LV2 on macOS", () => {
    expect(getUnsupportedPluginSelection({ filePath: "/Library/Audio/Plug-Ins/LV2/Amp.lv2" }, "mac"))
      .toBeNull();
  });

  it("warns for plugin formats that the hosted plugin effect cannot load", () => {
    expect(getUnsupportedPluginSelection({ filePath: "C:/Plugins/Amp.clap" }, "windows"))
      .toEqual({ format: "clap", label: "CLAP" });
  });

  it("allows legacy plugins across desktop platforms", () => {
    expect(getUnsupportedPluginSelection({ filePath: "C:/Plugins/OldAmp.dll" }, "windows")).toBeNull();
    expect(getUnsupportedPluginSelection({ filePath: "/Library/Audio/Plug-Ins/VST/OldAmp.vst" }, "mac")).toBeNull();
    expect(getUnsupportedPluginSelection({ filePath: "/usr/lib/vst/OldAmp.so", metadata: { pluginFormat: "VST" } }, "linux"))
      .toBeNull();
  });

  it("formats legacy chip labels using the platform file extension", () => {
    expect(getPluginFormatChipLabel("vst2", "windows")).toBe(".DLL");
    expect(getPluginFormatChipLabel("vst2", "mac")).toBe(".VST");
    expect(getPluginFormatChipLabel("vst2", "linux")).toBe(".SO");
    expect(getPluginFormatChipLabel("vst3", "windows")).toBe("VST3");
  });

  it("ignores unknown formats to avoid false warnings", () => {
    expect(getUnsupportedPluginSelection({ filePath: "C:/Plugins/Amp.bundle" }, "windows")).toBeNull();
  });
});