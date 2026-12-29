/**
 * LayoutEditingClientTests.cpp - The layout designer's edits on a layout's JSON
 * (core/src/uiclient/LayoutEditing.h), checked against the web designer's rules: a new layout's
 * grid of knobs, copies' names, the requirements a save stamps, element moves kept on the canvas,
 * the undo history's coalescing, and the client keeping each layout's own JSON and the engine's
 * answers to a save and an image pick.
 */

#include "uiclient/EffectLayouts.h"
#include "uiclient/LayoutEditing.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

#include <cmath>
#include <iostream>
#include <string>

namespace ui = guitarfx::uiclient;
namespace le = guitarfx::uiclient::layout_edit;
using json = nlohmann::json;

namespace
{
int gFailures = 0;
constexpr const char* kNow = "2026-11-29T00:00:00Z";

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << std::endl;
        ++gFailures;
    }
}

ui::EffectParamInfo Param(const std::string& key, const std::string& unit = {})
{
    ui::EffectParamInfo p;
    p.key = key;
    p.name = key;
    p.unit = unit;
    return p;
}

void TestNewLayout()
{
    std::vector<ui::EffectParamInfo> params;

    for (int i = 0; i < 9; ++i)
    {
        params.push_back(Param("p" + std::to_string(i), i == 8 ? "toggle" : ""));
    }

    const auto layout = le::NewLayout("Fuzz", "", "Fuzz", params, "2026-11-29T00:00:00.000Z");
    Expect(layout["controls"].size() == 9, "a control per parameter");
    Expect(layout["controls"][0]["position"]["x"] == 40 && layout["controls"][0]["position"]["y"] == 64,
           "the first at 40,60 snapped to the grid");
    Expect(layout["controls"][5]["position"]["x"] == 120 && layout["controls"][5]["position"]["y"] == 144,
           "four to a row, 80 apart");
    Expect(layout["controls"][8]["type"] == "toggle" && layout["controls"][0]["type"] == "knob",
           "a toggle for an on/off parameter");
    // Three rows: 60 + 240 + 40 = 340, rounded to the grid as Math.round does: 344.
    Expect(layout["dimensions"]["height"] == 344, "the canvas tall enough for the rows");
    Expect(!layout.contains("blendId"), "no blend id for a plain effect");
    Expect(le::NewLayout("Fuzz", "", "Fuzz", {}, "")["dimensions"]["height"] == 280, "never shorter than 280");

    const auto parsed = ui::ParseEffectLayout(layout);
    Expect(parsed.controls.size() == 9 && parsed.dimensions.width == 400, "the renderer reads a new layout");
}

void TestCopyNames()
{
    const json layout = {{"layoutId", "a"}, {"name", "Amp"}, {"modifiedAt", "x"}, {"createdAt", "old"}};
    auto copy = le::CopyOfLayout(layout, {"Amp"}, "now");
    Expect(copy["name"] == "Amp (copy)" && copy["layoutId"] != "a", "a copy is named and has its own id");
    Expect(!copy.contains("modifiedAt") && copy["createdAt"] == "now", "a copy is new");

    copy = le::CopyOfLayout(layout, {"Amp", "Amp (copy)"}, "now");
    Expect(copy["name"] == "Amp (copy 2)", "the next free copy number");

    copy = le::CopyOfLayout(json{{"name", "Amp (copy 2)"}}, {"Amp (copy)", "Amp (copy 2)"}, "now");
    Expect(copy["name"] == "Amp (copy 3)", "a copy of a copy does not stack the suffix");

    copy = le::CopyOfLayout(json{{"name", "Mix (copy) of mine"}}, {}, "now");
    Expect(copy["name"] == "Mix (copy) of mine (copy)", "only a trailing copy suffix is taken off");
}

