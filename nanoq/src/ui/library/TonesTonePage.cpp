// Tones > Tone 3000: one tone as a page of its own, as the web UI's tone3000TonePage.ts and
// tone3000-tone-page.css, in place of the Details dialog this tab had. A banner with the tone's
// picture, title, creator, facts and the import; its description, captured gear and tags (each a
// search) beside the model list; then "More from <creator>" and "Similar tones", whose posters
// open their tone's page over this one. Back steps down the pages, then to the list.
//
// Requests: the model list when a page opens (kept with that page, so Back does not ask again),
// and one search per row, sent only once the row is first drawn (scrolled to) and kept for an
// hour (uiclient/TonesBrowse.h: Tone3000RowCache).

#include "ui/dialogs/DialogChrome.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"

#include "ui/library/Tone3000Parts.h"

#include "ui/UiText.h"
#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <chrono>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr float kPosterWidth = 168.0f;
constexpr float kPosterHeight = 182.0f; // the card, and the 2 px it rises under the pointer
constexpr float kPosterGap = 12.0f;
constexpr float kModelRow = 28.0f;
constexpr float kModelListMax = 420.0f;
constexpr int kDescriptionLines = 8;

const char* const kDown = "\xE2\x86\x93";  // ↓
const char* const kHeart = "\xE2\x99\xA5"; // ♥
const char* const kTick = "\xE2\x9C\x93";  // ✓
const char* const kDot = " \xC2\xB7 ";     // " · "

std::string TitleOf(const t3::Tone& tone)
{
    return tone.title.empty() ? std::string(Tr("common.untitledTone2")) : tone.title;
}

/// The ids of the tone's models already in the library.
std::set<std::string> ImportedModelIds(const ClientState& state, const t3::Tone& tone,
                                       const std::vector<t3::Model>& models)
{
    std::set<std::string> ids;
    const auto type = t3k::ResourceTypeOf(tone);

    for (const auto& model : models)
    {
        if (t3::FindImported(state, type, model) != nullptr)
        {
            ids.insert(model.id);
        }
    }

    return ids;
}

/// How many rows items of these widths take, wrapping at `width` as t3k::Flow lays them out.
int FlowRows(const std::vector<float>& widths, float width, float gap)
{
    int rows = widths.empty() ? 0 : 1;
    float x = 0.0f;

    for (const float w : widths)
    {
        if (x > 0.0f && x + gap + w > width)
        {
            ++rows;
            x = 0.0f;
        }

        x += (x > 0.0f ? gap : 0.0f) + w;
    }

    return rows;
}

float FlowHeight(const std::vector<std::pair<float, Ptr>>& items, float width, float gap, float rowHeight)
{
    std::vector<float> widths;

    for (const auto& item : items)
    {
        widths.push_back(item.first);
    }

    const int rows = FlowRows(widths, width, gap);
    return rows == 0 ? 0.0f : static_cast<float>(rows) * rowHeight + static_cast<float>(rows - 1) * gap;
}

/// The byte length of the UTF-8 character at `i`.
std::size_t CharLength(const std::string& text, std::size_t i)
{
    const auto c = static_cast<unsigned char>(text[i]);
    const std::size_t n = c < 0x80 ? 1 : (c >> 5) == 0x6 ? 2 : (c >> 4) == 0xE ? 3 : (c >> 3) == 0x1E ? 4 : 1;
    return std::min(n, text.size() - i);
}

/// A tone's description (.t3k-page-description): its paragraphs wrapped to the width, the links
/// in it the accent's colour and underlined, opened in the browser by a click. Closed, it shows
/// the first 8 lines.
class DescriptionView final : public Pressable
{
  public:
    DescriptionView(const Theme& theme, const std::vector<std::vector<Tone3000TextRun>>& paragraphs, float width,
                    bool open, std::function<void(const std::string&)> openUrl)
        : mTheme(theme), mOpen(open), mOpenUrl(std::move(openUrl))
    {
        Layout(paragraphs, width);
    }

    /// Whether it has more than the closed view shows ("Show more").
    [[nodiscard]] bool Clamped() const
    {
        return mLineCount > kDescriptionLines;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::Label;
        info.name = mText;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float h = mOpen || !Clamped() ? mHeight : mClampHeight;
        return {{0.0f, h}, {el::full_extent, h}};
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left)
        {
            return false;
        }

        const auto url = LinkAt(ctx, btn.pos);

        if (btn.down)
        {
            mPressed = url;
            return !url.empty();
        }

        const bool fire = !url.empty() && url == mPressed;
        mPressed.clear();

        if (fire && mOpenUrl)
        {
            mOpenUrl(url);
        }

        return fire;
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        auto state = cnv.new_state();
        cnv.begin_path();
        cnv.add_rect(b);
        cnv.clip();
        const auto font = Font(Weight::Regular).size(13.0f);

