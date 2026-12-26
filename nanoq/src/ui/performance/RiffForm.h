#pragma once
// What a riff is saved with: its title, favourite, categories, tags, notes and preset. New riff,
// Import riff and Edit riff show the same fields, over one draft (RiffForm.cpp).

#include "ui/performance/RiffEditHelpers.h"
#include "ui/widgets/Layout.h"

#include <functional>
#include <memory>
#include <vector>

namespace nanoq::ui
{
struct RiffForm
{
    std::shared_ptr<riff_edit_detail::RiffEditDraft> draft; // follows the fields as they change
    std::vector<Ptr> rows;                                  // one under the other
    std::function<void()> changed;                          // after a field changed the draft
    std::function<void()> cancel;                           // Escape in a field
    std::function<void()> syncPreset;                       // shows the draft's preset
    /// Takes in a category or tag typed but not added yet.
    std::function<void()> collect;
};

namespace riff_edit_detail
{
/// Whether saving the draft would change anything the riff was opened with.
[[nodiscard]] inline bool SameRiffDraft(const RiffEditDraft& a, const RiffEditDraft& b)
{
    return a.title == b.title && a.categories == b.categories && a.tags == b.tags && a.notes == b.notes &&
           a.favorite == b.favorite && a.used == b.used && a.usedSongTitle == b.usedSongTitle &&
           a.tempoBpm == b.tempoBpm && a.timeSigNum == b.timeSigNum && a.timeSigDen == b.timeSigDen &&
           a.click == b.click && a.beatPattern == b.beatPattern && a.presetId == b.presetId &&
           a.trimDirty == b.trimDirty;
}
} // namespace riff_edit_detail
} // namespace nanoq::ui
