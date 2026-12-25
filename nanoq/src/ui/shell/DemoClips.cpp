// Demo audio: the clips the footer offers, and the chooser that plays and renders them.

#include "ui/shell/Shell.h"

#include "ui/shell/FrameParts.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cstdio>

namespace nanoq::ui
{
using namespace frame;

std::vector<const std::vector<guitarfx::uiclient::DemoClip>*> Shell::DemoClipLists() const
{
    // The built-in clips, and the favourite riffs unless the riff library is switched off.
    if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::RiffLibrary))
    {
        return {&mState.demo.clips, &mState.demo.riffClips};
    }

    return {&mState.demo.clips};
}

const guitarfx::uiclient::DemoClip* Shell::SelectedDemoClip() const
{
    const auto selected = mState.appSettings.value(kDemoClipSetting, std::string{});

    for (const auto* list : DemoClipLists())
    {
        for (const auto& clip : *list)
        {
            if (clip.id == selected)
            {
                return &clip;
            }
        }
    }

    return mState.demo.clips.empty() ? nullptr : &mState.demo.clips.front();
}

void Shell::OpenDemoClips()
{
    const auto* current = SelectedDemoClip();
    std::vector<MenuItem> items;

    for (const auto* list : DemoClipLists())
    {
        if (list == &mState.demo.riffClips && !list->empty())
        {
            items.push_back({Tr("common.favouriteRiffs"), false, true, {}});
        }

        for (const auto& clip : *list)
        {
            items.push_back({clip.title, current != nullptr && current->id == clip.id, false,
                             [this, id = clip.id] { mSession.Commands().SetSetting(kDemoClipSetting, id); }});
        }
    }

    // The full footer renders from its own more button (OpenDemoActions); the compact one has no
    // room for it, so its chooser renders.
    if (current != nullptr && !mWide)
    {
        items.push_back({Tr("app.render"), false, true, {}});
        items.push_back({Tr("common.renderWav"), false, false, [this] {
                             const auto* c = SelectedDemoClip();
                             const int rate =
                                 static_cast<int>(NumberSetting(mState.appSettings, kDemoRenderRateSetting, 0.0));

                             if (c == nullptr)
                             {
                                 return;
                             }

                             if (c->takeId.empty())
                             {
                                 mSession.Commands().RenderDemoClip(c->id, rate);
                             }
                             else
                             {
                                 mSession.Commands().RenderRiffTake(c->takeId, rate);
                             }
                         }});
    }

    if (guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::RiffLibrary))
    {
        items.push_back({Tr("app.riffs"), false, true, {}});
        items.push_back({Tr("app.riffLibrary"), false, false, [this] { OpenRiffLibrary(); }});
    }

    OpenMenu(Tr("common.demoAudio"), std::move(items));
}

void Shell::OpenDemoActions(el::rect anchor)
{
    // The web UI's demo actions menu: repeat, the render's sample rate ("Device rate" renders at
    // the engine's) and Render WAV, which renders the chosen clip through the
    // preset.

    const int chosen = static_cast<int>(NumberSetting(mState.appSettings, kDemoRenderRateSetting, 0.0));
    std::vector<MenuItem> items{
        {Tr("common.repeat"), mDemoRepeat, false, [this] { SetDemoRepeat(!mDemoRepeat); }},
        {Tr("common.rate"), false, true, {}},
    };
    items.front().tooltip = Tr("common.repeatDemoAudio");

    for (const auto& r : guitarfx::uiclient::shared::kRenderSampleRates)
    {
        items.push_back({TrText(r.label), r.value == chosen, false,
                         [this, rate = r.value] { mSession.Commands().SetSetting(kDemoRenderRateSetting, rate); }});
    }

    items.push_back({Tr("app.render"), false, true, {}});
    MenuItem render{Tr("common.renderWav"), false, false, [this, chosen] {
                        const auto* c = SelectedDemoClip();

                        if (c == nullptr)
                        {
                            return;
                        }

                        if (c->takeId.empty())
                        {
                            mSession.Commands().RenderDemoClip(c->id, chosen);
                        }
                        else
                        {
                            mSession.Commands().RenderRiffTake(c->takeId, chosen);
                        }
                    }};
    render.subtitle = Tr("app.throughTheCurrentPreset");
    items.push_back(std::move(render));
    OpenDropdown(anchor, std::move(items), 200.0f, true);
}
} // namespace nanoq::ui