        for (const auto& piece : mPieces)
        {
            if (!mOpen && piece.line >= kDescriptionLines)
            {
                break;
            }

            const el::rect r{b.left + piece.x, b.top + piece.y, b.left + piece.x + piece.width + 1.0f,
                             b.top + piece.y + kLine};
            FillText(cnv, piece.text, font, piece.link ? mTheme.Accent() : mTheme.TextSecondary(), r, HAlign::Left);

            if (piece.link)
            {
                cnv.fill_style(mTheme.Accent());
                cnv.fill_rect(el::rect{r.left, r.top + 15.5f, r.left + piece.width, r.top + 16.5f});
            }
        }
    }

  private:
    static constexpr float kLine = 20.0f; // 13 px at a line height of 1.55
    static constexpr float kParagraphGap = 10.0f;

    struct Piece
    {
        std::string text, url;
        bool link = false;
        float x = 0.0f, y = 0.0f, width = 0.0f;
        int line = 0;
    };

    void Layout(const std::vector<std::vector<Tone3000TextRun>>& paragraphs, float width)
    {
        const auto font = Font(Weight::Regular).size(13.0f);
        float y = 0.0f, x = 0.0f;
        int line = 0;

        const auto newLine = [&] {
            y += kLine;
            x = 0.0f;
            ++line;

            if (line == kDescriptionLines)
            {
                mClampHeight = y;
            }
        };

        // A word goes on the line it fits, else the next; one wider than the line is broken
        // between characters (overflow-wrap: anywhere).
        const auto place = [&](const std::string& word, bool link, const std::string& url) {
            std::string trimmed = word;

            while (!trimmed.empty() && trimmed.back() == ' ')
            {
                trimmed.pop_back();
            }

            if (x > 0.0f && x + MeasureTextWidth(trimmed, font) > width)
            {
                newLine();
            }

            std::string rest = word;

            while (!rest.empty())
            {
                std::string part = rest;

                if (MeasureTextWidth(part, font) > width - x)
                {
                    // As much of it as fits, a character at a time.
                    std::size_t end = 0;

                    while (end < rest.size())
                    {
                        const std::size_t next = end + CharLength(rest, end);

                        if (MeasureTextWidth(rest.substr(0, next), font) > width - x && end > 0)
                        {
                            break;
                        }

                        end = next;
                    }

                    part = rest.substr(0, end);
                }

                const float w = MeasureTextWidth(part, font);

                // Plain text runs on in one piece; a link is a piece of its own.
                if (!link && !mPieces.empty() && !mPieces.back().link && mPieces.back().line == line)
                {
                    mPieces.back().text += part;
                    mPieces.back().width = x + w - mPieces.back().x;
                }
                else
                {
                    mPieces.push_back({part, url, link, x, y, w, line});
                }

                if (link)
                {
                    mLinks.push_back({el::rect{x, y, x + w, y + kLine}, url});
                }

                x += w;
                rest.erase(0, part.size());

                if (!rest.empty())
                {
                    newLine();
                }
            }
        };

        for (std::size_t p = 0; p < paragraphs.size(); ++p)
        {
            if (p > 0)
            {
                y += kParagraphGap;
            }

            for (const auto& run : paragraphs[p])
            {
                if (run.lineBreak)
                {
                    newLine();
                    mText += "\n";
                    continue;
                }

                mText += run.text;

                if (run.link)
                {
                    place(run.text, true, run.text);
                    continue;
                }

                // Words with the spaces after them.
                std::size_t i = 0;

                while (i < run.text.size())
                {
                    std::size_t end = i;

                    while (end < run.text.size() && run.text[end] != ' ')
                    {
                        ++end;
                    }

                    while (end < run.text.size() && run.text[end] == ' ')
                    {
                        ++end;
                    }

                    place(run.text.substr(i, end - i), false, {});
                    i = end;
                }
            }

            newLine();
            mText += "\n\n";
        }

        mLineCount = line;
        mHeight = std::max(kLine, y);

        if (mClampHeight <= 0.0f)
        {
            mClampHeight = mHeight;
        }
    }

    std::string LinkAt(const el::context& ctx, el::point p) const
    {
        const el::point at{p.x - ctx.bounds.left, p.y - ctx.bounds.top};

        for (const auto& [r, url] : mLinks)
        {
            if (r.includes(at) && (mOpen || r.top < mClampHeight))
            {
                return url;
            }
        }

        return {};
    }

    const Theme& mTheme;
    bool mOpen;
    std::function<void(const std::string&)> mOpenUrl;
    std::vector<Piece> mPieces;
    std::vector<std::pair<el::rect, std::string>> mLinks; // in its bounds
    std::string mText, mPressed;
    int mLineCount = 0;
    float mHeight = kLine, mClampHeight = 0.0f;
};

/// One of the tone's models (.t3k-model-row): ticked to import, its name, "A2 · Standard", and
/// ✓ when the library has it. A click anywhere on it ticks it.
class ModelRow final : public Pressable
{
  public:
    ModelRow(const Theme& theme, std::string name, std::string facts, bool checked, bool owned)
        : mTheme(theme), mName(std::move(name)), mFacts(std::move(facts)), mChecked(checked), mOwned(owned)
    {
    }

