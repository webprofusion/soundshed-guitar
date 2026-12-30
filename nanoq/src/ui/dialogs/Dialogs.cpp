// What floats over the page: a pop-up list, a text prompt and a confirmation (the effect picker is
// chain/EffectPicker.cpp's), over a dimmed view, or as a page of a small layout (DialogParts::page). A
// tap outside, or a choice, closes it. What may be open over what is OverlayStack.cpp's.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"
#include "ui/input/AccessBridge.h"
#include "ui/UiText.h"

#include <algorithm>
#include <chrono>
#include <utility>

namespace nanoq::ui
{
namespace
{
/// A page's one line takes lower buttons than a footer, and the same ones serve both.
void SetButtonHeights(const std::vector<Ptr>& actions, float height)
{
    for (const auto& action : actions)
    {
        if (const auto button = std::dynamic_pointer_cast<Button>(action))
        {
            button->Height(height);
        }
    }
}
} // namespace

void Shell::ApplyElementsTheme()
{
    // Elements draws its own text boxes and scroll bars from one process-wide theme.
    auto t = el::get_theme();
    t.text_box_font = Font(Weight::Regular).size(metrics::kTextSize);
    t.text_box_font_color = mTheme.Text();
    t.text_box_hilite_color = mTheme.Accent().opacity(0.35f);
    t.text_box_caret_color = mTheme.Accent();
    t.inactive_font_color = mTheme.TextMuted();
    t.frame_color = mTheme.BorderStrong();
    t.frame_hilite_color = mTheme.Accent();
    t.scrollbar_color = mTheme.TextMuted().opacity(0.45f);
    t.scrollbar_width = 7.0f;
    t.panel_color = mTheme.Panel();
    el::set_theme(t);
}

Ptr Shell::PlaceCard(Ptr panel, float width, float height, std::function<float()> liveHeight)
{
    auto face = Over(std::move(panel), el::share(Surface(mTheme.Elevated(), mTheme.BorderStrong(), 12.0f)));
    // Expand: a column is only as wide as its narrowest row allows, and a row of fixed-size
    // buttons allows little; the dialog's width is the one given.
    auto card =
        liveHeight ? LiveHeight([height, liveHeight = std::move(liveHeight)] { return std::min(height, liveHeight()); },
                                Expand(face))
                   : FixedHeight(height, Expand(face));
    auto centred = el::share(el::align_center(el::align_middle(el::hold_any(FixedWidth(width, card)))));
    return Over(centred, el::share(Backdrop([this] { CancelOverlay(); })));
}

Ptr Shell::BuildDialogCard(DialogParts parts)
{
    // The header: the title, anything the dialog adds there, and the close cross.
    auto title = std::make_shared<Text>(mTheme, parts.title, 16.0f, Weight::Title);
    title->Colour(mTheme.ModalText());
    auto close = std::make_shared<CloseCross>(mTheme);
    close->onClick = [this] { CancelOverlay(); };
    std::vector<Ptr> header{Stretch(title)};

    for (auto& extra : parts.headerExtras)
    {
        header.push_back(HGap(12));
        header.push_back(Middle(std::move(extra)));
    }

    header.push_back(HGap(10));
    header.push_back(close);
    // Middle: a fixed height is no taller than what it holds allows, and a row of text is short.
    std::vector<Ptr> column{FixedHeight(kDialogHeaderHeight, Pad(20, 0, 12, 0, Middle(Row(header))))};

    const auto view = ViewSize();
    const float footer = parts.actions.empty() && !parts.footerLeft ? 0.0f : kDialogFooterHeight;
    // A short window (800x480) keeps 8 px round a tall dialog rather than 20: a list or a form
    // shows a row more.
    const float height = std::min(parts.height, std::max(200.0f, view.y - (view.y < 560.0f ? 16.0f : 40.0f)));
    const float width = std::min(parts.width, std::max(280.0f, view.x - 32.0f));
    Ptr body = Pad(parts.padX, parts.padY, parts.padX, parts.padY, std::move(parts.body));

    // A window too short for the dialog scrolls its body under the header; a body that fills
    // the dialog scrolls in itself.
    const bool scrolls = (height < parts.height || parts.fitsBody) && !parts.stretch;
    std::function<float()> liveHeight;

    if (parts.fitsBody)
    {
        auto note = std::make_shared<float>(0.0f);
        body = std::make_shared<NotedHeightElement>(note, std::move(body));
        liveHeight = [note, footer] { return kDialogHeaderHeight + footer + *note; };
    }

    if (scrolls)
    {
        body = VScroll(body);
    }

    column.push_back(body);

    // Takes any height the body leaves, so the card fills the dialog and the footer sits at its
    // foot: a column of fixed rows is otherwise only as tall as its rows. Not beside a body that
    // scrolls: that one takes the height itself, and the two would share it, leaving the body
    // half the dialog to scroll in over an empty half.
    if (!parts.stretch && !scrolls)
    {
        column.push_back(std::make_shared<el::element>());
    }

    if (footer > 0.0f)
    {
        SetButtonHeights(parts.actions, metrics::kRowHeight);
        std::vector<Ptr> row{parts.footerLeft ? Stretch(Middle(std::move(parts.footerLeft))) : Stretch()};

        for (auto& action : parts.actions)
        {
            row.push_back(HGap(12));
            row.push_back(Middle(std::move(action)));
        }

        column.push_back(FixedHeight(footer, Pad(20, 0, 20, 0, Row(row))));
    }

    return PlaceCard(Over(Col(column), std::make_shared<DialogFace>(mTheme, footer)), width, height,
                     std::move(liveHeight));
}

Ptr Shell::BuildDialogPageBar(const std::string& title, std::vector<Ptr> controls)
{
    auto name = std::make_shared<Text>(mTheme, title, 14.0f, Weight::Title);
    name->Colour(mTheme.ModalText()).AccessHeading(1);
    std::vector<Ptr> row{HGap(kDialogPagePadX), Stretch(Middle(name))};

    for (auto& control : controls)
    {
        row.push_back(HGap(8));
        row.push_back(Middle(std::move(control)));
    }

    auto close = BarIcon("ui-close", Tr("common.close"));
    close->onClick = [this] { CancelOverlay(); };
    row.insert(row.end(), {HGap(8), Middle(close), HGap(10)});
    return Col({FixedHeight(PageBarHeight(false) - 1.0f, Row(row)),
                FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>()))});
}

