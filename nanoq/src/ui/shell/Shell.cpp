#include "ui/shell/Shell.h"
#include "config/AppConfig.generated.h"

#include "WindowChrome.h"
#include "dsp/EffectGuids.h"
#include "ui/debug/DrawProbe.h"
#include "ui/input/SystemPreferences.h"
#include "ui/library/ModelsIrsPage.h"
#include "ui/widgets/ControlSkin.h"
#include "ui/widgets/LongPress.h"
#include "ui/widgets/Scaled.h"
#include "ui/widgets/Tooltip.h"
#include "ui/widgets/TouchHold.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/VisualizerBackground.h"
#include "uiclient/NodeLabels.h"
#include "ui/UiText.h"

#include <algorithm>
#include <cstdio>

namespace nanoq::ui
{
using guitarfx::uiclient::Topic;

Shell::Shell(UiSession& session)
    : mSession(session), mState(session.Client().MutableState()), mTheme(session.GetTheme()),
      mIcons(session.Link().AssetRoot() / "ui" / "images" / "icons"), mImages(session.Link().AssetRoot() / "ui"),
      mRemoteImages([] {
          std::error_code ec;
          const auto temp = std::filesystem::temp_directory_path(ec);
          return (ec ? std::filesystem::path(".") : temp) / "soundshed-nanoq-images";
      }()),
      mLayoutImages(std::make_unique<LayoutImages>(
          [&link = session.Link()](const std::string& imageId) { return link.ResolveLayoutImageFile(imageId); }))
{
    // The effect icons, colours and artwork: one table for every UI (core/ui/data/effect-presentation.json).
    mPresentation = guitarfx::uiclient::EffectPresentation::Load(session.Link().AssetRoot() / "ui" / "data" /
                                                                 "effect-presentation.json");
    // A large layout picture's smaller copies, chosen by the device pixels it covers.
    mLayoutImages->UseRenditions(
        [&link = session.Link()](const std::string& imageId, int edge) {
            return link.ResolveLayoutRenditionFile(imageId, edge);
        },
        [this](const std::string& imageId) -> const guitarfx::uiclient::LayoutImageRef* {
            const auto it = mState.layouts.images.find(imageId);
            return it != mState.layouts.images.end() ? &it->second : nullptr;
        },
        [this] { return nanoq::WebView::PixelScale(static_cast<void*>(mSession.View().host())); });
    mTheme.UseImages(&mImages); // a theme's knob picture
    ApplyElementsTheme();
    BuildRoot();
    Subscribe();

    // The tone service's news (a picture arrived, a download moved on): the Tones page's cards
    // read it as they draw, so a redraw shows it. Its messages show as toasts.
    mToneListener = mSession.Tones().AddListener([this] {
        if (mPage == Page::Tones || mPage == Page::Settings)
        {
            Mark(kPage); // rebuilt only if a card's state changed (TonesPageSignature)
            mSession.View().refresh();
        }
    });
    mSession.onToast = [this](const std::string& title, const std::string& detail, bool isError) {
        ShowToast(title, detail, isError);
    };
    mSession.onNeedTone3000Key = [this](std::function<void()> proceed, std::function<void()> cancel) {
        OpenTone3000KeyDialog(true, std::move(proceed), std::move(cancel));
    };
    // A preset or project whose Tone3000 models have left the library (ToneService's
    // CheckMissingModels, the web UI's offerMissingPresetResources).
    mSession.onOfferMissingModels = [this](const std::string& title, const std::string& question,
                                           std::function<void()> download) {
        OpenAside([this, title, question, download = std::move(download)] {
            OpenConfirm(title, question, Tr("common.download"), download, Tr("common.notNow"), {}, true);
        });
    };

    mSession.Client().onConfirmAppClose = [this] { ConfirmAppClose(); };

    // The Practice Tool's session lives as long as the window: its track plays on while other
    // pages are shown (JamPage.cpp).
    mPractice = std::make_unique<guitarfx::uiclient::PracticeTool>(mSession.Client(), mSession.Commands());
    mPractice->onChanged = [this] {
        if (mPage == Page::Jam)
        {
            Mark(kPage); // rebuilt only if what it lists changed (JamPageSignature)
        }
    };
    mPractice->onNotice = [this](const std::string& title, const std::string& detail) {
        ShowToast(title, detail, false);
    };
}

Shell::~Shell()
{
    *mAlive = false;
    LongPress::Reset();
    TouchHold::Reset();
    ClearRepaints(mSession.View());
    mTheme.UseImages(nullptr);

    if (mKeyboard)
    {
        mKeyboard->Detach();
    }

    mAccess.reset(); // before the view's window goes: it unhooks from it
    mSession.Tones().RemoveListener(mToneListener);
    mSession.onToast = nullptr;
    mSession.onNeedTone3000Key = nullptr;
    mSession.onOfferMissingModels = nullptr;
    mSession.Client().onConfirmAppClose = nullptr;

    // A dialog still open goes with the window, and so must what it asked of the engine: the
    // tuner left on with the window closed kept the output muted, with nothing left to turn it
    // off. The session, and so the engine, is still there (NanoQPresenter::on_detach).
    mInstrumentSubs.clear();
    mLooperLayerSubs.clear();

    if (mPage == Page::Tuner && mTunerOpen)
    {
        StopTuner();
    }

    if (auto closed = std::move(mOnOverlayClosed))
    {
        closed();
    }

    while (!mUnderOverlays.empty())
    {
        const auto under = std::move(mUnderOverlays.back());
        mUnderOverlays.pop_back();

        if (under.onClosed)
        {
            under.onClosed();
        }
    }

    CloseFilePicker({}); // the engine is told it was cancelled
    mSubscriptions.clear();
}

void Shell::Subscribe()
{
    auto& client = mSession.Client();
    auto on = [this, &client](Topic topic, unsigned bits) {
        mSubscriptions.push_back(client.Subscribe(topic, [this, bits] { Mark(bits); }));
    };

    // A settings change is patched in place; a new theme is noticed in Rebuild and redraws everything.
    // Settings include the feature switches, which show or hide the Tones tab.
    on(Topic::Session, kTransport | kValues | kRail);
    on(Topic::ActivePreset, kTopBar | kScenes | kChain | kPage | kValues);
    on(Topic::PresetLibrary, kTopBar | kPage);
    // Choosing a setlist moves only the cursor (nothing loads), so no other topic redraws the
    // pads for it.
    on(Topic::Setlists, kPage);
    on(Topic::Catalog, kChain | kPage);
    // Models & IRs refills its own regions (ModelsIrsPage.h): a rebuild would take the search
    // box's focus and the list's scroll (and every row asks whether it is in use, each answer a
    // Resources change).
    const auto onModelsIrs = [this] {
        return mModelsIrs && mPage == Page::Tones && mTonesSection == TonesSection::ModelsIrs;
    };
    mSubscriptions.push_back(client.Subscribe(Topic::Resources, [this, onModelsIrs] {
        Mark(kChain);
        // A file starred before it was in the library is starred once its entry is there.
        ResolvePendingResourceStars();

        if (onModelsIrs())
        {
            mModelsIrs->LibraryChanged();
            RefillCollection();
        }
        else if (mPage != Page::Settings)
        {
            Mark(kPage);
        }
    }));
    // An audition is of one node of one preset: it is over, saying nothing, once either has gone.
    // The rows say which models and IRs are in the chain (In use): they are made again when
    // those change.
    mSubscriptions.push_back(client.Subscribe(Topic::ActivePreset, [this, onModelsIrs] {
        (void)LiveAudition();

        if (const auto stamp = ChainResourceStamp(); stamp != mChainResourceStamp)
        {
            mChainResourceStamp = stamp;

            if (onModelsIrs())
            {
                mModelsIrs->ChainChanged();
            }
        }
    }));
    // The saved filters, the stars and the saved folders are settings: the page follows them
    // when one changes, here or in the web UI, and only then.
    mSubscriptions.push_back(client.Subscribe(Topic::Session, [this, onModelsIrs] {
        std::size_t stamp = 0;

        for (const char* key :
             {guitarfx::uiclient::library_manager::kSavedFiltersSetting, guitarfx::settings::kResourcesFavorites,
              guitarfx::settings::kResourcesFolderBrowserRoots, guitarfx::settings::kResourcesLibraryGroupPacks})
        {
            const auto it = mState.appSettings.find(key);
            stamp = stamp * 31 + (it == mState.appSettings.end() ? 0 : std::hash<std::string>{}(it->dump()));
        }

        if (stamp == mSavedFiltersStamp)
        {
            return;
        }

        mSavedFiltersStamp = stamp;

        if (onModelsIrs())
        {
            mModelsIrs->SettingsChanged();
        }
    }));
    mSubscriptions.push_back(client.Subscribe(Topic::ResourceFolders, [this, onModelsIrs] {
        if (onModelsIrs())
        {
            mModelsIrs->FoldersChanged();
        }
    }));
    on(Topic::Tones, kPage);
    on(Topic::GlobalChain, kTransport);

    // The global Pickup Match's tab, and off while its feature is (PickupMatchTab.cpp).
    for (const auto topic : {Topic::Session, Topic::GlobalChain, Topic::Catalog})
    {
        mSubscriptions.push_back(client.Subscribe(topic, [this] { SyncPickupMatch(); }));
    }

    on(Topic::Mixer, kTransport | kScenes | kChain);
    on(Topic::Demo, kTransport);
    // The Scale Guide's Play button turns to Stop and back (ScaleGuideSignature), and the Riff
    // Library's Play too (RiffSectionSignature).
    mSubscriptions.push_back(client.Subscribe(Topic::Demo, [this] {
        if (mPage == Page::Jam)
        {
            Mark(kPage);
        }
    }));

    // An imported take, once the engine has made it the pending one: Import riff opens on it.
    mSubscriptions.push_back(client.Subscribe(Topic::Riffs, [this] {
        const auto& capture = mState.riffs.capture;

        if (mRiffImportWaiting && capture.serial != mRiffImportSerial &&
            capture.phase == guitarfx::uiclient::RiffCapture::Phase::Complete && capture.source == "import")
        {
            mRiffImportWaiting = false;
            mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
                if (alive.lock())
                {
                    OpenRiffCapture(false, true);
                }
            });
        }
    }));

    // The footer's Rec shows whether Auto Record is on, and New Riff opens on a take it kept.
    mSubscriptions.push_back(client.Subscribe(Topic::AutoRecord, [this] { SyncAutoRecord(); }));
    mSubscriptions.push_back(client.Subscribe(Topic::Riffs, [this] { OpenKeptAutoRecord(); }));

    // The Riff Library section lists the riffs, and Loop while the looper can take one.
    // General Settings shows the Riff Library storage path, so sync it when Topic::Riffs lands.
    for (const auto topic : {Topic::Riffs, Topic::Looper})
    {
        mSubscriptions.push_back(client.Subscribe(topic, [this, topic] {
            if (mPage == Page::Jam && mJamSection == JamSection::Riffs)
            {
                Mark(kPage); // rebuilt only if what it lists changed (JamPageSignature)
            }
            else if (topic == Topic::Riffs && mPage == Page::Settings && mSettingsSection == SettingsSection::General &&
                     mRiffPathBox && mRiffPathShown != mState.riffs.path && !mRiffPathBox->is_focus())
            {
                mRiffPathShown = mState.riffs.path;
                mRiffPathBox->set_text(mRiffPathShown);
                mSession.Repaint(*mRiffPathField);
            }
        }));
    }

    // The layout library and its pictures, and the setting that picks a layout per effect: the
    // effect page is rebuilt only when what it shows changes (EffectPageSignature).
    mSubscriptions.push_back(client.Subscribe(Topic::EffectLayouts, [this] {
        mLayoutImages->Clear();
        Mark(kChain); // a card's avatar is its layout's picture (ChainSignature)

        if (PlayShown())
        {
            Mark(kPage);
        }

        RefillCollection();
    }));
    mSubscriptions.push_back(client.Subscribe(Topic::Session, [this] {
        // The most the chain and the scenes grow is a setting; rebuilt only if it changed their size.
        Mark(kChain | kScenes);

        if (PlayShown())
        {
            Mark(kPage);
        }
        // Settings is patched in place, but a picture chosen or removed for the effect panel
        // adds or takes away its preview.
        else if (mPage == Page::Settings &&
                 guitarfx::uiclient::visualizer_background::Url(mState.appSettings).value_or(std::string()) !=
                     mSettingsPanelBackground)
        {
            Mark(kPage);
        }
    }));
    // The looper strip over the footer, and the footer's Loop button (LooperStrip.cpp).
    mSubscriptions.push_back(client.Subscribe(Topic::Looper, [this] { SyncLooper(); }));
    mSubscriptions.push_back(client.Subscribe(Topic::Session, [this] { SyncLooper(); }));
    // The live sections' feeds (the spatial panner, the analyzer).
    mSubscriptions.push_back(client.Subscribe(Topic::Analysis, [this] {
        if (!mSpatialPanner.expired() || !mAnalyzerPanel.expired())
        {
            SyncLiveSection();
        }

        // A gate's Learn that finished sets its threshold now, editor open or not.
        if (!mGateLearnPending.empty())
        {
            ApplyFinishedGateLearns();
        }
    }));

    // MIDI and key learns, the slots and the MIDI Log (Automation.cpp).
    mSubscriptions.push_back(client.Subscribe(Topic::Automation, [this] { SyncAutomation(); }));
    mSubscriptions.push_back(client.Subscribe(Topic::Session, [this] {
        if (mMidiDialogOpen)
        {
            SyncAutomation();
        }
    }));

    // Tuner opened or closed from the engine (e.g. a MIDI footswitch).
    mSubscriptions.push_back(client.Subscribe(Topic::Tuner, [this] {
        if (mState.tuner.active && !mTunerOpen)
        {
            OpenTuner(false);
        }
        else if (!mState.tuner.active && mTunerOpen)
        {
            CloseTuner();
        }
    }));

    // Every change the engine reports to the preset may be an edit for the chain's history.
    mSubscriptions.push_back(client.Subscribe(Topic::ActivePreset, [this] {
        if (!mLoadingPresetId.empty())
        {
            mLoadingPresetId.clear();
            Mark(kPage);
        }

        NoteChainEdit();
        Mark(kTopBar);
    }));
}