    ModelRow& Enabled(bool enabled)
    {
        mEnabled = enabled;
        return *this;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::CheckBox;
        info.name = NameOr(mName);
        info.toggled = mChecked ? 1 : 0;
        info.help = mOwned ? Tr("tone3000.alreadyInYourLibrary") : "";
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{0.0f, kModelRow}, {el::full_extent, kModelRow}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const float fade = mEnabled ? 1.0f : 0.5f;

        if (mHover && mEnabled)
        {
            cnv.fill_style(mTheme.Elevated());
            cnv.fill_round_rect(b, 6.0f);
        }

        const float cy = cycfi::artist::center_point(b).y;
        const el::rect box{b.left + 8.5f, cy - 7.5f, b.left + 23.5f, cy + 7.5f};

        if (mChecked)
        {
            cnv.fill_style(mTheme.Accent().opacity(fade));
            cnv.fill_round_rect(box, 3.5f);
            cnv.stroke_style(mTheme.OnAccent().opacity(fade));
            cnv.line_width(2.0f);
            cnv.line_cap(cycfi::artist::canvas::round);
            cnv.line_join(cycfi::artist::canvas::round_join);
            cnv.begin_path();
            cnv.move_to(box.left + 3.5f, cy + 0.5f);
            cnv.line_to(box.left + 6.5f, cy + 3.5f);
            cnv.line_to(box.left + 11.5f, cy - 3.0f);
            cnv.stroke();
        }
        else
        {
            cnv.fill_style(mTheme.Input().opacity(fade));
            cnv.fill_round_rect(box, 3.5f);
            cnv.stroke_style((mHover && mEnabled ? mTheme.Accent() : mTheme.TextMuted()).opacity(fade));
            cnv.line_width(1.5f);
            cnv.stroke_round_rect(box, 3.5f);
        }

        float right = b.right - 8.0f;

        if (mOwned)
        {
            const auto font = Font(Weight::Title).size(12.0f);
            const float w = MeasureTextWidth(kTick, font);
            FillText(cnv, kTick, font, mTheme.Success(), el::rect{right - w - 1.0f, b.top, right, b.bottom},
                     HAlign::Right);
            right -= w + 10.0f;
        }

        if (!mFacts.empty())
        {
            const auto font = Font(Weight::Regular).size(10.0f);
            const float w = MeasureTextWidth(mFacts, font);
            FillText(cnv, mFacts, font, mTheme.TextMuted(), el::rect{right - w - 1.0f, b.top, right, b.bottom},
                     HAlign::Right);
            right -= w + 10.0f;
        }

        const float x = box.right + 10.0f;
        const auto font = Font(Weight::Regular).size(12.0f);
        FillText(cnv, Ellipsize(cnv, mName, font, std::max(10.0f, right - x)), font, mTheme.Text().opacity(fade),
                 el::rect{x, b.top, right, b.bottom}, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    std::string mName, mFacts;
    bool mChecked, mOwned;
};

/// A card's face (.t3k-page-about, .t3k-page-models), behind what lies on it.
Ptr CardFace(const Theme& theme)
{
    return std::make_shared<t3k::Painted>(0.0f, 0.0f, [&theme](const el::context& ctx) {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds.inset(0.5f, 0.5f);
        cnv.fill_style(theme.Card());
        cnv.fill_round_rect(b, t3k::kRadius2xl);
        cnv.stroke_style(theme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b, t3k::kRadius2xl);
    });
}

Ptr Line(const Theme& theme, const std::string& text, float size, Weight weight, el::color colour, float height,
         bool fixed = false)
{
    auto t = std::make_shared<Text>(theme, text, size, weight);
    t->Colour(colour).Fixed(fixed);
    return FixedHeight(height, t);
}

/// A small heading in capitals (.t3k-page-about h4).
Ptr SmallHeading(const Theme& theme, const std::string& text)
{
    return std::make_shared<t3k::Painted>(0.0f, 14.0f, [&theme, text](const el::context& ctx) {
        FillTrackedText(ctx.canvas, Upper(text), Font(Weight::Title).size(11.0f), theme.TextMuted(), ctx.bounds,
                        HAlign::Left, 0.08f);
    });
}
} // namespace

void Shell::OpenTone3000TonePage(const t3::Tone& tone)
{
    if (!mT3)
    {
        return;
    }

    auto& b = *mT3;

    if (!b.pages.empty() && b.pages.back()->tone.id == tone.id)
    {
        return;
    }

    // Where the list or the page under it was, for coming back to it.
    if (b.pages.empty())
    {
        if (const auto scroll = b.discover.scroll.lock())
        {
            b.discover.scrollTo = scroll->valign();
        }
    }
    else if (const auto scroll = b.pageScroll.lock())
    {
        b.pages.back()->scroll = scroll->valign();
    }

    auto page = std::make_shared<Tone3000TonePage>();
    page->tone = tone;
    b.pages.push_back(page);
    b.pageScrollTo = 0.0;
    ++b.version;
    Mark(kPage);

    if (mSession.Tones().Tone3000SignedIn())
    {
        mSession.Tones().EnsureTone3000FavoritesLoaded(false);
    }

    // Each page keeps its own list: one that comes after the user has moved on lands on its own
    // page, never on the one showing.
    mSession.Tones().Tone3000Models(
        tone.id, [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3),
                  weakPage = std::weak_ptr(page)](const std::vector<t3::Model>& models, const std::string& error) {
            const auto p = weakPage.lock();
            const auto browse = state.lock();

            if (!alive.lock() || !p || !browse)
            {
                return;
            }

            p->models = models;
            p->modelsError = models.empty() ? error : std::string();
            p->selected = InitialTone3000ModelSelection(models, ImportedModelIds(mState, p->tone, models));
            ++browse->version;
            Mark(kPage);
            mSession.View().refresh();
        });
}

bool Shell::HasTone3000TonePage() const
{
    return mT3 && !mT3->pages.empty();
}

void Shell::Tone3000TonePageBack()
{
    if (!mT3 || mT3->pages.empty())
    {
        return;
    }

    if (mT3->pages.size() == 1)
    {
        CloseTone3000TonePages();
        return;
    }

    mT3->pages.pop_back();
    mT3->pageScrollTo = mT3->pages.back()->scroll;
    ++mT3->version;
    Mark(kPage);
}

void Shell::CloseTone3000TonePages()
{
    if (!mT3 || mT3->pages.empty())
    {
        return;
    }

    mT3->pages.clear();
    ++mT3->version;
    Mark(kPage);
}

void Shell::ImportTone3000PageSelection()
{
    if (!mT3 || mT3->pages.empty())
    {
        return;
    }

    const auto page = mT3->pages.back();

    if (page->importing || !page->models)
    {
        return;
    }

    std::vector<t3::Model> chosen;

    for (const auto& model : *page->models)
    {
        if (page->selected.count(model.id) > 0)
        {
            chosen.push_back(model);
        }
    }

    if (chosen.empty())
    {
        ShowToast(Tr("tone3000.nothingToImport"), Tr("tone3000.selectAtLeastOneModel"), false);
        return;
    }

    page->importing = true;
    page->progress = Tr("common.preparing");
    ++mT3->version;
    Mark(kPage);

    const auto& tone = page->tone;
    const auto type = t3k::ResourceTypeOf(tone);
    const auto category = type == "ir" ? tone.gear : std::string();
    const std::size_t total = chosen.size();
    auto done = std::make_shared<std::size_t>(0);
    auto failures = std::make_shared<std::vector<std::string>>();

    for (const auto& model : chosen)
    {
        mSession.Tones().ImportTone3000(
            tone, model, type, category,
            [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3), weakPage = std::weak_ptr(page),
             total, done, failures](const std::string&, const std::string& error) {
                if (!alive.lock())
                {
                    return;
                }

                if (!error.empty())
                {
                    failures->push_back(error);
                }

                const auto p = weakPage.lock();
                const bool last = ++*done == total;

                if (p)
                {
                    p->progress = Tr("common.importingOf2", {{"done", *done}, {"total", total}});

                    if (last)
                    {
                        p->importing = false;
                        p->progress = !failures->empty() ? std::string()
                                      : total == 1       ? std::string(Tr("tone3000.imported1Model"))
                                                         : Tr("common.importedModels", {{"count", total}});
                    }
                }

                if (last && !failures->empty())
                {
                    ShowToast(Tr("common.importFailed"), failures->front(), true);
                }

                if (const auto browse = state.lock())
                {
                    ++browse->version;
                }

                Mark(kPage);
                mSession.View().refresh();
            });
    }
}