void TestRequirements()
{
    json layout = le::NewLayout("Fuzz", "", "Fuzz", {Param("drive")}, "");
    le::StampRequirements(layout);
    Expect(layout["version"] == 1 && !layout.contains("requires"), "a plain layout is version 1");

    layout["dimensions"]["width"] = 1200;
    layout["controls"][0]["style"]["knobDiameter"] = 60;
    layout["controls"][0]["style"]["knobImage"] = {{"imageId", "img"}, {"mode", "rotate"}};
    layout["controlLabelFontSize"] = 12;
    le::StampRequirements(layout);
    Expect(layout["version"] == 2, "newer features make it version 2");
    Expect(layout["requires"] == json::array({"large-canvas", "text-style", "control-size", "knob-image"}),
           "the requirements in the web's order");
    Expect(layout["controls"][0]["style"]["knobStyle"] == "custom" &&
               layout["controls"][0]["style"]["knobImageId"] == "img",
           "a turning knob face falls back to a custom knob for older apps");

    layout["controls"][0]["style"]["knobImage"] = {{"imageId", "img"}, {"mode", "filmstrip"}, {"frames", 64}};
    le::StampRequirements(layout);
    Expect(layout["controls"][0]["style"]["knobStyle"] == "default" &&
               !layout["controls"][0]["style"].contains("knobImageId"),
           "a filmstrip falls back to the default knob");

    json backdrop = {{"useDefaultControls", true}, {"defaultControlsMainOnly", true}};
    Expect(le::Requirements(backdrop) == std::vector<std::string>{"default-controls-style"},
           "a backdrop's standard controls style");
    backdrop["defaultControlsMainOnly"] = false;
    Expect(le::Requirements(backdrop).empty(), "a plain backdrop needs nothing new");
}

void TestElements()
{
    json layout = le::NewLayout("Fuzz", "", "Fuzz", {Param("drive"), Param("level")}, "");
    const auto label = le::AddLabel(layout, {101, 13});
    Expect(label.kind == le::Kind::Label && le::Find(layout, label) != nullptr, "a label is added");
    Expect(le::PositionOf(layout, label)->x == 104 && le::PositionOf(layout, label)->y == 16, "snapped to the grid");

    const auto overlay = le::AddOverlay(layout, {120, 90});
    Expect(le::SizeOf(layout, overlay)->width == 160, "a rectangle is 160 wide");
    Expect(le::SetPosition(layout, overlay, 1000, -5) && le::PositionOf(layout, overlay)->x == 240 &&
               le::PositionOf(layout, overlay)->y == 0,
           "a rectangle stays wholly on the canvas");
    Expect(le::SetSize(layout, overlay, 4, 1000) && le::SizeOf(layout, overlay)->width == le::kMinOverlaySize,
           "a rectangle no smaller than the minimum");

    Expect(le::AddColourBackground(layout).layer == 0 && le::AddColourBackground(layout).layer == 1 &&
               le::AddColourBackground(layout).Empty(),
           "two background layers, no more");
    Expect(le::Restack(layout, le::Ref::Background(0), +1) && le::Find(layout, le::Ref::Background(1)) != nullptr,
           "backgrounds swap layers");
    Expect(le::SetImageBackground(layout, 1, "img").layer == 1 &&
               (*le::Find(layout, le::Ref::Background(1)))["type"] == "image",
           "a picture replaces a layer");

    const auto order = le::Elements(layout);
    Expect(order.size() == 6 && order.front().kind == le::Kind::Background && order.back() == label,
           "the layers list goes bottom up");

    Expect(le::AddParamControl(layout, Param("drive"), {0, 0}).Empty(), "a parameter is placed once");
    Expect(le::Remove(layout, le::Ref::Control("drive")) && le::Find(layout, le::Ref::Control("drive")) == nullptr,
           "a control is removed");
    Expect(!le::AddParamControl(layout, Param("drive"), {0, 0}).Empty(), "and can be placed again");

    const auto clip = le::CopyElement(layout, label);
    const auto pasted = le::Paste(layout, clip, 16, 16);
    Expect(!pasted.Empty() && !(pasted == label) && le::PositionOf(layout, pasted)->x == 120,
           "a pasted label is new and offset");
    Expect(le::Paste(layout, le::CopyElement(layout, le::Ref::Control("level")), 8, 8).Empty(),
           "a control's copy needs its parameter free");
    Expect(le::CopyElement(layout, le::Ref::Background(0)).is_null(), "a background is not copied");

    Expect(le::Restack(layout, label, +1) && layout["textLabels"][1]["id"] == label.id, "a label moves up the stack");
    Expect(!le::Restack(layout, label, +1), "not past the top");
}