void Shell::BuildRoot()
{
    mRailSlot = MakeSlot();
    mTopSlot = MakeSlot();
    mDeviceNoticeSlot = MakeSlot();
    mSceneSlot = MakeSlot();
    mChainSlot = MakeSlot();
    mPageSlot = MakeSlot();
    mDropStripSlot = MakeSlot();
    Fill(*mDropStripSlot, std::make_shared<NoHit>());
    mTransportSlot = MakeSlot();
    mLooperSlot = MakeSlot();
    Fill(*mLooperSlot, FixedHeight(0, std::make_shared<el::element>()));
    mEffectSlot = MakeSlot();

    // The frame (BuildFrame) holds the regions as the layout in force places them; it is
    // swapped when the window crosses the compact breakpoint. The background is its own slot
    // because a theme change repaints it.
    mBgSlot = MakeSlot();
    Fill(*mBgSlot, el::share(el::box(mTheme.Background())));
    mPreviewBarSlot = MakeSlot();
    Fill(*mPreviewBarSlot, std::make_shared<NoHit>());
    mJamBarSlot = MakeSlot();
    Fill(*mJamBarSlot, std::make_shared<NoHit>());
    mFrameSlot = MakeSlot();
    mWide = WantsWide();
    mSplit = !mWide && WantsSplit();
    mStack = !mWide && WantsStack();
    mTouch = TouchSizes();
    metrics::gTouchSizes = mTouch;
    Fill(*mFrameSlot, BuildFrame());
    Ptr frame = mFrameSlot;

    // How much drawing the UI does, for performance work (DrawProbe.h); off unless asked for.
    if (const auto stats = DrawProbe::PathFromEnvironment(); !stats.empty())
    {
        frame = std::make_shared<DrawProbe>(frame, stats);
    }

    if (OnScreenKeyboard::Wanted())
    {
        mKeyboard = std::make_shared<OnScreenKeyboard>(
            mTheme, [this](std::function<void()> fn) { mSession.PostToUi(std::move(fn)); });
    }

    const float leastWidth = TouchFirst() ? metrics::kTouchMinWidth : metrics::kMinWidth;
    const float leastHeight = TouchFirst() ? metrics::kTouchMinHeight : metrics::kMinHeight;
    mKeys = std::make_shared<KeyRouter>(
        Over(Over(mJamBarSlot, mPreviewBarSlot), Over(MinSize(leastWidth, leastHeight, frame), mBgSlot)));
    mKeys->keyboard = mKeyboard;
    mKeys->onKey = [this](const el::key_info& k) { return HandleKey(k); };
    mKeys->onPageArrow = [this](const el::key_info& k) { return ScaleGuideArrow(k.key == el::key_code::right); };
    mKeys->ringColour = [this] { return FocusRingColour(mTheme.Accent(), mTheme.Background()); };
    // The tip is drawn by the topmost router: a dialog or drop-down over the page draws its own.
    mKeys->drawOver = [this, keys = mKeys.get()](const el::context& ctx) {
        if (keys->Topmost(ctx.view))
        {
            Tooltips::Draw(ctx, mTheme);
        }
    };
    mKeys->onPointerDown = [this] { mChainFocused = false; };
    mKeys->onUse = [this] { mFromFrame = true; };
    // Round the navigation and the bars, and on into the page over the view.
    mKeys->onTabOut = [this](int direction) {
        if (!PageOnTop())
        {
            return false;
        }

        mSession.View().post([this, direction, alive = mAlive, layer = mOverlay] {
            if (*alive && layer == mOverlay)
            {
                static_cast<KeyRouter&>(*layer).TabInto(mSession.View(), direction);
            }
        });
        return true;
    };
    mKeys->onTrackDrop = [this](const el::drop_info& info, bool leaving) { TrackFileDrop(info, leaving); };
    mKeys->onDrop = [this](const el::drop_info& info) { return DropFiles(info); };
    mRoot = mKeys;
}

