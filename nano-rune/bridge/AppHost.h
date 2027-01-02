#pragma once

// The app around the bridge, where there is one: on a phone or tablet it plays the engine through the
// audio device (nano-rune/android/native, nano-rune/ios/native), and SSG_RUNE_APP_AUDIO is defined.

#include "IPluginHost.h"

#if defined(__APPLE__)
#include <TargetConditionals.h>
#endif

#if defined(__ANDROID__)
#include "AndroidHost.h"
#define SSG_RUNE_APP_AUDIO 1
using PluginHostBase = soundshed::rune_bridge::android::PluginHost;
namespace app_audio = soundshed::rune_bridge::android;
#else
#if defined(__APPLE__) && TARGET_OS_IPHONE
#include "IosHost.h"
#define SSG_RUNE_APP_AUDIO 1
namespace app_audio = soundshed::rune_bridge::ios;
#endif
using PluginHostBase = guitarfx::IPluginHost;
#endif
