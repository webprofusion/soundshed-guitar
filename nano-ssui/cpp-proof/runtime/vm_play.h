#pragma once

#include "vm_chrome.h"

namespace nanoq::ui::ssui_rt {

struct ChainVm {
    bool collapsed = false, iconsMode = false, wrap = true, mixerView = false;
    bool hasMultiRig = false, compositeEditActive = false;
    std::string compositeEditName;
    double areaHeight = 200.0;
    std::vector<SceneTabVm> scenes;
    std::vector<MixerSlotVm> mixerSlots;
    std::vector<SimpleItemVm> pickerCategories;
    std::vector<PickerEffectVm> pickerItems;
    std::string contextNodeName; bool contextNodeEnabled = true;
    double contextX = 100.0, contextY = 100.0;
};

struct EffectVm {
    bool hasSelection = true;
    std::string nodeId = "n1", title = "NAM Amp", category = "amp", icon = "fx-amp";
    bool enabled = true, renaming = false, isBoundary = false;
    bool hasCustomVisual = false, hasPlot = false, hasCustomLayout = false, useCustomLayout = false;
    std::string customKind, channelMode = "Follow";
    bool dspDrawerOpen = false;
    std::string dspCpuText = "0.42 ms", dspLatencyText = "0.0 ms", dspPeakText = "-14.2 dBFS";
    std::string resourceLabel = "NAM"; bool hasResourceSlot = true;
    std::string resourceName = "JCM800 Crunch.nam"; bool resourceMissing = false;
    bool useCalibration = true, showCalibration = true;
    std::vector<ParamVm> params;
    std::vector<SimpleItemVm> effectPresets, resourcePickerItems, layoutOptions;
    std::int64_t resourcePickerTab = 0;
    std::vector<MetricTileVm> analyzerMetrics;
    IrCabVm irCab;
    SpatialVm spatial;
    std::int64_t gateModeIndex = 0; double gateSwellNorm = 0.4;
    bool gateLearnActive = false; std::string gateLearnText;
    std::vector<MixerSlotVm> mixerChannels;
};


} // namespace nanoq::ui::ssui_rt