void Shell::SyncWindowChrome()
{
    const auto rgb = [](el::color c) {
        const auto channel = [](float v) {
            return static_cast<std::uint32_t>(std::clamp(v, 0.0f, 1.0f) * 255.0f + 0.5f);
        };
        return (channel(c.red) << 16) | (channel(c.green) << 8) | channel(c.blue);
    };
    // The compact preset bar or the full layout's tab row: what sits under the caption.
    const auto caption = rgb(mWide ? mTheme.Background() : mTheme.Tertiary());
    // Soundshed Guitar's window (environment.nativeEditor): the app owns it, keeps its colours
    // with the window's state, and takes them from either UI as it takes the web UI's.
    const bool hostWindow = mState.environment.nativeEditor;
    const std::array<std::uint32_t, 4> chrome{caption, rgb(mTheme.Text()), rgb(mTheme.WindowBorder()),
                                              hostWindow ? 1u : 0u};

    if (chrome == mChromeSent)
    {
        return;
    }

    mChromeSent = chrome;

    if (hostWindow)
    {
        mSession.Commands().SetWindowChrome(chrome[0], chrome[1], chrome[2]);
    }
    else
    {
        nanoq::ThemeStandaloneWindow(static_cast<void*>(mSession.View().host()), chrome[0], chrome[1], chrome[2]);
    }
}