Ptr Shell::PlacePage(Ptr content)
{
    // Its face takes every click the content does not, so nothing under it hears one.
    auto face = Over(Dressed(mTheme, mTheme.Background(), &Backdrops::main, std::make_shared<el::element>()),
                     el::share(Surface(mTheme.Background(), mTheme.Background(), 0.0f)));
    return std::make_shared<PlacedElement>([this](const el::rect&) { return PageArea(); },
                                           Over(Expand(std::move(content)), face));
}

Ptr Shell::BuildDialogPage(DialogParts parts, std::weak_ptr<el::port_base>& scroll)
{
    const bool actions = !parts.actions.empty() || parts.footerLeft;
    const bool inBar = actions && LowPage();
    auto controls = std::move(parts.headerExtras);

    if (inBar)
    {
        if (parts.footerLeft)
        {
            controls.push_back(std::move(parts.footerLeft));
        }

        SetButtonHeights(parts.actions, kDialogPageBarButton);

        for (auto& action : parts.actions)
        {
            controls.push_back(std::move(action));
        }
    }

    const float padX = std::min(parts.padX, kDialogPagePadX), padY = std::min(parts.padY, 10.0f);
    Ptr body = Pad(padX, padY, padX, padY, std::move(parts.body));

    if (!parts.stretch)
    {
        body = KeptVScroll(body, scroll);
    }

    std::vector<Ptr> column{BuildDialogPageBar(parts.title, std::move(controls)), Yielding(body)};

    if (actions && !inBar)
    {
        SetButtonHeights(parts.actions, metrics::kRowHeight);
        std::vector<Ptr> row{parts.footerLeft ? Stretch(Middle(std::move(parts.footerLeft))) : Stretch()};

        for (auto& action : parts.actions)
        {
            row.push_back(HGap(8));
            row.push_back(Middle(std::move(action)));
        }

        column.push_back(FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>())));
        column.push_back(FixedHeight(kDialogPageFooterHeight, Pad(kDialogPagePadX, 0, kDialogPagePadX, 0, Row(row))));
    }

    return PlacePage(Col(column));
}