void Shell::LoadTone3000PageRow(bool similar)
{
    if (!mT3 || mT3->pages.empty())
    {
        return;
    }

    const auto page = mT3->pages.back();
    auto& row = similar ? page->similar : page->creator;

    if (row.requested)
    {
        return;
    }

    row.requested = true;
    const auto request =
        Tone3000RowRequestFor(similar ? Tone3000RowKind::Similar : Tone3000RowKind::Creator, page->tone);
    auto& service = mSession.Tones();
    const auto now = std::chrono::system_clock::now();

    if (!request)
    {
        row.loaded = true;
    }
    else if (const auto cached = mT3->rows.Find(request->key, now))
    {
        row.tones = Tone3000RowTones(*cached, page->tone.id);
        row.loaded = true;
    }
    else if (service.Tone3000NeedsKey())
    {
        row.message = Tr("tone3000.addATone3000ApiKeyInSettings");
        row.loaded = true;
    }
    else
    {
        service.SearchTone3000(request->search, [this, alive = std::weak_ptr<bool>(mAlive), state = std::weak_ptr(mT3),
                                                 weakPage = std::weak_ptr(page), similar, key = request->key](
                                                    const t3::Page<t3::Tone>& result, const std::string& error) {
            const auto browse = state.lock();

            if (!alive.lock() || !browse)
            {
                return;
            }

            if (error.empty())
            {
                browse->rows.Store(key, result.items, std::chrono::system_clock::now());
            }

            if (const auto p = weakPage.lock())
            {
                auto& r = similar ? p->similar : p->creator;
                r.loaded = true;

                if (error.empty())
                {
                    r.tones = Tone3000RowTones(result.items, p->tone.id);
                }
                else
                {
                    r.message = Tr("tone3000.couldNotLoadThese", {{"message", error}});
                }
            }

            ++browse->version;
            Mark(kPage);
            mSession.View().refresh();
        });
        return;
    }

    ++mT3->version;
    Mark(kPage);
}