void TestResources()
{
    ui::EffectTypeInfo amp;
    amp.type = "NAM";
    amp.requiresResource = true;
    amp.resourceType = "nam";
    auto slots = le::ResourceCandidates(&amp, {});
    Expect(slots.size() == 1 && slots[0].controlKey == "__resource__:primary:0" && slots[0].displayName == "Model",
           "an amp's own model slot");

    ui::ExposedResourceInfo cab;
    cab.resourceId = "cabA";
    cab.displayName = "Cab A";
    cab.resourceType = "ir";
    cab.resourceIndex = 1;
    slots = le::ResourceCandidates(&amp, {cab});
    Expect(slots.size() == 1 && slots[0].controlKey == "__resource__:cabA:1", "an exposed slot instead");

    json layout = le::NewLayout("NAM", "", "Amp", {}, "");
    const auto ref = le::AddResourceControl(layout, slots[0], {40, 40});
    const auto* control = le::Find(layout, ref);
    Expect(control != nullptr && (*control)["bindingType"] == "resource" && (*control)["exposedResourceId"] == "cabA",
           "a slot control names its slot");
    Expect(le::NameOf(layout, ref, &amp).kind == "Slot" && le::NameOf(layout, ref, &amp).name == "Cab A",
           "a slot is listed by its name");
    Expect(le::SetSize(layout, ref, 30, 99) && le::SizeOf(layout, ref)->width == 120 &&
               le::SizeOf(layout, ref)->height == 36,
           "a slot's width changes, its height does not");
}

void TestFreeSpot()
{
    json layout = le::NewLayout("Fuzz", "", "Fuzz", {}, "");
    const auto first = le::FreeSpot(layout, 48, 48, {});
    Expect(first.x == 16 && first.y == 16, "the top left after a margin");
    const auto next = le::FreeSpot(layout, 48, 48, {{16, 16, 48, 48}});
    Expect(next.y == 16 && next.x >= 72, "beside what is there");
    const auto full = le::FreeSpot(layout, 48, 48, {{0, 0, 400, 280}});
    Expect(full.x == 176 && full.y == 120, "the centre when nothing is free");
    const auto onward = le::FreeSpot(layout, 48, 48, {{0, 0, 400, 280}, {176, 120, 48, 48}});
    Expect(onward.x == 192 && onward.y == 136, "two grid steps on from one already in the centre");

    // Rows of knobs leave a strip above them too low for the whole margin.
    const std::vector<le::Box> knobs{{40, 64, 320, 148}};
    const auto near = le::FreeSpot(layout, 180, 48, knobs);
    Expect(near.x == 8 && near.y == 8, "nearer to the edge before the centre");
    const auto edge = le::FreeSpot(layout, 180, 64, knobs);
    Expect(edge.x == 0 && edge.y == 0, "against the edge and what is there before the centre");
}