void Shell::ShowDialog(DialogParts parts)
{
    auto cancel = parts.onClose; // the cross, Esc and a tap outside
    const auto title = parts.title, description = parts.description, page = parts.page;

    if (page.empty())
    {
        AddOverlay(KeyLayer(BuildDialogCard(std::move(parts))));
    }
    else
    {
        // The same body, with what was typed in it, in the dialog's frame or the page's.
        ShowPageDialog(page, [parts = std::move(parts)] { return parts; });
    }

    mOverlayCancel = std::move(cancel);
    NameOverlay(title, description);
}

void Shell::NameOverlay(const std::string& title, const std::string& description)
{
    // Told to a screen reader as a dialog with its title and message (role=dialog).
    if (auto* router = dynamic_cast<KeyRouter*>(mOverlay.get()))
    {
        router->accessKind = KeyRouter::AccessKind::Dialog;
        router->accessTitle = title;
        router->accessDescription = description;
    }
}

std::shared_ptr<Button> Shell::DialogButton(const std::string& label, std::function<void()> onClick, bool primary)
{
    auto button = std::make_shared<Button>(mTheme, label, std::move(onClick),
                                           primary ? Button::Style::Primary : Button::Style::Plain);
    button->MinWidth(88);
    return button;
}

void Shell::NeedsName(const std::shared_ptr<el::basic_input_box>& box, const std::shared_ptr<Button>& button)
{
    const auto named = [](std::string_view text) { return text.find_first_not_of(" \t") != std::string_view::npos; };
    button->Enabled(named(box->get_utf8()));
    box->on_text = [this, named, before = std::move(box->on_text),
                    weak = std::weak_ptr<Button>(button)](std::string_view text) {
        if (const auto b = weak.lock())
        {
            b->Enabled(named(text));
            mSession.Repaint(*b);
        }

        if (before)
        {
            before(text);
        }
    };
}

void Shell::ShowBar(const SlotPtr& slot, Ptr bar)
{
    auto& view = mSession.View();
    view.post([&view, slot, bar = std::move(bar)] {
        Fill(*slot, bar ? bar : std::make_shared<NoHit>());
        view.layout();
        view.refresh();
    });
}

void Shell::RemoveLayer(Ptr layer)
{
    if (!layer)
    {
        return;
    }

    // Removing it from inside one of its own click handlers would pull it out from under the
    // event that is still being delivered, so it goes once that event is done: in one posted
    // step, which keeps it ahead of a layer the same handler adds (a dialog opened from the
    // Controls strip replaces it). Elements' view::remove posts its own step, so the new layer
    // went in first; and it keeps the focus index only when the layer it takes out had the
    // focus, so taking out one below the focused layer left the index one past it, and the next
    // key was delivered past the end of the layers.
    // Until then it is closed in every other way: it draws nothing and takes no input, so a
    // second click or a paint in the gap never reaches what its controls point at, which closing
    // let go (found by nanoq/tools/stress-ui.ps1 under ASan: the effect picker's freed state).
    if (auto* router = dynamic_cast<KeyRouter*>(layer.get()))
    {
        router->Retire();
    }

    auto& view = mSession.View();
    view.post([&view, layer] {
        auto& layers = view.content();
        const auto found = std::find(layers.begin(), layers.end(), layer);

        if (found == layers.end())
        {
            return;
        }

        const auto index = static_cast<int>(found - layers.begin());

        if (layers.focus_index() == index)
        {
            view.relinquish_focus();
        }

        const int focus = layers.focus_index();
        layers.erase(found);

        if (focus > index)
        {
            layers.focus(static_cast<std::size_t>(focus - 1));
        }

        view.layout();
        view.refresh();
    });
}