Ptr Shell::BuildTone3000TonePage(float width)
{
    auto& b = *mT3;
    const auto page = b.pages.back();
    auto& p = *page;
    const auto& tone = p.tone;
    const bool narrow = ViewSize().x <= 640.0f;
    const bool twoColumns = ViewSize().x > 980.0f;
    const auto now = std::chrono::system_clock::now();
    const auto openUrl = [this](const std::string& url) { mSession.Commands().OpenUrl(url); };
    const auto ink = t3k::HeroInk(), dim = t3k::HeroInkDim();
    std::vector<Ptr> column;

    // ── Back (.t3k-back) ──
    {
        const t3::Tone* previous = b.pages.size() > 1 ? &b.pages[b.pages.size() - 2]->tone : nullptr;
        const auto label = "\xE2\x86\x90 " + Tone3000BackLabel(previous, b.mode, b.creatorLabel);
        const auto font = Font(Weight::SemiBold).size(12.0f);
        const float w = std::min(width, MeasureTextWidth(label, font) + 26.0f);
        auto back = std::make_shared<t3k::PaintedButton>(
            w, 30.0f, label, [this, label, font](const el::context& ctx, bool hover) {
                auto& cnv = ctx.canvas;
                const auto r = ctx.bounds.inset(0.5f, 0.5f);
                cnv.fill_style(hover ? mTheme.Elevated() : mTheme.Card());
                cnv.fill_round_rect(r, r.height() * 0.5f);
                cnv.stroke_style(hover ? mTheme.Accent().opacity(0.6f) : mTheme.Border());
                cnv.line_width(1.0f);
                cnv.stroke_round_rect(r, r.height() * 0.5f);
                FillText(cnv, Ellipsize(cnv, label, font, r.width() - 24.0f), font, mTheme.Text(), r.inset(12.0f, 0.0f),
                         HAlign::Left);
            });
        back->onClick = [this] { Tone3000TonePageBack(); };
        column.push_back(FixedHeight(30, Row({FixedWidth(w, back), Stretch()})));
        column.push_back(VGap(18));
    }

    // ── The banner (.t3k-page-hero) ──
    {
        const float padX = narrow ? 16.0f : 28.0f, padY = narrow ? 16.0f : 24.0f;
        const float cover = narrow ? 120.0f : 220.0f;
        const float headWidth = width - 2.0f * padX - (narrow ? 0.0f : cover + 26.0f);
        const auto titleFont = Font(Weight::Title).size(narrow ? 20.0f : 28.0f);
        const float titleLine = std::round((narrow ? 20.0f : 28.0f) * 1.15f);
        const auto titleLines = WrapLines(MeasureCanvas(), TitleOf(tone), titleFont, headWidth, 3);
        const float titleHeight = static_cast<float>(std::max<std::size_t>(1, titleLines.size())) * titleLine;

        auto coverArt = std::make_shared<t3k::Painted>(cover, cover, [this, tone, narrow](const el::context& ctx) {
            t3k::DrawPicture(ctx.canvas, mTheme, ctx.bounds, t3k::kRadiusXl, RemoteImage(tone.imageUrl),
                             Tone3000Initials(tone.title), narrow ? 32.0f : 44.0f);
        });
        auto eyebrow = std::make_shared<t3k::Painted>(0.0f, 14.0f, [this, tone](const el::context& ctx) {
            const auto text =
                Upper(DescribeTone3000Gear(tone.gear) + kDot + (IsTone3000IrTone(tone) ? Tr("common.ir") : "NAM"));
            FillTrackedText(ctx.canvas, text, Font(Weight::Title).size(10.0f), mTheme.Accent(), ctx.bounds,
                            HAlign::Left, 0.14f);
        });
        auto title = std::make_shared<t3k::Painted>(
            0.0f, titleHeight, [titleLines, titleFont, titleLine, ink](const el::context& ctx) {
                float y = ctx.bounds.top;

                for (const auto& line : titleLines)
                {
                    FillText(ctx.canvas, line, titleFont, ink,
                             el::rect{ctx.bounds.left, y, ctx.bounds.right, y + titleLine}, HAlign::Left);
                    y += titleLine;
                }
            });

        // "by" and the creator, who opens their tones.
        const auto creatorLabel = Tone3000CreatorLabel(tone);
        auto avatar = std::make_shared<t3k::Painted>(20.0f, 20.0f, [this, tone, creatorLabel](const el::context& ctx) {
            t3k::DrawAvatar(ctx.canvas, mTheme, ctx.bounds, RemoteImage(tone.creatorAvatarUrl), creatorLabel);
        });
        auto by = std::make_shared<Text>(mTheme, "by", 13.0f);
        by->Colour(dim).Fixed(true);
        auto creator = std::make_shared<t3k::TextLink>(mTheme, creatorLabel, 13.0f, ink);
        const float creatorMax = std::max(40.0f, headWidth - 20.0f - 6.0f - 22.0f - 20.0f);
        creator->MaxWidth(creatorMax);
        creator->Disabled(Tone3000CreatorUsername(tone).empty());
        creator->onClick = [this, tone, creatorLabel] {
            BrowseTone3000Creator(Tone3000CreatorUsername(tone), creatorLabel);
        };
        std::vector<Ptr> byRow{FixedWidth(20, Middle(avatar)), HGap(6), Middle(by), HGap(6),
                               FixedWidth(std::min(creator->Width(), creatorMax), Middle(creator))};

        if (tone.creatorVerified)
        {
            byRow.push_back(HGap(4));
            byRow.push_back(Middle(Line(mTheme, kTick, 12.0f, Weight::Title, ink, 16.0f, true)));
        }

        byRow.push_back(Stretch());

        // The facts (.t3k-page-facts): where it stands in the hot list, what it holds, when it was
        // published, and how much of it the library has.
        const t3k::Chip::Look plain{ink.opacity(0.08f), ink.opacity(0.22f), dim, ink.opacity(0.45f), 11.0f,
                                    Weight::Regular};
        std::vector<std::pair<float, Ptr>> facts;
        const auto addFact = [&facts](const std::string& text, const t3k::Chip::Look& look) {
            auto chip = std::make_shared<t3k::Chip>(text, look);
            facts.emplace_back(chip->Width(), chip);
            return chip;
        };

        if (const int rank = Tone3000HotListRank(tone.id); rank > 0)
        {
            addFact(Tr("tone3000.onTheHotList", {{"rank", rank}}),
                    {mTheme.Accent().opacity(0.3f), mTheme.Accent(), ink, mTheme.Accent(), 11.0f, Weight::Title});
        }

        addFact(DescribeTone3000Contents(tone), plain);

        if (const auto published = DescribeTone3000Published(tone); !published.empty())
        {
            addFact(Tr("common.published", {{"published", published}}), plain);
        }

        const auto status = Tone3000ToneImportStatus(mState, tone);

        if (status.kind != Tone3000ImportStatus::Kind::None)
        {
            addFact(status.kind == Tone3000ImportStatus::Kind::Imported
                        ? Tr("library.inYourLibrary2", {{"kTick", std::string(kTick)}})
                        : std::string(Tr("tone3000.partlyInYourLibrary")),
                    {mTheme.Success().opacity(0.24f), mTheme.Success().opacity(0.65f), ink, mTheme.Success(), 11.0f,
                     Weight::Title});
        }

        auto stats = std::make_shared<t3k::Painted>(0.0f, 16.0f, [tone, ink, dim](const el::context& ctx) {
            const auto statFont = Font(Weight::Regular).size(12.0f), strongFont = Font(Weight::Title).size(12.0f);
            auto& cnv = ctx.canvas;
            const auto& r = ctx.bounds;
            float x = r.left;

            for (const auto& [mark, number, word] :
                 {std::tuple{std::string(kDown), t3k::Count(tone.downloads), std::string(" downloads")},
                  std::tuple{std::string(kHeart), t3k::Count(tone.favorites), std::string(" favourites")}})
            {
                const auto lead = mark + " ";
                const float lw = MeasureTextWidth(lead, statFont), nw = MeasureTextWidth(number, strongFont),
                            ww = MeasureTextWidth(word, statFont);
                FillText(cnv, lead, statFont, dim, el::rect{x, r.top, x + lw + 1.0f, r.bottom}, HAlign::Left);
                FillText(cnv, number, strongFont, ink, el::rect{x + lw, r.top, x + lw + nw + 1.0f, r.bottom},
                         HAlign::Left);
                FillText(cnv, word, statFont, dim, el::rect{x + lw + nw, r.top, x + lw + nw + ww + 1.0f, r.bottom},
                         HAlign::Left);
                x += lw + nw + ww + 16.0f;
            }
        });

        // The actions (.t3k-page-actions): Import the ticked models, the tone on tone3000.com,
        // and how the import is going.
        const auto count = p.selected.size();
        const bool ready = p.models && !p.models->empty() && !p.importing;
        const auto importLabel = p.importing  ? std::string(Tr("common.importing4"))
                                 : !p.models  ? std::string(Tr("common.import2"))
                                 : count == 1 ? std::string(Tr("library.import1Model"))
                                              : Tr("library.importModels", {{"count", count}});
        auto import = std::make_shared<t3k::PillButton>(mTheme, importLabel, t3k::PillLook::Solid, true);
        import->Disabled(!ready || count == 0);
        import->onClick = [this] { ImportTone3000PageSelection(); };
        std::vector<std::pair<float, Ptr>> actions{{import->Width(), import}};

        if (mSession.Tones().Tone3000SignedIn())
        {
            const bool favorited = mSession.Tones().IsTone3000Favorited(tone.id);
            const bool pending = mSession.Tones().IsTone3000FavoritePending(tone.id);
            auto fav = std::make_shared<t3k::PillButton>(
                mTheme, favorited ? "\xE2\x99\xA5 Favourited" : "\xE2\x99\xA1 Favourite", t3k::PillLook::Glass, true);
            fav->Disabled(pending);
            const std::string tip =
                favorited ? Tr("tone3000.removeFromTone3000Favourites") : Tr("tone3000.addToTone3000Favourites");
            fav->Tooltip(tip);
            fav->AccessName(tip + ": " + tone.title);
            fav->onClick = [this, weakPage = std::weak_ptr(b.pages.back()), tone, wasFav = favorited] {
                if (const auto page = weakPage.lock())
                {
                    page->tone.favorites = std::max<std::int64_t>(0, page->tone.favorites + (wasFav ? -1 : 1));
                }

                mSession.Tones().ToggleTone3000Favorite(tone, [weakPage, wasFav](bool nowFav) {
                    if (nowFav == wasFav)
                    {
                        if (const auto page = weakPage.lock())
                        {
                            page->tone.favorites = std::max<std::int64_t>(0, page->tone.favorites + (wasFav ? 1 : -1));
                        }
                    }
                });
            };
            actions.emplace_back(fav->Width(), fav);
        }

        if (tone.url.rfind("https://", 0) == 0 || tone.url.rfind("http://", 0) == 0)
        {
            auto site = std::make_shared<t3k::PillButton>(mTheme, Tr("library.tone30002"), t3k::PillLook::Glass, true);
            site->Tooltip(Tr("tone3000.openThisToneOnTone3000"));
            site->onClick = [openUrl, url = tone.url] { openUrl(url); };
            actions.emplace_back(site->Width(), site);
        }

        if (!p.progress.empty())
        {
            const float w = MeasureTextWidth(p.progress, Font(Weight::Regular).size(12.0f)) + 2.0f;
            actions.emplace_back(w, Middle(Line(mTheme, p.progress, 12.0f, Weight::Regular, dim, 16.0f, true)));
        }

        const float factsHeight = FlowHeight(facts, headWidth, 6.0f, t3k::Chip::Height());
        const float actionsHeight = FlowHeight(actions, headWidth, 10.0f, 34.0f);
        const float headHeight =
            14.0f + 8.0f + titleHeight + 8.0f + 20.0f + 8.0f + factsHeight + 8.0f + 16.0f + 16.0f + actionsHeight;
        auto head = Col({FixedHeight(14, eyebrow), VGap(8), FixedHeight(titleHeight, title), VGap(8),
                         FixedHeight(20, Row(byRow)), VGap(8),
                         FixedHeight(factsHeight, t3k::Flow(facts, headWidth, 6.0f, t3k::Chip::Height())), VGap(8),
                         FixedHeight(16, stats), VGap(16),
                         FixedHeight(actionsHeight, t3k::Flow(actions, headWidth, 10.0f, 34.0f))});

        Ptr inner;
        float innerHeight = 0.0f;

        if (narrow)
        {
            innerHeight = cover + 14.0f + headHeight;
            inner = Col({FixedHeight(cover, Row({FixedWidth(cover, coverArt), Stretch()})), VGap(14),
                         FixedHeight(headHeight, head)});
        }
        else
        {
            innerHeight = std::max(cover, headHeight);
            inner = Row({FixedWidth(cover, Middle(coverArt)), HGap(26), Middle(FixedHeight(headHeight, head))});
        }

        // The picture behind it all, faint, under a shade darker at the left.
        auto backdrop = std::make_shared<t3k::Painted>(0.0f, 0.0f, [this, tone](const el::context& ctx) {
            auto& cnv = ctx.canvas;
            const auto b = ctx.bounds;
            const auto shade = t3k::HeroShade();

            {
                auto state = cnv.new_state();
                cnv.begin_path();
                cnv.add_round_rect(b, t3k::kRadius2xl);
                cnv.clip();
                cnv.fill_style(shade);
                cnv.fill_rect(b);

                if (const auto picture = RemoteImage(tone.imageUrl))
                {
                    auto faint = cnv.new_group(0.3f);
                    DrawImageCovering(cnv, *picture, b.inset(-40.0f, -40.0f));
                }

                artist::canvas::linear_gradient across{b.top_left(), el::point{b.right, b.top}};
                across.add_color_stop(0.0f, shade);
                across.add_color_stop(1.0f, shade.opacity(shade.alpha * 0.55f));
                cnv.fill_style(across);
                cnv.fill_rect(b);
            }

            cnv.stroke_style(mTheme.Border());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), t3k::kRadius2xl);
        });
        column.push_back(FixedHeight(innerHeight + 2.0f * padY, Over(Pad(padX, padY, padX, padY, inner), backdrop)));
        column.push_back(VGap(18));
    }

    // ── About this tone, and the models (.t3k-page-body) ──
    {
        const float modelsWidth = twoColumns ? std::max(280.0f, (width - 16.0f) / 2.4f) : width;
        const float aboutWidth = twoColumns ? width - 16.0f - modelsWidth : width;
        const float aboutInner = aboutWidth - 36.0f;
        std::vector<Ptr> about{Line(mTheme, Tr("tone3000.aboutThisTone"), 15.0f, Weight::Title, mTheme.Text(), 19.0f),
                               VGap(10)};
        const auto paragraphs = Tone3000DescriptionParagraphs(tone.description);

        if (paragraphs.empty())
        {
            about.push_back(t3k::Muted(mTheme, Tr("tone3000.theCreatorHasNotWritten"), aboutInner));
        }
        else
        {
            auto description =
                std::make_shared<DescriptionView>(mTheme, paragraphs, aboutInner, p.descriptionOpen, openUrl);
            about.push_back(description);

            if (description->Clamped())
            {
                auto more = std::make_shared<t3k::TextLink>(
                    mTheme, p.descriptionOpen ? Tr("common.showLess") : Tr("common.showMore"), 12.0f, mTheme.Accent());
                more->onClick = [this, weakPage = std::weak_ptr(page)] {
                    if (const auto pg = weakPage.lock(); pg && mT3)
                    {
                        pg->descriptionOpen = !pg->descriptionOpen;
                        ++mT3->version;
                        Mark(kPage);
                    }
                };
                about.push_back(VGap(4));
                about.push_back(FixedHeight(20, Row({FixedWidth(more->Width(), more), Stretch()})));
            }
        }

        // Captured gear and tags, each a search kept to the tone's gear.
        for (const auto& [heading, values] : {std::pair{std::string(Tr("common.capturedGear")), tone.makes},
                                              std::pair{std::string(Tr("common.tags")), tone.tags}})
        {
            std::vector<std::pair<float, Ptr>> chips;

            for (const auto& value : values)
            {
                if (value.empty())
                {
                    continue;
                }

                auto chip =
                    std::make_shared<t3k::Chip>(value, t3k::Chip::Look{mTheme.Input(), mTheme.Border(), mTheme.Text(),
                                                                       mTheme.Accent(), 11.0f, Weight::Regular});
                chip->Tooltip(Tr("common.searchFor", {{"value", value}}));
                chip->onClick = [this, value, gear = tone.gear] { SearchTone3000For(value, gear); };
                chips.emplace_back(chip->Width(), chip);
            }

            if (!chips.empty())
            {
                about.push_back(VGap(16));
                about.push_back(SmallHeading(mTheme, heading));
                about.push_back(VGap(8));
                about.push_back(FixedHeight(FlowHeight(chips, aboutInner, 6.0f, t3k::Chip::Height()),
                                            t3k::Flow(chips, aboutInner, 6.0f, t3k::Chip::Height())));
            }
        }

        Ptr aboutCard = Over(Pad(18, 16, 18, 16, Col(about)), CardFace(mTheme));

        // The models (.t3k-page-models): "k of n selected", All and None, and a row for each.
        const bool ir = IsTone3000IrTone(tone);
        const float modelsInner = modelsWidth - 36.0f;
        const std::size_t total = p.models ? p.models->size() : 0;
        std::vector<Ptr> headRow{Middle(Line(mTheme, ir ? Tr("common.irs") : Tr("common.models"), 15.0f, Weight::Title,
                                             mTheme.Text(), 19.0f, true))};

        if (total > 0)
        {
            headRow.push_back(HGap(6));
            headRow.push_back(
                Middle(Line(mTheme, Tr("common.ofSelected", {{"count", p.selected.size()}, {"total", total}}), 11.0f,
                            Weight::Medium, mTheme.TextMuted(), 14.0f)));
        }
        else
        {
            headRow.push_back(Stretch());
        }

        if (total > 1)
        {
            for (const bool all : {true, false})
            {
                auto link = std::make_shared<t3k::TextLink>(mTheme, all ? Tr("common.all") : Tr("common.none"), 12.0f,
                                                            mTheme.Accent());
                link->Disabled(p.importing);
                link->onClick = [this, weakPage = std::weak_ptr(page), all] {
                    const auto pg = weakPage.lock();

                    if (!pg || !pg->models || !mT3)
                    {
                        return;
                    }

                    pg->selected.clear();

                    if (all)
                    {
                        for (const auto& model : *pg->models)
                        {
                            pg->selected.insert(model.id);
                        }
                    }

                    ++mT3->version;
                    Mark(kPage);
                };
                headRow.push_back(HGap(12));
                headRow.push_back(FixedWidth(link->Width(), Middle(link)));
            }
        }

        std::vector<Ptr> models{FixedHeight(20, Row(headRow)), VGap(10)};

        if (!p.modelsError.empty())
        {
            models.push_back(t3k::Muted(mTheme, Tr("tone3000.modelsCouldNotBeLoaded", {{"modelsError", p.modelsError}}),
                                        modelsInner));
        }
        else if (!p.models)
        {
            models.push_back(t3k::Muted(mTheme, Tr("common.loadingModels2"), modelsInner));
        }
        else if (p.models->empty())
        {
            models.push_back(t3k::Muted(mTheme, Tr("tone3000.thisToneHasNoModels"), modelsInner));
        }
        else
        {
            const auto imported = ImportedModelIds(mState, tone, *p.models);
            std::vector<Ptr> rows;

            for (const auto& model : *p.models)
            {
                auto row = std::make_shared<ModelRow>(mTheme, model.name.empty() ? model.id : model.name,
                                                      DescribeTone3000ModelFacts(model), p.selected.count(model.id) > 0,
                                                      imported.count(model.id) > 0);
                row->Enabled(!p.importing);
                row->onClick = [this, weakPage = std::weak_ptr(page), id = model.id] {
                    const auto pg = weakPage.lock();

                    if (!pg || !mT3)
                    {
                        return;
                    }

                    if (!pg->selected.erase(id))
                    {
                        pg->selected.insert(id);
                    }

                    ++mT3->version;
                    Mark(kPage);
                };

                if (!rows.empty())
                {
                    rows.push_back(VGap(2));
                }

                const std::string resType = guitarfx::uiclient::IsTone3000IrTone(p.tone) ? "ir" : "nam";
                const std::string modelName = model.name.empty() ? model.id : model.name;
                auto drag = std::make_shared<DragSource>(row);
                drag->onDrag = [this, tone = p.tone, model, resType, modelName](el::point to, bool done) {
                    ResourceChainDrag payload;
                    payload.kind = ResourceChainDrag::Kind::Tone3000Model;
                    payload.resourceType = resType;
                    payload.tone = tone;
                    payload.model = model;
                    payload.name = modelName;
                    DragResourceToChain(payload, to, done);
                };

                if (!ir && model.architecture == "2")
                {
                    auto similar =
                        std::make_shared<t3k::TextLink>(mTheme, Tr("common.findSimilar"), 11.0f, mTheme.Accent());
                    similar->Tooltip(Tr("tone3000.findSimilarA2CapturesUsing"));
                    similar->onClick = [this, tone = p.tone, model] { FindSimilarTone3000Model(tone, model); };
                    rows.push_back(
                        FixedHeight(kModelRow, Row({drag, HGap(8), FixedWidth(similar->Width(), Middle(similar))})));
                }
                else
                {
                    rows.push_back(drag);
                }
            }

            const float listHeight = static_cast<float>(p.models->size()) * (kModelRow + 2.0f) - 2.0f;

            if (listHeight > kModelListMax)
            {
                models.push_back(FixedHeight(kModelListMax, KeptVScroll(Pad(0, 0, 12, 0, Col(rows)), p.modelScroll)));
            }
            else
            {
                models.push_back(Col(rows));
            }
        }

        Ptr modelsCard = Over(Pad(18, 16, 18, 16, Col(models)), CardFace(mTheme));

        if (twoColumns)
        {
            // align-items: start: each card as tall as what it holds.
            column.push_back(Row({FixedWidth(aboutWidth, Col({aboutCard, std::make_shared<el::element>()})), HGap(16),
                                  FixedWidth(modelsWidth, Col({modelsCard, std::make_shared<el::element>()}))}));
        }
        else
        {
            column.push_back(aboutCard);
            column.push_back(VGap(16));
            column.push_back(modelsCard);
        }
    }

    // ── More from <creator>, Similar tones (.t3k-page-row) ──
    for (const bool similar : {false, true})
    {
        const auto request = Tone3000RowRequestFor(similar ? Tone3000RowKind::Similar : Tone3000RowKind::Creator, tone);
        const auto pick = similar ? PickTone3000SimilarSearch(tone) : std::optional<Tone3000SimilarSearch>();

        if (!request || (similar && !pick))
        {
            continue;
        }

        auto& row = similar ? p.similar : p.creator;

        // The hour's answer, if another page asked the same.
        if (!row.loaded)
        {
            if (const auto cached = b.rows.Find(request->key, now))
            {
                row.tones = Tone3000RowTones(*cached, tone.id);
                row.loaded = row.requested = true;
            }
        }

        std::vector<Ptr> head;
        auto seeAll = std::make_shared<t3k::TextLink>(mTheme, Tr("common.seeAll"), 12.0f, mTheme.Accent());

        if (similar)
        {
            head.push_back(
                Middle(Line(mTheme, Tr("common.similarTones"), 15.0f, Weight::Title, mTheme.Text(), 19.0f, true)));
            head.push_back(HGap(8));
            head.push_back(Middle(Line(mTheme, pick->label, 12.0f, Weight::Regular, mTheme.TextMuted(), 16.0f)));
            seeAll->onClick = [this, query = pick->query, gear = tone.gear] { SearchTone3000For(query, gear); };
        }
        else
        {
            const auto label = Tone3000CreatorLabel(tone);
            head.push_back(FixedWidth(
                20, Middle(std::make_shared<t3k::Painted>(20.0f, 20.0f, [this, tone, label](const el::context& ctx) {
                    t3k::DrawAvatar(ctx.canvas, mTheme, ctx.bounds, RemoteImage(tone.creatorAvatarUrl), label);
                }))));
            head.push_back(HGap(8));
            head.push_back(Middle(
                Line(mTheme, Tr("common.moreFrom", {{"label", label}}), 15.0f, Weight::Title, mTheme.Text(), 19.0f)));
            seeAll->onClick = [this, username = Tone3000CreatorUsername(tone), label] {
                BrowseTone3000Creator(username, label);
            };
        }

        head.push_back(HGap(12));
        head.push_back(FixedWidth(seeAll->Width(), Middle(seeAll)));
        column.push_back(VGap(18));
        column.push_back(FixedHeight(22, Row(head)));
        column.push_back(VGap(10));

        const auto muted = [this, width](const std::string& text) {
            return FixedHeight(60, Col({t3k::Muted(mTheme, text, width), std::make_shared<el::element>()}));
        };

        if (!row.loaded)
        {
            // Asked for once it is first drawn: scrolled to, as the web UI's IntersectionObserver.
            auto loading = std::make_shared<t3k::Painted>(
                0.0f, 60.0f,
                [this, similar, weakPage = std::weak_ptr(page),
                 posted = std::make_shared<bool>(false)](const el::context& ctx) {
                    FillText(ctx.canvas, Tr("common.loading"), Font(Weight::Regular).size(12.0f), mTheme.TextMuted(),
                             el::rect{ctx.bounds.left, ctx.bounds.top, ctx.bounds.right, ctx.bounds.top + 16.0f},
                             HAlign::Left);

                    if (!*posted)
                    {
                        *posted = true;
                        mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), weakPage, similar] {
                            const auto pg = weakPage.lock();

                            if (alive.lock() && pg && mT3 && !mT3->pages.empty() && mT3->pages.back() == pg)
                            {
                                LoadTone3000PageRow(similar);
                            }
                        });
                    }
                });
            column.push_back(loading);
        }
        else if (!row.message.empty())
        {
            column.push_back(muted(row.message));
        }
        else if (row.tones.empty())
        {
            column.push_back(
                muted(similar ? Tr("tone3000.nothingSimilarFound") : Tr("tone3000.nothingElseFromThisCreator")));
        }
        else
        {
            std::vector<Ptr> posters;

            for (const auto& other : row.tones)
            {
                const bool owned = Tone3000ToneImportStatus(mState, other).kind != Tone3000ImportStatus::Kind::None;
                auto poster = std::make_shared<t3k::PaintedButton>(
                    kPosterWidth, kPosterHeight, TitleOf(other),
                    [this, other, owned](const el::context& ctx, bool hover) {
                        auto& cnv = ctx.canvas;
                        // It rises 2 px under the pointer (.t3k-poster:hover).
                        const auto r = el::rect{ctx.bounds.left, ctx.bounds.top + (hover ? 0.0f : 2.0f),
                                                ctx.bounds.right, ctx.bounds.bottom - (hover ? 2.0f : 0.0f)}
                                           .inset(0.5f, 0.5f);

                        {
                            auto state = cnv.new_state();
                            cnv.begin_path();
                            cnv.add_round_rect(r, t3k::kRadiusXl);
                            cnv.clip();
                            cnv.fill_style(mTheme.Card());
                            cnv.fill_rect(r);
                            t3k::DrawPicture(cnv, mTheme, el::rect{r.left, r.top, r.right, r.top + 110.0f}, 0.0f,
                                             RemoteImage(other.imageUrl), Tone3000Initials(other.title), 24.0f);
                        }

                        cnv.stroke_style(hover ? mTheme.Accent() : mTheme.Border());
                        cnv.line_width(1.0f);
                        cnv.stroke_round_rect(r, t3k::kRadiusXl);

                        if (owned)
                        {
                            const el::rect badge{r.right - 26.0f, r.top + 6.0f, r.right - 6.0f, r.top + 26.0f};
                            cnv.fill_style(mTheme.Success());
                            cnv.fill_round_rect(badge, 10.0f);
                            FillText(cnv, kTick, Font(Weight::Title).size(11.0f), mTheme.OnAccent(), badge,
                                     HAlign::Centre);
                        }

                        const auto titleFont = Font(Weight::Title).size(12.0f);
                        float y = r.top + 110.0f + 8.0f;

                        for (const auto& line : WrapLines(cnv, TitleOf(other), titleFont, r.width() - 20.0f, 2))
                        {
                            FillText(cnv, line, titleFont, mTheme.Text(),
                                     el::rect{r.left + 10.0f, y, r.right - 10.0f, y + 16.0f}, HAlign::Left);
                            y += 16.0f;
                        }

                        const auto metaFont = Font(Weight::Regular).size(10.0f);
                        const auto meta = DescribeTone3000Gear(other.gear) + kDot + kDown + " " +
                                          FormatCompactCount(std::max<std::int64_t>(0, other.downloads));
                        FillText(cnv, Ellipsize(cnv, meta, metaFont, r.width() - 20.0f), metaFont, mTheme.TextMuted(),
                                 el::rect{r.left + 10.0f, r.bottom - 23.0f, r.right - 10.0f, r.bottom - 10.0f},
                                 HAlign::Left);
                    });
                poster->Tooltip(TitleOf(other));
                poster->onClick = [this, other] { OpenTone3000TonePage(other); };

                if (!posters.empty())
                {
                    posters.push_back(HGap(kPosterGap));
                }

                posters.push_back(FixedWidth(kPosterWidth, poster));
            }

            const float stripWidth = static_cast<float>(row.tones.size()) * kPosterWidth +
                                     static_cast<float>(row.tones.size() - 1) * kPosterGap;
            column.push_back(
                FixedHeight(kPosterHeight + 8.0f,
                            MakeScroller(Pad(0, 0, 0, 8, FixedWidth(stripWidth, Row(posters))), el::no_vscroll)));
        }
    }

    // It keeps its place across a rebuild; a page opened starts at the top, and Back returns to
    // where the page under it was.
    auto scroller = KeptVScroll(Pad(0, 0, 14, 12, Col(column)), b.pageScroll);

    if (const auto port = b.pageScroll.lock(); port && b.pageScrollTo)
    {
        port->valign(*b.pageScrollTo);
        b.pageScrollTo.reset();
    }

    return scroller;
}
} // namespace nanoq::ui