void TestHistory()
{
    le::EditHistory history;
    json layout = {{"name", "a"}};
    history.Record(layout, "name", 0.0);
    layout["name"] = "ab";
    history.Record(layout, "name", 0.5);
    layout["name"] = "abc";
    Expect(history.UndoCount() == 1, "typing in one field is one step");
    Expect(history.Undo(layout) && layout["name"] == "a", "undo goes back to before the typing");
    Expect(history.Redo(layout) && layout["name"] == "abc", "redo comes back");

    history.Record(layout, "name", 10.0);
    Expect(history.RedoCount() == 0, "a new edit drops the redo steps");
    history.Break();
    history.Record(layout, "name", 10.2);
    Expect(history.UndoCount() == 3, "a break starts a new step");

    for (int i = 0; i < 80; ++i)
    {
        history.Record(layout, {}, 20.0 + i);
    }

    Expect(history.UndoCount() == le::EditHistory::kMaxSteps, "at most fifty steps");

    history.Clear();
    history.Record(layout, "colour", 100.0);
    history.Hold("colour");
    history.Record(layout, "colour", 100.1);
    history.Record(layout, "colour", 130.0);
    Expect(history.UndoCount() == 2, "an open colour picker is one step of its own, however long it is open");
    history.Release();
    history.Record(layout, "colour", 130.1);
    Expect(history.UndoCount() == 3, "and what follows it is another");
}

void TestLayers()
{
    json layout = le::NewLayout("Fuzz", "", "Fuzz", {Param("drive"), Param("level")}, "");
    Expect(le::LayerGroups(layout).size() == 1, "an empty group is left out");
    le::AddColourBackground(layout);
    le::AddColourBackground(layout);
    const auto rectangle = le::AddOverlay(layout, {0, 0});
    const auto label = le::AddLabel(layout, {0, 0});
    const auto groups = le::LayerGroups(layout);
    Expect(groups.size() == 4 && groups[0].group == le::LayerGroup::Labels && groups[0].refs.front() == label &&
               groups[1].refs.size() == 2 && groups[2].refs.front() == rectangle &&
               groups[3].group == le::LayerGroup::Backgrounds,
           "labels, controls, rectangles, backgrounds");
    Expect(groups[1].refs.front() == le::Ref::Control("level") && groups[3].refs.front() == le::Ref::Background(1),
           "the front-most first in each");
    Expect(le::CanRestack(layout, le::Ref::Control("drive"), +1) &&
               !le::CanRestack(layout, le::Ref::Control("drive"), -1) && !le::CanRestack(layout, label, +1),
           "what can be moved up or down");

    ui::EffectTypeInfo fuzz;
    fuzz.parameters = {Param("drive")};
    Expect(!le::IsMissingControl(layout, le::Ref::Control("drive"), &fuzz, {}) &&
               le::IsMissingControl(layout, le::Ref::Control("level"), &fuzz, {}),
           "a control the effect has no parameter for");

    layout["useDefaultControls"] = true;
    const auto standard = le::LayerGroups(layout);
    Expect(standard[1].refs.size() == 1 && standard[1].refs.front() == le::Ref::Controls(),
           "the standard controls are one row");

    le::Remove(layout, le::Ref::Background(1));
    Expect(!le::CanRestack(layout, le::Ref::Background(0), +1), "one background has nothing to go in front of");
}

void TestStandardControlsArea()
{
    json layout = le::NewLayout("Fuzz", "", "Fuzz", {}, "");
    layout["useDefaultControls"] = true;
    const auto controls = le::Ref::Controls();
    le::SetPosition(layout, controls, 30, 40);
    le::SetControlsAreaSide(layout, true, 200.0);
    Expect(le::SizeOf(layout, controls)->width == 200 && le::SizeOf(layout, controls)->height == 240,
           "one side takes the other from the room left");
    le::FitControlsArea(layout);
    Expect(le::SizeOf(layout, controls)->width == 340 && le::SizeOf(layout, controls)->height == 200,
           "fitted with even margins");
    Expect(le::AlignElement(layout, controls, {100, 50}, le::AlignEdge::Right) &&
               le::PositionOf(layout, controls)->x == 300,
           "aligned by the size it is drawn at");
    le::SetControlsAreaSide(layout, false, std::nullopt);
    Expect(!le::SizeOf(layout, controls), "and taken away");
}