namespace
{
float DialogWidth(const el::extent& view, float wanted)
{
    return std::min(wanted, std::max(240.0f, view.x - 48.0f));
}
} // namespace

void Shell::OpenMenu(const std::string& title, std::vector<MenuItem> items)
{
    std::vector<Ptr> rows;

    for (auto& item : items)
    {
        auto choose = item.onChoose;
        auto row = std::make_shared<ListRow>(mTheme, item.label, item.detail, item.selected, item.heading || !choose,
                                             [this, choose] {
                                                 // Close first: the choice may open another dialog.
                                                 CloseOverlay();

                                                 if (choose)
                                                 {
                                                     choose();
                                                 }
                                             });

        if (!item.icon.empty())
        {
            row->Icon(&mIcons, item.icon, item.tint != 0 ? Theme::Argb(item.tint) : mTheme.TextSecondary());
        }

        rows.push_back(row);
    }

    const auto view = ViewSize();
    const float wanted = kDialogHeaderHeight + 20.0f + static_cast<float>(items.size()) * metrics::kRowHeight;
    const float height = std::clamp(wanted, 140.0f, std::max(140.0f, view.y - 80.0f));
    ShowDialog({.title = title,
                .body = VScroll(Col(rows)),
                .width = DialogWidth(view, 420.0f),
                .height = height,
                .padX = 10.0f,
                .padY = 10.0f,
                // The list scrolls in itself: it takes the whole body, or it shares it with the
                // filler under it and scrolls in half the dialog over an empty half.
                .stretch = true});
}

void Shell::OpenPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                       std::function<void(const std::string&)> onSubmit)
{
    OpenPrompt(title, initial, confirmLabel, PromptOptions{}, std::move(onSubmit));
}

