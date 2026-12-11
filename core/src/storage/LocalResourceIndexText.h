#pragma once

/**
 * LocalResourceIndexText.h — the text half of an index search: what SQL can rule out first, and
 * the strings a metadata column is matched on. Internal to the index.
 */

#include <string>
#include <vector>

namespace guitarfx::storage::index_detail
{
struct TextSearch
{
    /// What a match contains, lower case. Empty when there is no text search.
    std::string lower;
    /// A LIKE pattern (escaped with a backslash) for each word that SQL can test first.
    std::vector<std::string> likePatterns;
};

/// A match is the whole text found in an entry's fields joined by single spaces, so every word
/// of it lies inside one field, and SQL can drop the entries that lack a word anywhere. That
/// holds for the JSON columns too as long as the word reads the same stored as it does parsed:
/// a word with a character JSON escapes is left to the in-memory match.
[[nodiscard]] TextSearch MakeTextSearch(const std::string& text);

/// The text a search matches a metadata column on: " <value>" for each string directly inside
/// the stored object, in key order. Nothing when it is not an object.
void AppendJsonStrings(const std::string& raw, std::string& out);
} // namespace guitarfx::storage::index_detail