void TestStayingInside()
{
    Expect(le::KeepInside(390, 50, 400, 100) == 350 && le::KeepInside(-5, 50, 400, 100) == 0, "held inside");
    Expect(le::KeepInside(420, 50, 400, 410) == 410 && le::KeepInside(380, 50, 400, 410) == 380,
           "one already outside comes back, and goes no further out");
    Expect(le::KeepInside(-150, 500, 400, 0) == -100, "one larger than the layout moves over it");

    json layout = le::NewLayout("Fuzz", "", "Fuzz", {Param("drive")}, "");
    const auto drive = le::Ref::Control("drive");
    le::SetPosition(layout, drive, 1000, 1000, ui::LayoutSize{80, 72});
    Expect(le::PositionOf(layout, drive)->x == 320 && le::PositionOf(layout, drive)->y == 208,
           "a control stays inside by the size it is drawn at");
}

void TestResetFootswitchAndBackground()
{
    json layout = le::NewLayout("Fuzz", "b1", "Mine", {Param("drive"), Param("level")}, "then");
    layout["author"] = "Alice";
    const auto footswitch = le::AddFootswitch(layout, {100, 100});
    const auto& style = (*le::Find(layout, footswitch))["style"];
    Expect(style["toggleBypassOnClick"] == true && style["borderRadius"] == 32 &&
               le::NameOf(layout, footswitch, nullptr).kind == "Footswitch",
           "a round rectangle that switches the effect");

    const auto reset = le::ResetLayout(layout, {Param("drive")}, "now");
    Expect(reset["layoutId"] == layout["layoutId"] && reset["name"] == "Mine" && reset["author"] == "Alice" &&
               reset["createdAt"] == "then" && reset["blendId"] == "b1",
           "a reset layout is still the same layout");
    Expect(reset["controls"].size() == 1 && reset["overlays"].empty(), "laid out afresh");

    le::AddColourBackground(layout);
    auto& bg = *le::Find(layout, le::Ref::Background(0));
    bg["size"] = "tile";
    bg["offsetX"] = 12;
    bg["opacity"] = 0.5;
    le::SetImageBackground(layout, 0, "img");
    const auto& picture = *le::Find(layout, le::Ref::Background(0));
    Expect(picture["value"] == "img" && picture["size"] == "tile" && picture["offsetX"] == 12 &&
               picture["opacity"] == 0.5,
           "another picture keeps how the last one was placed");
}

void TestColours()
{
    Expect(le::ParseHexColour("#FFAA00") == "#ffaa00" && le::ParseHexColour("ffaa00") == "#ffaa00" &&
               le::ParseHexColour(" fa0 ") == "#ffaa00",
           "hex with or without the #");
    Expect(!le::ParseHexColour("") && !le::ParseHexColour("#12") && !le::ParseHexColour("orange"), "not a hex colour");

    for (const char* hex : {"#000000", "#ffffff", "#ff0000", "#1a1a2e", "#f59e0b", "#3b82f6", "#808080"})
    {
        Expect(le::HslToHex(le::HexToHsl(hex)) == hex, std::string("there and back: ") + hex);
    }

    const auto orange = le::HexToHsl("#ff8000");
    Expect(std::abs(orange.hue - 30.1) < 0.2 && orange.saturation == 1.0 && std::abs(orange.lightness - 0.5) < 0.01,
           "an orange's hue");
}

void TestNormalize()
{
    json layout = {{"dimensions", {{"width", 50}, {"height", 9000}}},
                   {"backgrounds", json::array({{{"layerIndex", 3}}, {{"layerIndex", 3}}, {{"layerIndex", 4}}})},
                   {"textLabels", json::array({{{"text", "x"}}})}};
    le::Normalize(layout);
    Expect(layout["dimensions"]["width"] == le::kMinWidth && layout["dimensions"]["height"] == le::kMaxHeight,
           "the canvas within its limits");
    Expect(layout["backgrounds"].size() == 2 && layout["backgrounds"][1]["layerIndex"] == 1,
           "each background its own layer");
    Expect(!layout["textLabels"][0].value("id", std::string()).empty(), "a label gets an id");
    Expect(layout["controls"].is_array() && layout["overlays"].is_array(), "the lists are arrays");
}