void Shell::Rebuild()
{
    if (mAppliedTheme != mState.theme)
    {
        mAppliedTheme = mState.theme;
        mTheme.Set(mState.theme);
        // Decoded on a thread of their own while the rest is built, not by the first redraw.
        mImages.Prefetch(mTheme.Pictures());
        ApplyElementsTheme();
        Fill(*mBgSlot, el::share(el::box(mTheme.Background())));
        mDirty |= kAll;
        mChainSignature.clear();
        mEffectSignature.clear();
        mSceneSignature.clear();
        mTopSignature.clear();

        // The flyout that chose it stays open, drawn afresh in the theme's colours, and so does
        // the Options sheet it may have opened from (reopening the sheet closes the flyout).
        const bool flyout = mThemeFlyout != nullptr;

        if (mOptionsOpen)
        {
            OpenOptions(mOptionsAnchor);
        }

        if (flyout)
        {
            OpenThemeFlyout(mThemeFlyoutAnchor);
        }
    }

    if (!mState.haveState)
    {
        if (!mShowingStarting)
        {
            Fill(*mRailSlot, Fill(mTheme.Bar(), std::make_shared<el::element>()));
            Fill(*mTopSlot, std::make_shared<el::element>());
            Fill(*mSceneSlot, std::make_shared<el::element>());
            Fill(*mChainSlot, std::make_shared<el::element>());
            Fill(*mTransportSlot, std::make_shared<el::element>());
            Fill(*mPageSlot, BuildStarting());
            mShowingStarting = true;
            mSession.View().layout();
            mSession.View().refresh();
        }

        mDirty = 0;
        return;
    }

    // The first state has arrived: every region is built.
    if (mShowingStarting)
    {
        mShowingStarting = false;
        mDirty |= kAll;
    }

    // The full layout's play page holds the chain and the editor in one stage: it is put back
    // when the page comes back to it, and its regions built afresh with it.
    const bool playStage = PlayStageShown();

    // The chain folded or unfolded: the stage is built again.
    if (playStage && mPlayStageShown && ChainCollapsed() != mBuiltChainCollapsed)
    {
        mPlayStageShown = false;
    }

    if (!playStage)
    {
        mPlayStageShown = false;
    }
    else if (!mPlayStageShown)
    {
        mDirty |= kPage | kChain | kScenes;
        mEffectSignature.clear();
        mChainSignature.clear();
        mSceneSignature.clear();
    }

    EnsureSelection();
    SelectAddedNode();

    // Nothing is rebuilt under a drag on a bound widget (a knob, a fader, the waveform): a rebuild
    // would drop the drag, so it waits for the drop.
    const unsigned held = mLive.Dragging() ? (mDirty & kRebuilds) : 0u;
    mDirty &= ~held;

    // The chain strip is rebuilt only when what it shows changed: a parameter edit marks the
    // chain dirty too, and a rebuild under the cursor would cancel a click in progress.
    if (mDirty & kChain)
    {
        const auto signature = ChainSignature();

        if (signature == mChainSignature)
        {
            mDirty &= ~kChain;
        }
        else
        {
            mChainSignature = signature;
        }
    }

    // The chain first: on a split stage it sets the chain's height (mChainAreaHeight), and the
    // editor under it is sized for what is left, so a new height looks at the editor again.
    if (mDirty & kChain)
    {
        const float chainArea = mChainAreaHeight;
        Fill(*mChainSlot, BuildChain());

        if (playStage && mChainAreaHeight != chainArea)
        {
            mDirty |= kPage;
        }
    }

    // A page of sliders is patched in place when only values moved: rebuilding it under a drag
    // would drop the drag.
    if ((mDirty & kPage) && PlayShown() && mState.activePreset)
    {
        // The Tones and Jam pages are forgotten, so coming back to one builds it again: with its
        // signature kept, a page that had not changed while away was never put back.
        mTonesSignature.clear();
        mJamSignature.clear();
        const auto signature = EffectPageSignature();

        if (signature == mEffectSignature)
        {
            mDirty &= ~kPage;
        }
        else
        {
            mEffectSignature = signature;
        }
    }
    else if ((mDirty & kPage) && mPage == Page::Tones)
    {
        // The Tones page scrolls; it is rebuilt (back to the top) only when what it lists changed.
        // The Jam page is forgotten, so coming back to it builds it again.
        mEffectSignature.clear();
        mJamSignature.clear();
        const auto signature = TonesPageSignature();

        if (signature == mTonesSignature)
        {
            mDirty &= ~kPage;
        }
        else
        {
            mTonesSignature = signature;
        }
    }
    else if ((mDirty & kPage) && mPage == Page::Jam)
    {
        // As the Tones page: the playhead and the faders move in place (SyncJam).
        mEffectSignature.clear();
        mTonesSignature.clear();
        const auto signature = JamPageSignature();

        if (signature == mJamSignature)
        {
            mDirty &= ~kPage;
        }
        else
        {
            mJamSignature = signature;
        }
    }
    else if (mDirty & kPage)
    {
        mEffectSignature.clear();
        mTonesSignature.clear();
        mJamSignature.clear();
    }

    // The bar is rebuilt only when what it shows changed: every edit to the preset marks it, and
    // the full layout's bar holds knobs that a rebuild under a drag would drop.
    if (mDirty & kTopBar)
    {
        const auto signature = TopBarSignature();

        if (signature == mTopSignature)
        {
            mDirty &= ~kTopBar;
        }
        else
        {
            mTopSignature = signature;
        }
    }

    if (mDirty & kScenes)
    {
        const auto signature = SceneSignature();

        // A name being typed into a chip keeps its row (sceneBadges.ts leaves the badges alone
        // while the field has focus); the row catches up when the field closes.
        if (mSceneRenaming)
        {
            mDirty &= ~kScenes;
        }
        else if (signature == mSceneSignature)
        {
            mDirty &= ~kScenes;
        }
        else
        {
            mSceneSignature = signature;
        }
    }

    if (mDirty & kRail)
    {
        Fill(*mRailSlot, BuildRail());
    }

    if (mDirty & kTopBar)
    {
        Fill(*mTopSlot, BuildTopBar());
        Fill(*mDeviceNoticeSlot, BuildDeviceNotice());
    }

    if (mDirty & kScenes)
    {
        Fill(*mSceneSlot, Zoomed(BuildScenes(), SceneZoom()));
    }

    if ((mDirty & kPage) && playStage)
    {
        if (!mPlayStageShown)
        {
            Fill(*mPageSlot, BuildPlayStage());
            mPlayStageShown = true;
        }

        Fill(*mEffectSlot, mPage == Page::Pads ? BuildPadsView() : BuildMainEffectView());
    }
    else if (mDirty & kPage)
    {
        switch (mPage)
        {
        case Page::Chain:
            Fill(*mPageSlot, BuildChainStage());
            break;
        case Page::Effect:
            Fill(*mPageSlot, BuildMainEffectView());
            break;
        case Page::Tones:
            Fill(*mPageSlot, BuildTonesPage());
            break;
        case Page::Jam:
            Fill(*mPageSlot, BuildJamPage());
            break;
        case Page::Pads:
            Fill(*mPageSlot, BuildPadsView());
            break;
        case Page::Settings:
            Fill(*mPageSlot, BuildSettingsPage());
            break;
        case Page::Tuner:
            Fill(*mPageSlot, BuildTunerPage());
            break;
        }
    }

    // What an open panel shows can have changed with its page.
    if ((mDirty & kPage) && mPanel)
    {
        RefillPanel();
    }

    if (mDirty & kTransport)
    {
        Fill(*mTransportSlot, BuildTransport());

        // The looper strip over it follows the window's width and the layout too, which the
        // looper's own reports (SyncLooper's other callers) do not tell it of while it is stopped.
        if (mLooperOpen)
        {
            SyncLooper();
        }
    }

    if ((mDirty & kValues) && PlayShown())
    {
        SyncEffectValues();
    }

    const unsigned rebuilt = mDirty & kRebuilds;
    mDirty = held;

    // The footer, the bar and the rail keep their size whatever they hold, so when only they
    // were rebuilt only they are redrawn. A parameter edit commits to the chain's history, which
    // rebuilds the footer for its Undo, and redrawing the whole window for it made a knob drag
    // cost whole-window paints (dear on iOS, where Quartz draws on the CPU).
    if (rebuilt != 0 && (rebuilt & ~(kTransport | kTopBar | kRail)) == 0)
    {
        auto& view = mSession.View();
        view.layout(rebuilt & kTransport ? static_cast<el::element&>(*mTransportSlot)
                    : rebuilt & kTopBar  ? static_cast<el::element&>(*mTopSlot)
                                         : static_cast<el::element&>(*mRailSlot));

        if ((rebuilt & kTopBar) && (rebuilt & kTransport))
        {
            mSession.Repaint(*mTopSlot);
        }

        if ((rebuilt & kRail) && (rebuilt & (kTransport | kTopBar)))
        {
            mSession.Repaint(*mRailSlot);
        }
    }
    else if (rebuilt != 0)
    {
        mSession.View().layout();
        mSession.View().refresh();
    }
}