void Shell::OpenPrompt(const std::string& title, const std::string& initial, const std::string& confirmLabel,
                       PromptOptions options, std::function<void(const std::string&)> onSubmit)
{
    const float width = DialogWidth(ViewSize(), 420.0f);
    std::vector<Ptr> rows;
    float bodyHeight = 0.0f;

    // What to enter, over the field (the web's prompt message).
    if (!options.message.empty())
    {
        auto message = std::make_shared<Paragraph>(mTheme, options.message, width - 40.0f, metrics::kTextSize);
        message->Colour(mTheme.ModalTextSecondary());
        bodyHeight += message->Height() + 8.0f;
        rows.push_back(message);
        rows.push_back(VGap(8));
    }

    // One line, or several in a box that scrolls; either starts with its text selected, so
    // typing replaces it (the web's field.select()).
    std::function<std::string()> read;
    std::shared_ptr<el::basic_input_box> line; // Enter there is OK, once OK is made

    if (options.multiline)
    {
        auto box = el::share(el::basic_text_box{initial, Font(Weight::Regular)});
        box->select_all();
        read = [box] { return box->get_utf8(); };
        auto field = VScroll(el::share(el::margin(el::rect{10.0f, 8.0f, 10.0f, 8.0f}, el::hold(box))));
        rows.push_back(FixedHeight(110, Rounded(mTheme.Tertiary(), 3.0f, field)));
        bodyHeight += 110.0f;
    }
    else
    {
        auto [boxElement, box] = TextField(options.placeholder, Font(Weight::Regular));
        box->set_text(initial);
        box->select_all();
        read = [weak = std::weak_ptr<el::basic_input_box>(box)] {
            const auto b = weak.lock();
            return b ? b->get_utf8() : std::string();
        };
        box->on_escape = [this] { DismissOverlay(); };
        // Named from the prompt's title, as the web's field labelled by its heading.
        rows.push_back(FixedHeight(40, Labelled(title, boxElement)));
        bodyHeight += 40.0f;
        line = box;

        if (!options.suggestedTags.empty())
        {
            // A click adds the tag to what is typed, as one more of a comma-separated list.
            auto suggested = MakeSuggestedTags(
                mTheme, mSession.View(), options.suggestedTags, width - 40.0f, mTheme.ModalTextMuted(),
                [weak = std::weak_ptr<el::basic_input_box>(box)](const std::string& tag) {
                    if (const auto b = weak.lock())
                    {
                        auto text = b->get_utf8();
                        const auto last = text.find_last_not_of(" \t");
                        const bool open = last == std::string::npos || text[last] == ',';
                        b->set_text(text + (open ? (text.empty() || text.back() == ' ' ? "" : " ") : ", ") + tag);

                        if (b->on_text)
                        {
                            b->on_text(b->get_utf8());
                        }
                    }
                });
            rows.push_back(VGap(4));
            rows.push_back(FixedHeight(suggested.height, suggested.slot));
            bodyHeight += 4.0f + suggested.height;
        }
    }

    rows.push_back(Stretch());

    auto submit = [this, read, allowEmpty = options.allowEmpty, multiline = options.multiline, onSubmit] {
        auto text = read();

        // Trim: a name that is only spaces is no name. Several lines keep their own breaks.
        const char* blank = multiline ? " \t\r\n" : " \t";
        const auto first = text.find_first_not_of(blank);
        const auto last = text.find_last_not_of(blank);
        text = first == std::string::npos ? std::string() : text.substr(first, last - first + 1);

        if (text.empty() && !allowEmpty)
        {
            return;
        }

        DismissOverlay();
        onSubmit(text);
    };
    auto confirm = DialogButton(confirmLabel, submit, true);

    if (line)
    {
        if (!options.allowEmpty)
        {
            NeedsName(line, confirm);
        }

        line->on_enter = [submit](std::string_view) {
            submit();
            return true;
        };
    }

    mNextOverlayInterrupts = true;
    ShowDialog({.title = title,
                .body = Col(rows),
                .actions = {DialogButton(
                                Tr("common.cancel"), [this] { DismissOverlay(); }, false),
                            confirm},
                .width = width,
                .height = kDialogHeaderHeight + kDialogFooterHeight + 36.0f + bodyHeight,
                .description = options.message});
}

namespace
{
/// The height a dialog of text takes: its lines, but no less than two.
float TextDialogHeight(const Paragraph& body)
{
    return kDialogHeaderHeight + kDialogFooterHeight + 36.0f + std::max(50.0f, body.Height());
}
} // namespace

void Shell::OpenConfirm(const std::string& title, const std::string& detail, const std::string& confirmLabel,
                        std::function<void()> onYes, const std::string& cancelLabel, std::function<void()> onNo,
                        bool aside)
{
    ShowQuestion(title, detail, DialogButton(confirmLabel, {}, true), std::move(onYes), cancelLabel, std::move(onNo),
                 aside);
}

void Shell::OpenDelete(const std::string& title, const std::string& question, std::function<void()> onYes,
                       const std::string& confirmLabel, bool aside)
{
    auto button = DialogButton(confirmLabel, {}, true);
    button->FillColour(mTheme.Error());
    ShowQuestion(title, question, std::move(button), std::move(onYes), Tr("common.cancel"), {}, aside);
}

