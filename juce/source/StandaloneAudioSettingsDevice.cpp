// The audio-device half of StandaloneAudioSettings: the input and output devices the user
// chose, and putting them back when they reappear (see the class comment). The rest of the
// class is in StandaloneAudioSettings.cpp.
#include "StandaloneAudioSettings.h"

// Same include order as StandaloneAudioSettings.cpp: the standalone window header expects
// the audio and GUI modules to be visible before it.
#include <juce_audio_devices/juce_audio_devices.h>
#include <juce_audio_processors/juce_audio_processors.h>
#include <juce_audio_utils/juce_audio_utils.h>
#include <juce_audio_plugin_client/Standalone/juce_StandaloneFilterWindow.h>
#include <juce_gui_basics/juce_gui_basics.h>

namespace
{
// The setup the user chose, in the DEVICESETUP form JUCE saves its own in, kept apart
// from JUCE's "audioSetup", which holds the fallback devices once the chosen ones went
// away during a session.
constexpr auto kAudioDeviceKey = "soundshedAudioDevice";
constexpr auto kJuceAudioSetupKey = "audioSetup";

using Setup = juce::AudioDeviceManager::AudioDeviceSetup;

std::unique_ptr<juce::XmlElement> setupToXml(const juce::String& deviceType, const Setup& setup)
{
    auto xml = std::make_unique<juce::XmlElement>("DEVICESETUP");
    xml->setAttribute("deviceType", deviceType);
    xml->setAttribute("audioInputDeviceName", setup.inputDeviceName);
    xml->setAttribute("audioOutputDeviceName", setup.outputDeviceName);

    if (setup.sampleRate > 0.0)
    {
        xml->setAttribute("audioDeviceRate", setup.sampleRate);
    }

    if (setup.bufferSize > 0)
    {
        xml->setAttribute("audioDeviceBufferSize", setup.bufferSize);
    }

    if (!setup.useDefaultInputChannels)
    {
        xml->setAttribute("audioDeviceInChans", setup.inputChannels.toString(2));
    }

    if (!setup.useDefaultOutputChannels)
    {
        xml->setAttribute("audioDeviceOutChans", setup.outputChannels.toString(2));
    }

    return xml;
}

// Read as AudioDeviceManager::initialiseFromXML reads it. False for one that names no device.
bool setupFromXml(const juce::XmlElement& xml, juce::String& deviceType, Setup& setup)
{
    if (!xml.hasTagName("DEVICESETUP"))
    {
        return false;
    }

    deviceType = xml.getStringAttribute("deviceType");

    if (const auto both = xml.getStringAttribute("audioDeviceName"); both.isNotEmpty())
    {
        setup.inputDeviceName = both;
        setup.outputDeviceName = both;
    }
    else
    {
        setup.inputDeviceName = xml.getStringAttribute("audioInputDeviceName");
        setup.outputDeviceName = xml.getStringAttribute("audioOutputDeviceName");
    }

    setup.sampleRate = xml.getDoubleAttribute("audioDeviceRate", 0.0);
    setup.bufferSize = xml.getIntAttribute("audioDeviceBufferSize", 0);

    setup.useDefaultInputChannels = !xml.hasAttribute("audioDeviceInChans");
    setup.useDefaultOutputChannels = !xml.hasAttribute("audioDeviceOutChans");
    setup.inputChannels.parseString(xml.getStringAttribute("audioDeviceInChans", "11"), 2);
    setup.outputChannels.parseString(xml.getStringAttribute("audioDeviceOutChans", "11"), 2);

    return deviceType.isNotEmpty() && (setup.inputDeviceName.isNotEmpty() || setup.outputDeviceName.isNotEmpty());
}

bool sameDeviceName(const juce::String& a, const juce::String& b)
{
    return a.trim().equalsIgnoreCase(b.trim());
}

// The name as the driver lists it now, matched as the device manager matches a saved
// one; empty if it is not listed. The driver opens a device only by its listed name.
juce::String listedName(juce::AudioIODeviceType& type, bool isInput, const juce::String& name)
{
    if (name.isEmpty())
    {
        return {};
    }

    for (const auto& listed : type.getDeviceNames(isInput))
    {
        if (sameDeviceName(listed, name))
        {
            return listed;
        }
    }

    return {};
}
} // namespace

//==============================================================================
void StandaloneAudioSettings::loadWantedAudioDevice()
{
    auto* settings = mHolder.settings.get();

    if (settings == nullptr)
    {
        return;
    }

    auto xml = settings->getXmlValue(kAudioDeviceKey);
    const bool firstRun = xml == nullptr;

    // The first run with this in place: start from JUCE's saved setup, which is what the
    // user last chose unless the app was quit while that device was away.
    if (firstRun)
    {
        xml = settings->getXmlValue(kJuceAudioSetupKey);
    }

    if (xml == nullptr || !setupFromXml(*xml, mWantedDeviceType, mWantedAudioSetup))
    {
        return;
    }

    mHasWantedAudioDevice = true;

    if (firstRun)
    {
        settings->setValue(kAudioDeviceKey, setupToXml(mWantedDeviceType, mWantedAudioSetup).get());
    }
}