void Shell::OnTick()
{
    KeyRouter::Retake(mSession.View());
    TickKeyboard();
    TickLooper();
    TickToneSearch();
    TickFilePicker();
    SyncLayoutEditor();
    SyncZoom();
    OfferStandardUiForScreenReader();
    {
        const auto wheel = mState.appSettings.find(guitarfx::settings::kUiMouseWheelAdjustsControls);
        ParamKnob::sWheelAdjusts = wheel == mState.appSettings.end() || !wheel->is_boolean() || wheel->get<bool>();
    }

    // A window resized (or zoomed) across the breakpoint gets the other frame, every region
    // built for it; and so does the compact frame going between split and staged, as its rail
    // and pages change with it.
    // A press held still is a right click (LongPress.h).
    LongPress::Tick();

    // A tooltip came up or went: drawn over everything, so the window is redrawn.
    if (Tooltips::Tick())
    {
        mSession.View().refresh();
    }

    // A chain card rested on long enough is picked up, and lifts to say so (TouchHold.h).
    if (TouchHold::Tick() && mChainSlot)
    {
        mSession.Repaint(*mChainSlot);
    }

    // The resource drop strip's 140 ms slide-in over hidden-chain pages (resourceDropStrip.ts).
    if (mResourceDropStripOpen && mDropStripAnimating)
    {
        if (ReducedMotion() || UiSession::Now() - mDropStripShownAt >= 0.16)
        {
            mDropStripAnimating = false;
        }

        mSession.View().refresh();
    }

    const bool wide = WantsWide();
    const bool touch = TouchSizes();

    // Touch sizes change every bar's height and every control's room, so they rebuild it all.
    // A folded or unfolded control bar changes the frame's bar heights too.
    const bool stack = !wide && WantsStack();

    if (const bool split = !wide && WantsSplit(); wide != mWide || split != mSplit || stack != mStack ||
                                                  touch != mTouch ||
                                                  (wide && mWide && ControlsCollapsed() != mBuiltControlsCollapsed))
    {
        mWide = wide;
        mSplit = split;
        mStack = stack;
        mTouch = touch;
        metrics::gTouchSizes = touch;
        mPlayStageShown = false;
        HideResourceDropStrip();
        CloseThemeFlyout();
        // An open tuner stays on, and goes from a page to its dialog or back with the layout.
        bool tuning = mTunerOpen;
        mTunerReopening = tuning;
        FitOverlaysToLayout();
        mTunerReopening = false;

        // Its dialog would close the one a page has turned into.
        if (tuning && mWide && mOverlay)
        {
            StopTuner();
            tuning = false;
        }

        if (mWide && mPage == Page::Tuner)
        {
            mTunerSubs.clear();
            mPage = mPageBeforeTuner;
        }

        Fill(*mFrameSlot, BuildFrame());
        mDirty |= kAll;
        mChainSignature.clear();
        mEffectSignature.clear();
        mSceneSignature.clear();
        mTopSignature.clear();
        mTonesSignature.clear();
        mJamSignature.clear();
        mShowingStarting = false;

        if (tuning)
        {
            OpenTuner();
        }
    }

    // A new size: the regions laid out for the old one are looked at again (the scenes, the chain, the
    // pages and the top bar only rebuild where their signatures see the change).
    if (const auto size = ViewSize(); size.x != mLastSize.x || size.y != mLastSize.y)
    {
        mLastSize = size;
        mDirty |= kTransport | kScenes | kChain | kPage | kTopBar;

        // A page is the size of the window's, and what is in it is made for that size.
        if (!mWide)
        {
            for (auto& under : mUnderOverlays)
            {
                RedressOverlay(under.kind);
            }

            if (PageOnTop())
            {
                RedressOverlay();
            }
        }

        // The rail's buttons are as tall as the window lets them be.
        if (!mWide && !mStack)
        {
            mDirty |= kRail;
        }
    }

    if (mHistoryCommitAt > 0.0 && UiSession::Now() >= mHistoryCommitAt)
    {
        CommitChainHistory();
    }

    // The line saying why nothing is heard comes and goes with the page under it, which is laid out
    // again for the room it takes or leaves; a dialog over them stays.
    if (auto notice = DeviceNotice(); notice != mBuiltDeviceNotice)
    {
        mBuiltDeviceNotice = std::move(notice);
        mChainSignature.clear();
        mEffectSignature.clear();
        mTonesSignature.clear();
        mJamSignature.clear();
        mDirty |= kTopBar | kChain | kPage;
    }

    if (mDirty != 0)
    {
        Rebuild();
    }

    SyncWindowChrome();

    SyncKeptChanges();
    SyncOtherInputHint();
    ContinueLeaving();

    // An alert or question that waited for a stacked confirm's answer (one at a time, FIFO).
    if (!mOverlayKind.belongs && !mWaitingAsides.empty())
    {
        auto open = std::move(mWaitingAsides.front());
        mWaitingAsides.erase(mWaitingAsides.begin());
        open();
    }

    // Errors and confirmations the engine sent (a save that failed, a preset saved).
    for (auto& n : mSession.Client().TakeNotifications())
    {
        if (n.kind == guitarfx::uiclient::Notification::Kind::Error && !mLoadingPresetId.empty())
        {
            mLoadingPresetId.clear();
            Mark(kPage);
        }

        if (n.kind == guitarfx::uiclient::Notification::Kind::Alert)
        {
            OpenAside([this, title = n.title, detail = n.detail] { OpenAlert(title, detail); });
            continue;
        }

        ShowToast(n.title, n.detail, n.kind == guitarfx::uiclient::Notification::Kind::Error);
    }

    // The cables light with the signal (web: signalFlow.ts).
    mSignalFlow.Update(mState, UiSession::Now());

    SyncEqPlotFeeds();
    SyncIrExport();
    SyncDspStatus();
    SyncDspDiagnostics();
    SyncUpdateCheck();
    SyncDevicePage();
    SyncTonePreview();
    SyncJam();
    mLive.Sync();

    // Keyboard focus that a rebuild took from its control goes to the same one in the new
    // region; switches slide; fields closed without a context are redrawn; and a screen reader
    // is told what changed (Focus.h, SwitchMotion.h, AccessBridge.h).
    auto& view = mSession.View();

    if (auto* router = KeyRouter::Focused(view))
    {
        router->KeepFocus(view);
    }

    FlushRepaints(view);
    SwitchMotion::Tick(view);

    if (!mAccessTried && view.host() != nullptr)
    {
        mAccessTried = true;
        mAccess = AccessBridge::Create(view);
    }

    if (mAccess)
    {
        AnnounceRigChanges();
        mAccess->Tick();
    }
}

