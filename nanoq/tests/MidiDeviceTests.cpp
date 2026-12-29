// The MIDI devices of the Android apps, as far as they need no device: the parser that turns a port's
// bytes into messages (src/MidiStreamParser.h), and StandaloneDevices over a backend that has MIDI
// ports but no audio controls, whose ports open in their own time and which says when they change.

#include "Log.h"
#include "MidiStreamParser.h"
#include "StandaloneDevices.h"

#include <nlohmann/json.hpp>

#include <chrono>
#include <cstdint>
#include <initializer_list>
#include <iostream>
#include <map>
#include <string>
#include <thread>
#include <vector>

namespace
{
std::vector<std::string> gLog;
}

namespace nanoq
{
void Log(const std::string& line)
{
    gLog.push_back(line);
}
} // namespace nanoq

namespace
{
using nanoq::DeviceSnapshot;
using nanoq::MidiMessage;
using nanoq::MidiStreamParser;

int gFailures = 0;

void Expect(bool passed, const std::string& what)
{
    if (!passed)
    {
        std::cerr << "[MidiDeviceTests] " << what << std::endl;
        ++gFailures;
    }
}

/// What the parser makes of `bytes`, as "status data1 data2" in decimal.
std::string Parsed(MidiStreamParser& parser, std::initializer_list<std::uint8_t> bytes)
{
    std::string out;
    const std::vector<std::uint8_t> buffer(bytes);
    parser.Parse(buffer, [&](const MidiMessage& m) {
        out += (out.empty() ? "" : ", ") + std::to_string(m.status) + " " + std::to_string(m.data1) + " " +
               std::to_string(m.data2);
    });
    return out;
}

void ParsesWholeMessages()
{
    MidiStreamParser p;
    Expect(Parsed(p, {0xB0, 64, 127, 0xC1, 5}) == "176 64 127, 193 5 0", "two messages in one buffer");
    Expect(Parsed(p, {0xD0, 9}) == "208 9 0", "channel pressure has one data byte");
    Expect(Parsed(p, {0xE0, 0, 64}) == "224 0 64", "pitch bend has two");
}

void ParsesAcrossBuffers()
{
    MidiStreamParser p;
    Expect(Parsed(p, {0xB0}).empty(), "a status byte alone is nothing yet");
    Expect(Parsed(p, {11}).empty(), "nor with one data byte");
    Expect(Parsed(p, {100}) == "176 11 100", "the last byte completes it");
}

void KeepsRunningStatus()
{
    MidiStreamParser p;
    Expect(Parsed(p, {0xB0, 1, 10, 1, 11, 1, 12}) == "176 1 10, 176 1 11, 176 1 12", "one status for three");
    Expect(Parsed(p, {0xC0, 1, 2}) == "192 1 0, 192 2 0", "and for one-byte messages");
}

void IgnoresSystemMessages()
{
    MidiStreamParser p;
    Expect(Parsed(p, {0xB0, 0xF8, 7, 0xFE, 99}) == "176 7 99", "clock inside a message leaves it whole");
    Expect(Parsed(p, {0xF0, 0x7D, 1, 2, 3, 0xF7, 0xC0, 4}) == "192 4 0", "a SysEx is passed over");
    Expect(Parsed(p, {0xF0, 1, 2}).empty() && Parsed(p, {3, 0xF7}).empty(), "one split in two as well");
    Expect(Parsed(p, {0xB0, 1, 2, 0xF1, 5, 6}) == "176 1 2", "a system message ends running status");
}

void DropsWhatItCannotPlace()
{
    MidiStreamParser p;
    Expect(Parsed(p, {12, 34}).empty(), "data with no status, as when a port opens mid-message");
    Expect(Parsed(p, {0x90, 60, 0xB0, 1, 2}) == "176 1 2", "a message cut short by the next");
}

/// Android's: MIDI ports, no audio controls.
class MidiOnlyBackend final : public nanoq::DeviceBackend
{
  public:
    DeviceSnapshot ports;
    bool changed = false;
    bool outputReady = false; // the port has finished opening
    std::string output;
    std::map<std::string, bool> enabled;
    std::map<std::string, std::string> settings;
    std::vector<std::vector<std::uint8_t>> sent;

    bool ControlsAudio() const override
    {
        return false;
    }

    bool TakeDevicesChanged() override
    {
        return std::exchange(changed, false);
    }

    DeviceSnapshot Snapshot(bool) override
    {
        auto s = ports;

        for (const auto& name : s.midiInputs)
        {
            s.midiEnabled.push_back(!enabled.contains(name) || enabled[name]);
        }

        return s;
    }