void StandaloneAudioSettings::rememberWantedAudioDevice(bool chooseInput, bool chooseOutput)
{
    if (!mManageAudioDevice)
    {
        return;
    }

    const auto deviceType = mDeviceManager.getCurrentAudioDeviceType();
    const auto setup = mDeviceManager.getAudioDeviceSetup();

    // Nothing to keep from a choice made under another driver type.
    if (!mHasWantedAudioDevice || deviceType != mWantedDeviceType)
    {
        chooseInput = true;
        chooseOutput = true;
    }

    auto& wanted = mWantedAudioSetup;

    // A side chosen now takes the open device; the other keeps its choice, which may be
    // a device that is away while a fallback stands in for it. Either side's channels
    // follow the open ones only while its chosen device is the one open, so a change
    // made on a fallback device does not replace the choice.
    if (chooseInput || sameDeviceName(setup.inputDeviceName, wanted.inputDeviceName))
    {
        wanted.inputDeviceName = setup.inputDeviceName;
        wanted.useDefaultInputChannels = setup.useDefaultInputChannels;
        wanted.inputChannels = setup.inputChannels;
    }

    if (chooseOutput || sameDeviceName(setup.outputDeviceName, wanted.outputDeviceName))
    {
        wanted.outputDeviceName = setup.outputDeviceName;
        wanted.useDefaultOutputChannels = setup.useDefaultOutputChannels;
        wanted.outputChannels = setup.outputChannels;
    }

    if (wanted.inputDeviceName == setup.inputDeviceName && wanted.outputDeviceName == setup.outputDeviceName)
    {
        wanted.sampleRate = setup.sampleRate;
        wanted.bufferSize = setup.bufferSize;
    }

    mWantedDeviceType = deviceType;
    mHasWantedAudioDevice = true;

    // A side chosen now is open, so listed: only a later disappearance and return reopens it.
    mWantedPresenceKnown = true;

    if (chooseInput)
    {
        mWantedInputListed = setup.inputDeviceName.isNotEmpty();
    }

    if (chooseOutput)
    {
        mWantedOutputListed = setup.outputDeviceName.isNotEmpty();
    }

    if (auto* settings = mHolder.settings.get())
    {
        settings->setValue(kAudioDeviceKey, setupToXml(mWantedDeviceType, wanted).get());
    }
}

void StandaloneAudioSettings::reconcileAudioDevice()
{
    if (!mManageAudioDevice || !mHasWantedAudioDevice)
    {
        return;
    }

    // Only within the driver type the user chose. The device manager falls back within
    // the current type, and another type's device list is not kept up to date while it
    // is not the current one.
    auto* type = mDeviceManager.getCurrentDeviceTypeObject();

    if (type == nullptr || type->getTypeName() != mWantedDeviceType)
    {
        return;
    }

    const auto& wanted = mWantedAudioSetup;
    const auto current = mDeviceManager.getAudioDeviceSetup();
    const auto input = listedName(*type, true, wanted.inputDeviceName);
    const auto output = listedName(*type, false, wanted.outputDeviceName);

    // A side comes back when its device was not listed last time and is now. The first
    // look, at startup, has no last time: there it is a device listed but not open.
    const bool firstLook = !mWantedPresenceKnown;
    const bool inputBack =
        input.isNotEmpty() &&
        (firstLook ? !sameDeviceName(current.inputDeviceName, input) : !mWantedInputListed);
    const bool outputBack =
        output.isNotEmpty() &&
        (firstLook ? !sameDeviceName(current.outputDeviceName, output) : !mWantedOutputListed);

    mWantedPresenceKnown = true;
    mWantedInputListed = input.isNotEmpty();
    mWantedOutputListed = output.isNotEmpty();

    if (!inputBack && !outputBack)
    {
        return;
    }

    // Each side that came back, so the guitar input returns even while the chosen
    // output is still away. A driver that opens both sides as one device lists them
    // under one name, and both come back together.
    const bool linked = !type->hasSeparateInputsAndOutputs();
    auto target = current;

    if (inputBack || (linked && input.isNotEmpty()))
    {
        target.inputDeviceName = input;
        target.useDefaultInputChannels = wanted.useDefaultInputChannels;
        target.inputChannels = wanted.inputChannels;
    }

    if (outputBack || (linked && output.isNotEmpty()))
    {
        target.outputDeviceName = output;
        target.useDefaultOutputChannels = wanted.useDefaultOutputChannels;
        target.outputChannels = wanted.outputChannels;
    }

    // The rate and buffer size belong to the chosen pair; with one side still on a
    // fallback device, the open ones are kept.
    if (target.inputDeviceName == input && target.outputDeviceName == output)
    {
        target.sampleRate = wanted.sampleRate;
        target.bufferSize = wanted.bufferSize;
    }

    juce::Logger::writeToLog("[audio] reopening the chosen audio device: " + target.inputDeviceName + " / " +
                             target.outputDeviceName);

    // Closed first. A side can already be named in the open setup, opened while its
    // device was away (macOS names a combined device after its output, so losing only
    // the input does not count as the device going away), and the device manager does
    // not reopen a setup it believes is open.
    mDeviceManager.closeAudioDevice();

    if (const auto error = mDeviceManager.setAudioDeviceSetup(target, true); error.isNotEmpty())
    {
        // Not tried again until the device goes away and returns, so a device that is
        // listed but will not open cannot start a loop of change messages.
        juce::Logger::writeToLog("[audio] reopening the chosen audio device failed: " + error);

        if (const auto fallbackError = mDeviceManager.setAudioDeviceSetup(current, false); fallbackError.isNotEmpty())
        {
            juce::Logger::writeToLog("[audio] reopening the previous audio device failed: " + fallbackError);
        }

        return;
    }

    saveDeviceSetup();
}