void Shell::AnnounceRigChanges()
{
    SaidRig now;
    now.known = mState.activePreset.has_value();

    if (now.known)
    {
        now.presetId = mState.activePresetId;
        const auto* scene = mState.ActiveScene();
        now.sceneId = scene != nullptr ? scene->id : std::string();

        for (const auto& node : mState.activePreset->graph.nodes)
        {
            now.nodes.emplace_back(node.id, node.enabled);
        }
    }

    const auto was = std::exchange(mSaidRig, now);

    // The first state, and a preset with nothing loaded, are not news.
    if (!was.known || !now.known)
    {
        return;
    }

    const auto nameOf = [this](const std::string& id) {
        const auto* node = mState.activePreset->graph.FindNode(id);
        return node != nullptr ? guitarfx::uiclient::NodeDisplayName(mState, *node) : std::string();
    };

    if (now.presetId != was.presetId)
    {
        AccessBridge::Announce(Tr("app.preset", {{"name", mState.activePreset->name}}));
        return;
    }

    if (now.sceneId != was.sceneId && !now.sceneId.empty())
    {
        if (const auto* scene = mState.ActiveScene())
        {
            AccessBridge::Announce(Tr("common.scene", {{"index", scene->title}}));
        }

        return;
    }

    std::vector<std::string> said;

    for (const auto& [id, enabled] : now.nodes)
    {
        const auto it =
            std::find_if(was.nodes.begin(), was.nodes.end(), [&id](const auto& n) { return n.first == id; });

        if (it == was.nodes.end())
        {
            said.push_back(Tr("app.added2", {{"name", nameOf(id)}}));
        }
        else if (it->second != enabled)
        {
            said.push_back(nameOf(id) + (enabled ? " on" : " bypassed"));
        }
    }

    for (const auto& [id, enabled] : was.nodes)
    {
        if (std::none_of(now.nodes.begin(), now.nodes.end(), [&id](const auto& n) { return n.first == id; }))
        {
            said.push_back(Tr("app.effectRemoved"));
        }
    }

    // A whole chain swapped (undo, a scene's graph): one line, not one per effect.
    if (said.size() > 3)
    {
        AccessBridge::Announce(Tr("app.chainChanged"));
    }
    else
    {
        for (auto& line : said)
        {
            AccessBridge::Announce(std::move(line));
        }
    }
}