void Shell::ShowQuestion(const std::string& title, const std::string& detail, std::shared_ptr<Button> confirm,
                         std::function<void()> onYes, const std::string& cancelLabel, std::function<void()> onNo,
                         bool aside)
{
    // As tall as its text; a window too short for it scrolls it (ShowDialog).
    const float width = DialogWidth(ViewSize(), 460.0f);
    auto body = std::make_shared<Paragraph>(mTheme, detail, width - 40.0f, metrics::kTextSize);
    body->Colour(mTheme.ModalTextSecondary());
    confirm->OnClick([this, onYes, aside] {
        // Not the dialog's own question: what the user was doing there stays as it was.
        if (aside)
        {
            DismissOverlay();
        }
        else
        {
            CloseOverlay();
        }

        onYes();
    });
    // The cancel button's own answer, when it has one (the cross and Esc only close).
    auto no = [this, onNo] {
        DismissOverlay();

        if (onNo)
        {
            onNo();
        }
    };
    mNextOverlayInterrupts = true;
    ShowDialog({.title = title,
                .body = Col({body, Stretch()}),
                .actions = {DialogButton(cancelLabel, no, false), std::move(confirm)},
                .width = width,
                .height = TextDialogHeight(*body),
                .description = detail});
}

void Shell::OpenAside(std::function<void()> open)
{
    if (mOverlayKind.belongs || !mWaitingAsides.empty())
    {
        mWaitingAsides.push_back(std::move(open));
        return;
    }

    open();
}

void Shell::OpenAlert(const std::string& title, const std::string& message, std::function<void()> onClose)
{
    const float width = DialogWidth(ViewSize(), 460.0f);
    auto body = std::make_shared<Paragraph>(mTheme, message, width - 40.0f, metrics::kTextSize);
    body->Colour(mTheme.ModalTextSecondary());
    // OK, the cross, Esc and a tap outside all close it and go on.
    auto done = [this, onClose] {
        DismissOverlay();

        if (onClose)
        {
            onClose();
        }
    };
    mNextOverlayInterrupts = true;
    ShowDialog({.title = title,
                .body = Col({body, Stretch()}),
                .actions = {DialogButton(Tr("common.ok"), done, true)},
                .width = width,
                .height = TextDialogHeight(*body),
                .onClose = done,
                .description = message});
}

void Shell::ShowToast(const std::string& title, const std::string& detail, bool isError, ToastAction action)
{
    auto& view = mSession.View();

    // A save that failed leaves the player where they are, with their changes.
    if (isError)
    {
        mKeptChanges.reset();
        mOnceSaved.reset();
    }

    if (mToast)
    {
        RemoveLayer(std::exchange(mToast, nullptr));
    }

    // At the bottom, centred, above the transport bar, or above the on-screen keyboard. It takes
    // no clicks but its button's.
    // Over the audition bar, which waits in the same place.
    const float above = mKeyboard && mKeyboard->Showing() ? OnScreenKeyboard::PanelHeight(ViewSize().y) + 8.0f
                                                          : (mAuditionBar ? 120.0f : 64.0f);
    std::shared_ptr<Button> button;
    float actionRoom = 0.0f;

    if (action.run)
    {
        button = DialogButton(
            action.label,
            [this, run = std::move(action.run)] {
                if (mToast)
                {
                    RemoveLayer(std::exchange(mToast, nullptr));
                }

                run();
            },
            false);
        actionRoom = 100.0f;
    }

    Ptr toast = std::make_shared<Toast>(mTheme, title, detail, isError, actionRoom);

    if (button)
    {
        toast = Over(Pad(0, 0, 10, 0, Row({Stretch(), Middle(FixedHeight(metrics::Hit(30.0f), button))})), toast);
    }

    // Said too, as the web's toast region (aria-live): an error at once.
    AccessBridge::Announce(detail.empty() ? title : title + ". " + detail, isError);
    mToast = el::share(el::align_bottom(el::align_center(el::margin({0.0f, 0.0f, 0.0f, above}, el::hold_any(toast)))));
    view.add(mToast, false);

    view.post(std::chrono::seconds(isError || button ? 8 : 4), [&view, shown = mToast, alive = mAlive, this] {
        if (!*alive)
        {
            return;
        }

        RemoveLayer(shown);

        if (mToast == shown)
        {
            mToast = nullptr;
        }
    });
}
} // namespace nanoq::ui
