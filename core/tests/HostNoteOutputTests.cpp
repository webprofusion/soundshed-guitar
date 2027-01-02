/**
 * @file HostNoteOutputTests.cpp
 * @brief Guitar to MIDI's notes on their way out of the app (dsp/HostNoteOutput.h, Send MIDI Out).
 *
 * HostNoteOutput on its own:
 *  - a note goes out once, and is let go when its source is gone;
 *  - messages nobody took are made again, so a full queue cannot leave a note hanging;
 *  - a block worked through in chunks keeps each message's place in the whole block;
 *  - Release() (the host's bypass) lets go of what is held, and the note comes back after it.
 *
 * Through the mixer, playing audio:
 *  - nothing goes out with the switch off, its default; with it on, the phrase does;
 *  - bypassing the effect, switching it off, muting the preset or replacing it lets the note go;
 *  - an effect inside a composite sends too, and stops when the composite is bypassed;
 *  - a block larger than the mixer was prepared for gives the same MIDI as ordinary ones.
 */

#include <algorithm>
#include <functional>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

#include "dsp/EffectRegistry.h"
#include "dsp/HostNoteOutput.h"
#include "dsp/MultiPresetMixer.h"
#include "dsp/effects/BuiltinEffects.h"
#include "dsp/effects/CompositeEffectProcessor.h"
#include "helpers/GuitarToMidiTestSupport.h"
#include "presets/PresetTypes.h"
#include "resources/ResourceLibrary.h"

using namespace guitarfx;
using namespace guitarfx::test;
using namespace guitarfx::test::g2m;

namespace
{
constexpr std::size_t kAnyRoom = HostNoteOutput::kMaxMessages;
constexpr const char* kCompositeType = "test-composite-g2m";

int gChecks = 0;
int gFailures = 0;

void Check(bool condition, const std::string& what, const std::string& detail = "")
{
    ++gChecks;
    gFailures += condition ? 0 : 1;
    std::cout << (condition ? "  [PASS] " : "  [FAIL] ") << what;

    if (!condition && !detail.empty())
    {
        std::cout << " (" << detail << ")";
    }

    std::cout << std::endl;
}

std::vector<Midi> Collect(HostNoteOutput& out, std::size_t at = 0, std::size_t room = kAnyRoom)
{
    std::vector<Midi> midi;

    for (const auto& m : out.Take(room))
    {
        midi.push_back({m.status, m.data1, m.data2, at + static_cast<std::size_t>(m.sampleOffset)});
    }

    return midi;
}

NoteBlock Holding(int note, int startOffset = -1)
{
    NoteBlock block;
    block.toHost = true;
    block.heldNote = note;
    block.heldVelocity = 90;

    if (startOffset >= 0)
    {
        NoteEvent on;
        on.note = static_cast<std::uint8_t>(note);
        on.velocity = 90;
        on.sampleOffset = startOffset;
        block.Push(on);
    }

    return block;
}

void TestOutputAlone()
{
    std::cout << "\nHostNoteOutput on its own" << std::endl;
    const NoteBlock starts = Holding(60, 10);
    const NoteBlock holds = Holding(60);

    {
        HostNoteOutput out;
        out.BeginBlock();
        out.Add(&starts);
        out.EndChunk(64);
        const auto on = Collect(out);
        Check(on.size() == 1 && on[0].Type() == 0x90 && on[0].data1 == 60 && on[0].data2 == 90 && on[0].sample == 10,
              "a note goes out where it starts");
        Check(Collect(out).empty(), "and is taken once");

        out.BeginBlock();
        out.Add(&holds);
        out.EndChunk(64);
        Check(Collect(out).empty(), "a held note sends nothing more");

        out.BeginBlock();
        out.EndChunk(64);
        const auto off = Collect(out);
        Check(off.size() == 1 && off[0].Type() == 0x80 && off[0].data1 == 60, "and is let go once its source is gone");

        out.BeginBlock();
        out.EndChunk(64);
        Check(Collect(out).empty(), "then nothing");
    }

    {
        HostNoteOutput out;
        out.BeginBlock();
        out.Add(&starts);
        out.EndChunk(64);
        Check(Collect(out, 0, 0).empty(), "with no room, nothing is taken");

        out.BeginBlock();
        out.Add(&holds);
        out.EndChunk(64);
        const auto late = Collect(out);
        Check(late.size() == 1 && late[0].Type() == 0x90 && late[0].data1 == 60, "and the note goes out a block late");

        out.BeginBlock();
        out.EndChunk(64);
        Check(Collect(out, 0, 0).empty(), "a note-off with no room waits too");
        out.BeginBlock();
        out.EndChunk(64);
        const auto off = Collect(out);
        Check(off.size() == 1 && off[0].Type() == 0x80, "and is not lost");
    }

    {
        HostNoteOutput out;
        out.BeginBlock();
        out.EndChunk(64);
        out.Add(&starts);
        out.EndChunk(64);
        out.EndChunk(64);
        const auto midi = Collect(out);
        Check(midi.size() == 2 && midi[0].sample == 74 && midi[1].Type() == 0x80 && midi[1].sample == 191,
              "each chunk's messages fall at their place in the whole block");
    }

    {
        HostNoteOutput out;
        out.BeginBlock();
        out.Add(&starts);
        out.EndChunk(64);
        (void)Collect(out);
        out.Release();
        const auto off = Collect(out);
        Check(off.size() == 1 && off[0].Type() == 0x80, "the host's bypass lets the note go");
        out.Release();
        Check(Collect(out).empty(), "once");
        out.BeginBlock();
        out.Add(&holds);
        out.EndChunk(64);
        Check(NoteOns(Collect(out)) == std::vector<int>{60}, "and a note still held returns after it");
    }
}

GraphNode Node(const std::string& id, const std::string& type)
{
    GraphNode node;
    node.id = id;
    node.type = type;
    node.enabled = true;
    return node;
}

Preset MakePreset(const std::string& id, const std::string& type, bool send)
{
    Preset preset;
    preset.id = id;
    preset.name = id;
    preset.graph.nodes = {Node("__input__", kNodeTypeInput), Node("fx", type), Node("__output__", kNodeTypeOutput)};
    preset.graph.edges = {{"__input__", "fx"}, {"fx", "__output__"}};

    if (type == "guitar_to_midi")
    {
        preset.graph.nodes[1].params["mode"] = 0.0;
        preset.graph.nodes[1].params["midiOut"] = send ? 1.0 : 0.0;
    }

    return preset;
}

struct Rig
{
    ResourceLibrary library;
    MultiPresetMixer mixer;

