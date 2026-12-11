/**
 * LocalResourceIndexText.cpp — see LocalResourceIndexText.h.
 */

#include "storage/LocalResourceIndexText.h"

#include "storage/LocalResourceIndexInternal.h"

#include <algorithm>
#include <optional>
#include <string_view>
#include <utility>

namespace guitarfx::storage::index_detail
{
namespace
{
/// The most words of a text search that become LIKE terms, and the longest word that does. A
/// word left out only means more candidates are checked in memory.
constexpr std::size_t kMaxLikeTerms = 8;
constexpr std::size_t kMaxLikeTermBytes = 200;

/// Collects the string values directly inside a JSON object without building the document. A
/// key given twice keeps its last value, as parsing into an object does.
class TopLevelStrings final : public nlohmann::json::json_sax_t
{
  public:
    bool null() override
    {
        return Other();
    }

    bool boolean(bool) override
    {
        return Other();
    }

    bool number_integer(number_integer_t) override
    {
        return Other();
    }

    bool number_unsigned(number_unsigned_t) override
    {
        return Other();
    }

    bool number_float(number_float_t, const string_t&) override
    {
        return Other();
    }

    bool binary(binary_t&) override
    {
        return Other();
    }

    bool string(string_t& value) override
    {
        if (AtTopLevel())
        {
            Set(value);
        }

        return true;
    }

    bool start_object(std::size_t) override
    {
        if (mDepth == 0)
        {
            mRootIsObject = true;
        }

        Other();
        ++mDepth;
        return true;
    }

    bool key(string_t& name) override
    {
        if (mDepth == 1)
        {
            mKey = name;
        }

        return true;
    }

    bool end_object() override
    {
        --mDepth;
        return true;
    }

    bool start_array(std::size_t) override
    {
        Other();
        ++mDepth;
        return true;
    }

    bool end_array() override
    {
        --mDepth;
        return true;
    }

    bool parse_error(std::size_t, const std::string&, const nlohmann::json::exception&) override
    {
        return false;
    }

    /// Appends " <value>" for each string, in key order.
    void AppendTo(std::string& out)
    {
        std::sort(mItems.begin(), mItems.end(), [](const auto& a, const auto& b) { return a.first < b.first; });

        for (const auto& [name, value] : mItems)
        {
            if (value)
            {
                out += ' ';
                out += *value;
            }
        }
    }

  private:
    [[nodiscard]] bool AtTopLevel() const
    {
        return mRootIsObject && mDepth == 1;
    }

    bool Other()
    {
        if (AtTopLevel())
        {
            Set(std::nullopt);
        }

        return true;
    }

    void Set(std::optional<std::string> value)
    {
        for (auto& item : mItems)
        {
            if (item.first == mKey)
            {
                item.second = std::move(value);
                return;
            }
        }

        mItems.emplace_back(mKey, std::move(value));
    }

    int mDepth = 0;
    bool mRootIsObject = false;
    std::string mKey;
    std::vector<std::pair<std::string, std::optional<std::string>>> mItems;
};
} // namespace

void AppendJsonStrings(const std::string& raw, std::string& out)
{
    if (raw.empty() || raw == "{}")
    {
        return;
    }

    TopLevelStrings strings;

    if (nlohmann::json::sax_parse(raw, &strings))
    {
        strings.AppendTo(out);
    }
}

TextSearch MakeTextSearch(const std::string& text)
{
    TextSearch search;
    search.lower = LowerAsciiStr(TrimStr(text));
    std::size_t start = 0;

    while (start < search.lower.size() && search.likePatterns.size() < kMaxLikeTerms)
    {
        const std::size_t end = std::min(search.lower.find(' ', start), search.lower.size());
        const std::string_view word(search.lower.data() + start, end - start);
        start = end + 1;
        const bool storedAsRead =
            std::none_of(word.begin(), word.end(), [](unsigned char c) { return c < 0x20 || c == '"' || c == '\\'; });

        if (word.empty() || word.size() > kMaxLikeTermBytes || !storedAsRead)
        {
            continue;
        }

        std::string pattern = "%";

        for (const char c : word)
        {
            if (c == '%' || c == '_')
            {
                pattern += '\\';
            }

            pattern += c;
        }

        pattern += '%';
        search.likePatterns.push_back(std::move(pattern));
    }

    return search;
}
} // namespace guitarfx::storage::index_detail