void TestClientReplies()
{
    std::vector<std::string> sent;
    ui::UiClient client([&sent](const std::string& message) { sent.push_back(message); });
    int notified = 0;
    auto subscription = client.Subscribe(ui::Topic::EffectLayouts, [&notified] { ++notified; });

    const json layout = {{"layoutId", "L1"}, {"name", "Mine"}, {"futureField", {{"keep", true}}}};
    const json library = {{"byEffectType", {{"Fuzz", json::array({{{"layoutId", "L1"}, {"layout", layout}}})}}}};
    client.Enqueue(json{{"type", "layoutLibraryLoaded"}, {"layoutLibrary", library}}.dump());
    client.DrainPending();
    const auto& state = client.State().layouts;
    Expect(state.rawLayouts.count("L1") == 1 && state.rawLayouts.at("L1")["futureField"]["keep"] == true,
           "a layout's own JSON is kept whole");

    client.Enqueue(json{{"type", "layoutSaveFailed"}, {"layoutId", "L1"}, {"message", "disk full"}}.dump());
    client.DrainPending();
    Expect(state.lastSave.serial == 1 && !state.lastSave.ok && state.lastSave.message == "disk full",
           "a failed save is told");
    client.Enqueue(json{{"type", "layoutSaved"}, {"layoutId", "L1"}}.dump());
    client.DrainPending();
    Expect(state.lastSave.serial == 2 && state.lastSave.ok, "a save is told");

    client.Enqueue(json{{"type", "layoutImageSelected"},
                        {"imageId", "img1"},
                        {"url", "https://x/img1.png"},
                        {"purpose", "background"},
                        {"layerIndex", 1}}
                       .dump());
    client.DrainPending();
    Expect(state.lastImagePick.serial == 1 && state.lastImagePick.imageId == "img1" &&
               state.lastImagePick.layerIndex == 1 && state.images.count("img1") == 1,
           "a picked image is drawn at once");

    client.Enqueue(json{{"type", "layoutImageSelected"},
                        {"imageId", "img2"},
                        {"pickerId", "pick-1"},
                        {"category", "knob"},
                        {"factory", false},
                        {"bytes", 4096},
                        {"width", 128},
                        {"height", 128}}
                       .dump());
    client.DrainPending();
    Expect(state.lastImagePick.serial == 2 && state.lastImagePick.pickerId == "pick-1",
           "pickerId is preserved for image picker callbacks");
    Expect(state.images.count("img2") == 1 && state.images.at("img2").category == "knob" &&
               state.images.at("img2").bytes == 4096,
           "image metadata is parsed");

    client.Enqueue(json{{"type", "layoutExportSaved"}, {"path", "C:/tmp/a.sgfxlayout.zip"}}.dump());
    client.DrainPending();
    Expect(state.lastExport.serial == 1 && state.lastExport.ok && state.lastExport.path == "C:/tmp/a.sgfxlayout.zip",
           "export reply recorded");

    client.Enqueue(json{{"type", "layoutImported"},
                        {"layout", {{"name", "Imported"}, {"dimensions", {{"width", 500}, {"height", 300}}}}},
                        {"importedImages", 2},
                        {"skippedImages", 1}}
                       .dump());
    client.DrainPending();
    Expect(state.lastImport.serial == 1 && state.lastImport.ok && state.lastImport.importedImages == 2 &&
               state.lastImport.skippedImages == 1,
           "import reply recorded");
    Expect(notified == 7, "each answer notifies");

    sent.clear();
    ui::UiCommands commands(client);
    commands.SaveEffectLayout("Fuzz", "", "L1", layout);
    commands.DeleteEffectLayout("Fuzz", "", "L1");
    commands.BrowseLayoutImage("L1", "background", 1, "", "pick-9");
    commands.SetLayoutImageCategory("img2", "switch");
    commands.SetLayoutImageCredit("img2", "CC-BY-4.0", "Alice");
    commands.ExportEffectLayout(layout, "Fuzz.sgfxlayout.zip");
    commands.ImportEffectLayout("L1", "Fuzz");
    Expect(sent.size() == 7, "the editor's seven requests");
    Expect(state.images.at("img2").category == "switch" && state.images.at("img2").license == "CC-BY-4.0" &&
               state.images.at("img2").credit == "Alice",
           "category and credit update client state at once");

    if (sent.size() == 7)
    {
        const auto save = json::parse(sent[0]);
        Expect(save["type"] == "saveEffectLayout" && save["layout"]["futureField"]["keep"] == true,
               "a save sends the whole layout");
        Expect(json::parse(sent[1])["type"] == "deleteLayout", "a delete");
        const auto browse = json::parse(sent[2]);
        Expect(browse["layerIndex"] == 1 && browse["pickerId"] == "pick-9", "an image pick names its layer and picker");
        Expect(json::parse(sent[3])["type"] == "setLayoutImageCategory", "set category");
        Expect(json::parse(sent[4])["type"] == "setLayoutImageCredit", "set credit");
        Expect(json::parse(sent[5])["type"] == "exportEffectLayout", "export layout");
        Expect(json::parse(sent[6])["type"] == "importEffectLayout", "import layout");
    }
}