// ── Selection and pages ─────────────────────────────────────────────────────────

const guitarfx::GraphNode* Shell::SelectedNode() const
{
    if (!mState.activePreset || mSelectedNode.empty())
    {
        return nullptr;
    }

    return mState.activePreset->graph.FindNode(mSelectedNode);
}

void Shell::EnsureSelection()
{
    if (!mState.activePreset)
    {
        mSelectedNode.clear();
        mSelectionPresetId.clear();
        return;
    }

    // Another preset is a fresh start, even when it happens to share node ids with the last one.
    const std::string& presetId = mState.activePreset->id.empty() ? mState.activePresetId : mState.activePreset->id;
    const bool presetChanged = presetId != mSelectionPresetId;
    mSelectionPresetId = presetId;

    if (!presetChanged && SelectedNode() != nullptr)
    {
        return;
    }

    const auto layout = guitarfx::uiclient::BuildChainLayout(mState.activePreset->graph);
    const auto& graph = mState.activePreset->graph;

    // A new preset opens on its amp, as the web editor does: that is the block a tone is mostly
    // about. A NAM amp first, as the web prefers one, then any other amp (a built-in one).
    const auto isNamAmp = [](const std::string& type) {
        namespace guids = guitarfx::EffectGuids;
        return type == guids::kAmpNam || type == "amp_nam" || type == guids::kAmpNamOptimized ||
               type == "amp_nam_optimized" || type == guids::kAmpNamBlend || type == "amp_nam_blend";
    };
    const auto isAmp = [this](const guitarfx::GraphNode& node) {
        return guitarfx::uiclient::NodeCategory(mState, node) == "amp";
    };

    for (const bool namOnly : {true, false})
    {
        for (const auto& id : layout.DrawnNodeIds())
        {
            if (const auto* node = graph.FindNode(id); node && (namOnly ? isNamAmp(node->type) : isAmp(*node)))
            {
                mSelectedNode = id;
                return;
            }
        }
    }

    // Otherwise the first thing worth editing: an effect, not the input or output.
    for (const auto& id : layout.DrawnNodeIds())
    {
        if (const auto* node = graph.FindNode(id); node && !guitarfx::uiclient::IsBoundaryNode(*node))
        {
            mSelectedNode = id;
            return;
        }
    }

    mSelectedNode.clear();
}