    explicit Rig(const Preset& preset)
    {
        mixer.SetResourceLibrary(&library);
        mixer.Prepare(kRate, kBlock);
        mixer.AddActivePreset(preset, preset.id, preset.name);
    }

    /// Plays `audio` in blocks of `block`; `at` runs before each one.
    std::vector<Midi> Play(const std::vector<float>& audio, int block = kBlock,
                           const std::function<void(std::size_t)>& at = {})
    {
        std::vector<Midi> midi;
        const auto size = static_cast<std::size_t>(block);
        std::vector<float> in(size), outL(size), outR(size);

        for (std::size_t start = 0; start + size <= audio.size(); start += size)
        {
            if (at)
            {
                at(start);
            }

            std::copy_n(audio.begin() + static_cast<std::ptrdiff_t>(start), size, in.begin());
            float* ins[2] = {in.data(), in.data()};
            float* outs[2] = {outL.data(), outR.data()};
            mixer.Process(ins, outs, block);
            const auto sent = Collect(mixer.HostNotes(), start);
            midi.insert(midi.end(), sent.begin(), sent.end());
        }

        return midi;
    }
};

std::string Describe(const std::vector<Midi>& midi)
{
    std::string text;

    for (const auto& m : midi)
    {
        text += std::to_string(m.status) + ":" + std::to_string(m.data1) + "@" + std::to_string(m.sample) + " ";
    }

    return text;
}

/// A long note, and `change` made half a second into it: the note must go out, and stop within
/// the block the change lands on.
void CheckLetsGo(const Preset& preset, const std::string& what, const std::function<void(MultiPresetMixer&)>& change)
{
    const auto audio = RenderPhrase({Note(0.1, 1.5, 57)}, 1.2, kRate);
    const std::size_t changeAt = static_cast<std::size_t>(kBlock) * 190; // 0.51 s
    Rig rig(preset);
    const auto midi = rig.Play(audio, kBlock, [&](std::size_t start) {
        if (start == changeAt)
        {
            change(rig.mixer);
        }
    });
    const auto off = std::find_if(midi.begin(), midi.end(), [](const Midi& m) { return m.Type() == 0x80; });
    Check(NoteOns(midi) == std::vector<int>{57} && off != midi.end() && off->sample >= changeAt &&
              off->sample < changeAt + kBlock,
          what, Describe(midi));
}

void TestThroughMixer()
{
    std::cout << "\nThrough the mixer" << std::endl;
    const auto audio = RenderPhrase({Note(0.1, 0.3, 57), Note(0.5, 0.3, 60), Note(0.9, 0.3, 64)}, 1.4, kRate);
    const std::vector<int> phrase{57, 60, 64};
    const auto sending = MakePreset("p", "guitar_to_midi", true);

    {
        Preset untouched = MakePreset("p", "guitar_to_midi", false);
        untouched.graph.nodes[1].params.erase("midiOut");
        Rig rig(untouched);
        Check(rig.Play(audio).empty(), "nothing goes out by default");
    }

    std::vector<Midi> ordinary;
    {
        Rig rig(sending);
        ordinary = rig.Play(audio);
        const auto offs =
            std::count_if(ordinary.begin(), ordinary.end(), [](const Midi& m) { return m.Type() == 0x80; });
        Check(NoteOns(ordinary) == phrase && offs == 3, "with Send MIDI Out on, the phrase does, note for note",
              Describe(ordinary));
    }

    {
        Rig rig(sending);
        const auto large = rig.Play(audio, kBlock * 4);
        const auto same = [](const Midi& a, const Midi& b) {
            return a.status == b.status && a.data1 == b.data1 && a.data2 == b.data2 && a.sample == b.sample;
        };
        Check(!large.empty() && std::equal(large.begin(), large.end(), ordinary.begin(), ordinary.end(), same),
              "and the same from blocks larger than the mixer was prepared for", Describe(large));
    }

    CheckLetsGo(sending, "bypassing the effect lets the note go",
                [](MultiPresetMixer& mixer) { mixer.SetNodeEnabledByType(EffectGuids::kGuitarToMidi, false); });
    CheckLetsGo(sending, "so does switching Send MIDI Out off",
                [](MultiPresetMixer& mixer) { mixer.SetNodeParamByType(EffectGuids::kGuitarToMidi, "midiOut", 0.0); });
    CheckLetsGo(sending, "and muting the preset", [](MultiPresetMixer& mixer) { mixer.SetPresetMute("p", true); });
    CheckLetsGo(sending, "and replacing it with one that sends nothing", [](MultiPresetMixer& mixer) {
        mixer.ReplaceActivePresetInPlace(MakePreset("p", "guitar_to_midi", false), "p", "p");
    });

    {
        Rig rig(MakePreset("p", kCompositeType, true));
        const auto midi = rig.Play(audio);
        Check(NoteOns(midi) == phrase, "an effect inside a composite sends too", Describe(midi));
    }

    CheckLetsGo(MakePreset("p", kCompositeType, true), "until the composite is bypassed",
                [](MultiPresetMixer& mixer) { mixer.SetNodeEnabledByType(kCompositeType, false); });
}

void RegisterComposite()
{
    CompositeEffectDefinition definition;
    definition.id = kCompositeType;
    definition.name = kCompositeType;
    definition.innerGraph = MakePreset("inner", "guitar_to_midi", true).graph;

    EffectTypeInfo info;
    info.type = kCompositeType;
    info.displayName = kCompositeType;
    info.category = "utility";
    EffectRegistry::Instance().Register(
        info.type, info, [definition]() { return std::make_unique<CompositeEffectProcessor>(definition); });
}
} // namespace

int main()
{
    std::cout << "Host note output tests" << std::endl;
    RegisterAllEffects();
    RegisterComposite();

    TestOutputAlone();
    TestThroughMixer();

    std::cout << "\n" << (gChecks - gFailures) << "/" << gChecks << " checks passed" << std::endl;
    return gFailures == 0 ? 0 : 1;
}
