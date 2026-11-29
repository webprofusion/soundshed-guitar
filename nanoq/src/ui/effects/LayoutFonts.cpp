#include "ui/effects/LayoutFonts.h"

#include "uiclient/EffectLayouts.h"

#include <algorithm>
#include <map>
#include <set>
#include <string_view>

#if defined(_WIN32)
    #ifndef NOMINMAX
        #define NOMINMAX
    #endif
    #include <windows.h>
    #include <dwrite.h>
    #pragma comment(lib, "dwrite.lib")
#endif

namespace nanoq::ui
{
namespace
{
/// The family each CSS list resolved to, kept for the program: font_descr holds only a view of
/// its family string, and the lookup asks the platform, which is not for every draw. Layouts name
/// a handful of lists, so the table stays small.
const std::string& ResolvedFamily(const std::string& cssFamilies)
{
    static std::map<std::string, std::string> resolved;
    const auto it = resolved.find(cssFamilies);

    if (it != resolved.end())
    {
        return it->second;
    }

    return resolved.emplace(cssFamilies, guitarfx::uiclient::ResolveLayoutFontFamily(cssFamilies, &SystemFontInstalled))
        .first->second;
}

cycfi::artist::font_constants::weight_enum WeightStep(int weight)
{
    return static_cast<cycfi::artist::font_constants::weight_enum>(std::clamp(weight, 100, 900) / 10);
}
} // namespace

el::font_descr LayoutFont(const std::string& cssFamilies, int weight)
{
    const auto& family = cssFamilies.empty() ? cssFamilies : ResolvedFamily(cssFamilies);

    if (family.empty())
    {
        return Font(weight >= 600 ? Weight::SemiBold : weight >= 500 ? Weight::Medium : Weight::Regular);
    }

    if (family == guitarfx::uiclient::kLayoutMonospaceFamily)
    {
        return MonoFont().weight(WeightStep(weight));
    }

    // A face Nano Q ships (FaceFor knows its cuts), else an installed family on its own: listing
    // Inter after it would draw Inter, since the shipped faces are looked up first.
    for (const std::string_view shipped : {"Inter", "Oswald", "Archivo", "Fraunces"})
    {
        if (family == shipped)
        {
            return FaceFor(shipped, weight);
        }
    }

    return el::font_descr{std::string_view(family)}.weight(WeightStep(weight));
}

bool SystemFontInstalled(const std::string& family)
{
#if defined(_WIN32)

    if (family.empty() || family.size() > 256)
    {
        return false;
    }

    static IDWriteFactory* factory = [] {
        IDWriteFactory* created = nullptr;
        const auto hr = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                                            reinterpret_cast<IUnknown**>(&created));
        return SUCCEEDED(hr) ? created : nullptr;
    }();

    if (factory == nullptr)
    {
        return false;
    }

    const int length = MultiByteToWideChar(CP_UTF8, 0, family.data(), static_cast<int>(family.size()), nullptr, 0);

    if (length <= 0)
    {
        return false;
    }

    std::wstring wide(static_cast<std::size_t>(length), L'\0');
    MultiByteToWideChar(CP_UTF8, 0, family.data(), static_cast<int>(family.size()), wide.data(), length);

    IDWriteFontCollection* fonts = nullptr;

    if (FAILED(factory->GetSystemFontCollection(&fonts)) || fonts == nullptr)
    {
        return false;
    }

    UINT32 index = 0;
    BOOL exists = FALSE;
    const bool found = SUCCEEDED(fonts->FindFamilyName(wide.c_str(), &index, &exists)) && exists;
    fonts->Release();
    return found;
#else
    // Elsewhere an unknown family resolves to whatever the backend falls back to, so only the
    // faces Nano Q ships are drawn.
    (void)family;
    return false;
#endif
}
} // namespace nanoq::ui