void TestMediaShadowsAndAlign()
{
    std::map<std::string, ui::LayoutImageRef> images;
    ui::LayoutImageRef stripRef;
    stripRef.imageId = "knob_strip";
    stripRef.fileName = "knob_strip.png";
    stripRef.width = 64;
    stripRef.height = 64 * 31;
    images[stripRef.imageId] = stripRef;

    ui::LayoutImageRef swOff;
    swOff.imageId = "sw_off";
    swOff.fileName = "sw_off.png";
    swOff.width = 40;
    swOff.height = 80;
    images[swOff.imageId] = swOff;

    const auto sq = le::SquareFrameStrip(64, 64 * 31);
    Expect(sq && sq->frames == 31 && sq->columns == 1, "vertical square-frame strip detected");
    const auto hsq = le::SquareFrameStrip(64 * 16, 64);
    Expect(hsq && hsq->frames == 16 && hsq->columns == 16, "horizontal square-frame strip detected");

    auto layout = le::NewLayout("Fuzz", "", "Fuzz", {Param("gain", "Gain")}, kNow);
    le::SetKnobImageMode(layout, "filmstrip", images);
    le::SetKnobImageId(layout, "knob_strip", images);
    Expect(layout["knobImage"]["frames"] == 31 && !layout["knobImage"].contains("columns"),
           "filmstrip frames auto-detected on layout knob");

    le::SetSwitchImageField(layout, "switchImage", "offImageId", "sw_off", images);
    Expect(layout["switchImage"]["offImageId"] == "sw_off" && layout["switchImage"]["aspect"] == 2.0,
           "switch off image records aspect ratio");
    le::SetSwitchImageField(layout, "switchImage", "strip", "knob_strip", images, 2);
    le::SetSwitchStripFrames(layout, "switchImage", 4, images);
    Expect(layout["switchImage"]["strip"]["frames"] == 4, "switch strip frame count updated");
    le::SetSwitchImageField(layout, "switchImage", "offImageId", "", images);
    le::SetSwitchImageField(layout, "switchImage", "strip", "", images);
    Expect(!layout.contains("switchImage"), "empty switchImage pruned");

    le::SetControlShadowEnabled(layout, true);
    le::SetControlShadowField(layout, "angle", -45.0);
    le::SetControlShadowField(layout, "elevation", 99.0);
    le::SetControlShadowField(layout, "softness", 0.75);
    Expect(layout["controlShadow"]["angle"] == 315.0 && layout["controlShadow"]["elevation"] == 80.0 &&
               layout["controlShadow"]["softness"] == 0.75,
           "shadow angles wrap and elevation clamps");
    le::SetControlCastShadow(layout, "gain", false);
    Expect(layout["controls"][0]["style"]["castShadow"] == false, "per-control shadow opt-out");
    le::SetControlCastShadow(layout, "gain", true);
    Expect(!layout["controls"][0]["style"].contains("castShadow"), "re-enabling removes opt-out");

    const auto ctrlRef = le::Ref::Control("gain");
    Expect(le::AlignElement(layout, ctrlRef, {60, 80}, le::AlignEdge::Center), "align center");
    Expect(le::PositionOf(layout, ctrlRef)->x == 170.0, "center x = (400 - 60) / 2");
    Expect(le::AlignElement(layout, ctrlRef, {60, 80}, le::AlignEdge::Bottom), "align bottom");
    Expect(le::PositionOf(layout, ctrlRef)->y == 200.0, "bottom y = 280 - 80");
    Expect(le::AlignElement(layout, ctrlRef, {60, 80}, le::AlignEdge::Left), "align left");
    Expect(le::PositionOf(layout, ctrlRef)->x == 0.0, "left x = 0");
}

