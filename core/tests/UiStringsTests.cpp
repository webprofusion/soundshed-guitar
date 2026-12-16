/**
 * UiStringsTests.cpp - The native UIs' text lookup (i18n/Strings.h), held to the cases the web
 * UI's i18n.ts and Rune's i18n.rs are checked against (core/ui/data/strings/cases.json).
 */

#include "i18n/Strings.h"

#include <nlohmann/json.hpp>

#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

namespace ui = guitarfx;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << std::endl;
        ++gFailures;
    }
}

void ExpectText(const std::string& got, const std::string& wanted, const std::string& what)
{
    Expect(got == wanted, what + ": \"" + got + "\" should be \"" + wanted + "\"");
}

void TestSharedCases()
{
    std::ifstream file(std::filesystem::path(GUITARFX_UI_DIR) / "data/strings/cases.json");
    const auto data = nlohmann::json::parse(file);

    for (const auto& item : data["cases"])
    {
        const auto key = item["key"].get<std::string>();
        std::string one;
        std::string other = key; // a key the catalogue lacks shows as itself

        if (const auto found = data["strings"].find(key); found != data["strings"].end())
        {
            one = found->is_object() ? (*found)["one"].get<std::string>() : std::string();
            other = found->is_object() ? (*found)["other"].get<std::string>() : found->get<std::string>();
        }

        const auto& given = item["args"];
        std::vector<ui::TrArg> args;

        for (auto it = given.begin(); it != given.end(); ++it)
        {
            if (it->is_number_integer())
            {
                args.emplace_back(it.key().c_str(), it->get<int>());
            }
            else
            {
                args.emplace_back(it.key().c_str(), it->get<std::string>());
            }
        }

        const ui::StringEntry entry{key.c_str(), one.empty() ? nullptr : one.c_str(), other.c_str()};
        ExpectText(ui::FormatString(entry, args.data(), args.size()), item["text"], key + " " + given.dump());
    }
}

void TestCatalogue()
{
    ExpectText(ui::Tr("common.cancel"), "Cancel", "a key gives its English");
    ExpectText(ui::TrUpper("common.cancel"), "CANCEL", "and its capitals");
    ExpectText(ui::Tr("no.such.key"), "no.such.key", "a key the catalogue lacks gives itself");
    Expect(ui::Tr("common.cancel") == ui::Tr("common.cancel"), "the text stays where it is");
}

void TestLanguages()
{
    std::ifstream file(std::filesystem::path(GUITARFX_UI_DIR) / "data/strings/cases.json");

    const auto data = nlohmann::json::parse(file);

    for (const auto& item : data["testLanguage"])
    {
        ExpectText(ui::TestLanguageText(item["text"].get<std::string>()), item["test"], "the test language");
    }

    Expect(!ui::Languages().empty() && std::string(ui::Languages()[0].code) == "en", "English comes first");
    ExpectText(ui::CurrentLanguage(), "en", "English until another is chosen");

    const char* kept = ui::Tr("common.cancel");
    ui::SetLanguage("qps");
    ExpectText(ui::CurrentLanguage(), "qps", "the language chosen");
    ExpectText(ui::Tr("common.cancel"), ui::TestLanguageText("Cancel"), "a key in the test language");
    ExpectText(ui::TrUpper("common.cancel"), ui::UpperCase(ui::TestLanguageText("Cancel")), "and its capitals");
    ExpectText(ui::TrText("Too short to loop."), ui::TestLanguageText("Too short to loop."), "a data file's text");
    ExpectText(ui::TrText("Not in any file"), "Not in any file", "text no data file has");
    ExpectText(kept, "Cancel", "text handed out before stays");

    ui::SetLanguage("no such language");
    ExpectText(ui::CurrentLanguage(), "en", "a language the app lacks is English");
    ExpectText(ui::TrUpper("common.cancel"), "CANCEL", "capitals follow the language");
}

void TestUpperCase()
{
    ExpectText(ui::UpperCase("Save as…"), "SAVE AS…", "ASCII, with punctuation left alone");
    ExpectText(ui::UpperCase("Lautstärke übernehmen, ça été, ñ÷ÿ"), "LAUTSTÄRKE ÜBERNEHMEN, ÇA ÉTÉ, Ñ÷Ÿ",
               "Western European letters");
    ExpectText(ui::UpperCase("zażółć gęślą jaźń, řečiště, ığ"), "ZAŻÓŁĆ GĘŚLĄ JAŹŃ, ŘEČIŠTĚ, IĞ",
               "Central European and Turkish letters");
    ExpectText(ui::UpperCase("громкость ёж їжак"), "ГРОМКОСТЬ ЁЖ ЇЖАК", "Cyrillic");
    ExpectText(ui::UpperCase("ένταση ήχος"), "ΈΝΤΑΣΗ ΉΧΟΣ", "Greek, with accents and the final sigma");
    ExpectText(ui::UpperCase("音量 1"), "音量 1", "a script with no capitals");
}
} // namespace

int main()
{
    TestSharedCases();
    TestCatalogue();
    TestUpperCase();
    TestLanguages();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)" << std::endl;
        return 1;
    }

    std::cout << "UiStringsTests passed" << std::endl;
    return 0;
}