void Shell::SelectAddedNode()
{
    // After adding an effect, the node that appears next is the one to show.
    if (mSelectAddedUntil <= 0.0)
    {
        return;
    }

    if (UiSession::Now() > mSelectAddedUntil || !mState.activePreset)
    {
        mSelectAddedUntil = 0.0;
        return;
    }

    for (const auto& node : mState.activePreset->graph.nodes)
    {
        if (mNodesBeforeAdd.count(node.id) == 0 && !guitarfx::uiclient::IsBoundaryNode(node))
        {
            mSelectAddedUntil = 0.0;
            mSelectedNode = node.id;
            HideResourceDropStrip();
            LeavePage();
            mPage = Page::Effect;
            mDirty |= kChain | kPage | kTopBar | kRail;
            mChainSignature.clear();
            return;
        }
    }
}

void Shell::SelectNode(const std::string& nodeId)
{
    mSelectedNode = nodeId;
    HideResourceDropStrip();
    LeavePage();
    mPage = Page::Effect;
    Mark(kChain | kPage | kTopBar | kRail);
    mChainSignature.clear();
}

void Shell::LeavePage()
{
    if (mPage == Page::Tuner && mTunerOpen)
    {
        StopTuner();
    }

    if (mPage == Page::Pads)
    {
        mEffectSignature.clear();
        mPadsEditingId.clear();
        mPadsNameBox.reset();
        mDirty |= kTransport;
    }
}

void Shell::ShowPage(Page page)
{
    LeavePagesThen([this, page] { SwitchPage(page); });
}

void Shell::SwitchPage(Page page)
{
    if (page == Page::Jam && !JamShown())
    {
        page = Page::Chain; // back from Settings, where the features on it were just switched off
    }

    if (page == mPage)
    {
        return;
    }

    if (page == Page::Tuner)
    {
        mPageBeforeTuner = mPage;
    }

    // Never the tuner's page, which would come back with the tuner stopped.
    if (page == Page::Settings)
    {
        mPageBeforeSettings = mPage == Page::Tuner ? mPageBeforeTuner : mPage;
    }

    // The pads and the editor share the play stage's lower half: going between them refills it
    // even when the editor's signature has not moved.
    if (page == Page::Pads)
    {
        mEffectSignature.clear();
    }

    HideResourceDropStrip();
    LeavePage();

    // A split stage's chain gives the pads more room than the editor needs (BuildChain).
    const bool chain = page == Page::Pads || mPage == Page::Pads;
    mPage = page;
    Mark(kTopBar | kPage | kRail | kTransport | (chain ? kChain : 0));
}

void Shell::CloseSettings()
{
    if (mPage == Page::Settings)
    {
        ShowPage(mPageBeforeSettings == Page::Settings ? Page::Chain : mPageBeforeSettings);
    }
}

// ── Starting ────────────────────────────────────────────────────────────────────

Ptr Shell::BuildStarting()
{
    auto text = std::make_shared<Text>(mTheme, Tr("app.startingTheEngine"), 16.0f, Weight::Medium);
    text->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
    return Dressed(mTheme, mTheme.Background(), &Backdrops::main,
                   el::share(el::align_center(el::align_middle(el::hold_any(text)))));
}

std::string Shell::SceneSignature() const
{
    if (!mState.activePreset)
    {
        return {};
    }

    std::string s = mState.activeSceneId + "|" + MixerSignature() + "|z" + std::to_string(SceneZoom());

    for (const auto& scene : mState.activePreset->scenes)
    {
        s += "|" + scene.id + ":" + scene.title;
    }

    return s;
}
} // namespace nanoq::ui