    std::string SetMidiInput(const std::string& name, bool on) override
    {
        enabled[name] = on;
        return {};
    }

    std::string SetMidiOutput(const std::string& name) override
    {
        output = name;
        return {};
    }

    bool MidiOutputOpen() const override
    {
        return outputReady && !output.empty();
    }

    void SendMidiOutput(std::span<const std::uint8_t> message) override
    {
        sent.emplace_back(message.begin(), message.end());
    }

    std::string ReadSetting(const std::string& key) override
    {
        return settings[key];
    }

    void WriteSetting(const std::string& key, const std::string& value) override
    {
        settings[key] = value;
    }

    std::string SetApi(const std::string&) override
    {
        return {};
    }

    std::string SetDevice(bool, const std::string&) override
    {
        return {};
    }

    std::string SetLinkedDevice(const std::string&) override
    {
        return {};
    }

    std::string SetSampleRate(int) override
    {
        return {};
    }

    std::string SetBufferSize(int) override
    {
        return {};
    }

    std::string Restart() override
    {
        return {};
    }

    int StreamLatencySamples() override
    {
        return 0;
    }

    int Dropouts() override
    {
        return -1;
    }
};

bool Logged(const std::string& text)
{
    for (const auto& line : gLog)
    {
        if (line.find(text) != std::string::npos)
        {
            return true;
        }
    }

    return false;
}

void MidiOnlyDevices()
{
    MidiOnlyBackend backend;
    backend.ports.midiInputs = {"Pedal"};
    backend.ports.midiOutputs = {"Pedal"};
    nanoq::RegisterDeviceBackend(&backend);

    std::vector<nlohmann::json> messages;
    nanoq::StandaloneDevices devices([&](const std::string& json) { messages.push_back(nlohmann::json::parse(json)); });

    Expect(devices.SupportsMidi(), "there are MIDI devices to choose");
    Expect(!devices.Supported(), "and no audio devices");

    devices.Pump();
    Expect(messages.empty(), "nothing is said unasked");

    devices.Queue(R"({"type":"audioDevice","action":"getState"})");
    devices.Pump();
    Expect(messages.size() == 1 && messages[0]["state"]["midiInputs"][0]["name"] == "Pedal" &&
               messages[0]["state"]["midiInputs"][0]["enabled"] == true,
           "the ports are listed, and on");

    devices.Queue(R"({"type":"audioDevice","action":"setMidiInputEnabled","identifier":"Pedal","enabled":false})");
    devices.Pump();
    Expect(messages.size() == 2 && messages[1]["state"]["midiInputs"][0]["enabled"] == false, "one can be turned off");

    backend.ports.midiInputs.push_back("Keys");
    backend.changed = true;
    devices.Pump();
    Expect(messages.size() == 3 && messages[2]["state"]["midiInputs"].size() == 2, "a port plugged in is told of");
    devices.Pump();
    Expect(messages.size() == 3, "once");

    // An output that takes a while to open: no error, nothing sent until it has, then it is used.
    devices.Queue(R"({"type":"audioDevice","action":"setMidiOutput","identifier":"Pedal"})");
    devices.Pump();
    Expect(messages.back()["error"] == "" && messages.back()["state"]["midiOutput"] == "Pedal",
           "an output on its way is chosen, with no error");
    const std::vector<std::uint8_t> programChange{0xC0, 3};
    devices.QueueMidiOutput(programChange);
    devices.Pump();
    Expect(backend.sent.empty(), "nothing goes to it before it is open");
    Expect(!Logged("MIDI output open"), "and the log does not say it is");

    backend.outputReady = true;
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(10);

    while (!Logged("MIDI output open") && std::chrono::steady_clock::now() < deadline)
    {
        std::this_thread::sleep_for(std::chrono::milliseconds(20));
        devices.Pump();
    }

    devices.QueueMidiOutput(programChange);
    devices.Pump();
    Expect(backend.sent.size() == 1 && backend.sent[0] == programChange, "once it is, messages reach it");

    nanoq::RegisterDeviceBackend(nullptr);
    Expect(!nanoq::StandaloneDevices([](const std::string&) {}).SupportsMidi(), "a plugin has none of its own");
}
} // namespace

int main()
{
    ParsesWholeMessages();
    ParsesAcrossBuffers();
    KeepsRunningStatus();
    IgnoresSystemMessages();
    DropsWhatItCannotPlace();
    MidiOnlyDevices();

    if (gFailures != 0)
    {
        std::cerr << gFailures << " MIDI device test(s) failed" << std::endl;
        return 1;
    }

    std::cout << "MIDI device tests passed" << std::endl;
    return 0;
}