void TestAssetsCreditsAndImport()
{
    Expect(le::CleanCredit("  Alice\n\tBob   ") == "Alice Bob", "credit whitespace collapsed");
    Expect(le::IsValidImageLicense("CC-BY-4.0") && !le::IsValidImageLicense("bogus"), "license validation");

    auto layout = le::NewLayout("Fuzz", "", "Fuzz", {Param("gain", "Gain")}, kNow);
    le::SetImageBackground(layout, 0, "bg_1");
    layout["knobImage"] = {{"mode", "filmstrip"}, {"imageId", "tall_strip"}, {"frames", 128}};

    std::map<std::string, ui::LayoutImageRef> images;
    ui::LayoutImageRef tall;
    tall.imageId = "tall_strip";
    tall.fileName = "tall.png";
    tall.width = 512;
    tall.height = 20000;
    images["tall_strip"] = tall;

    const auto assets = le::CollectLayoutAssets(layout, images);
    Expect(assets.size() == 2, "collects background and knob strip");
    Expect(!assets[0].warnings.empty() && assets[0].imageId == "bg_1", "missing image flagged");
    Expect(!assets[1].warnings.empty() && assets[1].imageId == "tall_strip", "tall filmstrip flagged");

    const int replaced = le::ReplaceImageId(layout, "bg_1", "bg_2");
    Expect(replaced == 1 && layout["backgrounds"][0]["value"] == "bg_2", "replace image id rewrites refs");

    ui::LayoutImageRef unfiled;
    unfiled.imageId = "bg_2";
    std::map<std::string, json> rawLayouts = {{"L1", layout}};
    Expect(le::InferImageCategory(unfiled, rawLayouts) == "background", "infers category from layout usage");

    const auto prepared = le::PrepareImportedLayout(layout, "Amp", "B1", "L9", "Fallback", {"gain"}, {}, kNow);
    Expect(prepared.layout["layoutId"] == "L9" && prepared.layout["effectType"] == "Amp" &&
               prepared.layout["blendId"] == "B1" && prepared.unmatchedControls == 0,
           "import retargets to open slot");
    const auto preparedUnmatched = le::PrepareImportedLayout(layout, "Amp", "", "L9", "Fallback", {}, {}, kNow);
    Expect(preparedUnmatched.unmatchedControls == 1, "counts unmatched controls");
}
} // namespace

int main()
{
    TestNewLayout();
    TestCopyNames();
    TestRequirements();
    TestElements();
    TestResources();
    TestFreeSpot();
    TestHistory();
    TestLayers();
    TestStandardControlsArea();
    TestStayingInside();
    TestResetFootswitchAndBackground();
    TestColours();
    TestNormalize();
    TestClientReplies();
    TestMediaShadowsAndAlign();
    TestAssetsCreditsAndImport();

    if (gFailures != 0)
    {
        std::cerr << gFailures << " failure(s)" << std::endl;
        return 1;
    }

    std::cout << "LayoutEditingClientTests passed" << std::endl;
    return 0;
}
