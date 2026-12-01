#include "resources/PluginBinaryInfo.h"

#include "util/PathEncoding.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <fstream>
#include <system_error>

namespace guitarfx::pluginpath
{
namespace
{
constexpr std::uint16_t ReadLe16(std::span<const std::uint8_t> data, std::size_t offset) noexcept
{
    return static_cast<std::uint16_t>(data[offset]) |
           static_cast<std::uint16_t>(static_cast<std::uint16_t>(data[offset + 1]) << 8);
}

constexpr std::uint32_t ReadLe32(std::span<const std::uint8_t> data, std::size_t offset) noexcept
{
    return static_cast<std::uint32_t>(data[offset]) | (static_cast<std::uint32_t>(data[offset + 1]) << 8) |
           (static_cast<std::uint32_t>(data[offset + 2]) << 16) | (static_cast<std::uint32_t>(data[offset + 3]) << 24);
}

constexpr std::uint32_t ReadBe32(std::span<const std::uint8_t> data, std::size_t offset) noexcept
{
    return (static_cast<std::uint32_t>(data[offset]) << 24) | (static_cast<std::uint32_t>(data[offset + 1]) << 16) |
           (static_cast<std::uint32_t>(data[offset + 2]) << 8) | static_cast<std::uint32_t>(data[offset + 3]);
}

constexpr bool Is64BitArch(BinaryArch arch) noexcept
{
    return arch == BinaryArch::X86_64 || arch == BinaryArch::Arm64 || arch == BinaryArch::Arm64EC;
}

constexpr bool Is32BitArch(BinaryArch arch) noexcept
{
    return arch == BinaryArch::X86 || arch == BinaryArch::Arm32;
}

bool IsArchCompatible(BinaryArch binaryArch, BinaryArch hostArch) noexcept
{
    if (binaryArch == BinaryArch::Unknown || hostArch == BinaryArch::Unknown)
    {
        return true;
    }

    if (binaryArch == hostArch)
    {
        return true;
    }

    // Windows ARM64EC hosts can load x86_64 binaries transparently.
    if (hostArch == BinaryArch::Arm64EC && binaryArch == BinaryArch::X86_64)
    {
        return true;
    }

    return false;
}

BinaryCompatibility ClassifyArchitectures(const std::vector<BinaryArch>& arches, BinaryArch hostArch) noexcept
{
    if (arches.empty())
    {
        return BinaryCompatibility::NotABinary;
    }

    for (const BinaryArch arch : arches)
    {
        if (IsArchCompatible(arch, hostArch))
        {
            return BinaryCompatibility::Compatible;
        }
    }

    const bool hostIs64 = Is64BitArch(hostArch);
    const bool hostIs32 = Is32BitArch(hostArch);

    if (hostIs64 && std::any_of(arches.begin(), arches.end(), Is32BitArch))
    {
        return BinaryCompatibility::WrongBitness32On64;
    }

    if (hostIs32 && std::any_of(arches.begin(), arches.end(), Is64BitArch))
    {
        return BinaryCompatibility::WrongBitness64On32;
    }

    return BinaryCompatibility::WrongArchitecture;
}

BinaryArch MapPeMachine(std::uint16_t machine) noexcept
{
    switch (machine)
    {
    case 0x014Cu: // IMAGE_FILE_MACHINE_I386
        return BinaryArch::X86;
    case 0x8664u: // IMAGE_FILE_MACHINE_AMD64
        return BinaryArch::X86_64;
    case 0x01C0u: // IMAGE_FILE_MACHINE_ARM
    case 0x01C4u: // IMAGE_FILE_MACHINE_ARMNT
        return BinaryArch::Arm32;
    case 0xAA64u: // IMAGE_FILE_MACHINE_ARM64
        return BinaryArch::Arm64;
    case 0xA641u: // IMAGE_FILE_MACHINE_ARM64EC
        return BinaryArch::Arm64EC;
    default:
        return BinaryArch::Other;
    }
}

BinaryArch MapElfMachine(std::uint16_t machine) noexcept
{
    switch (machine)
    {
    case 3u: // EM_386
        return BinaryArch::X86;
    case 62u: // EM_X86_64
        return BinaryArch::X86_64;
    case 40u: // EM_ARM
        return BinaryArch::Arm32;
    case 183u: // EM_AARCH64
        return BinaryArch::Arm64;
    default:
        return BinaryArch::Other;
    }
}

BinaryArch MapMachOCpuType(std::uint32_t cpuType) noexcept
{
    switch (cpuType)
    {
    case 7u: // CPU_TYPE_X86
        return BinaryArch::X86;
    case 0x01000007u: // CPU_TYPE_X86_64
        return BinaryArch::X86_64;
    case 12u: // CPU_TYPE_ARM
        return BinaryArch::Arm32;
    case 0x0100000Cu: // CPU_TYPE_ARM64
        return BinaryArch::Arm64;
    default:
        return BinaryArch::Other;
    }
}

void AppendUnique(std::vector<BinaryArch>& target, BinaryArch arch)
{
    if (std::find(target.begin(), target.end(), arch) == target.end())
    {
        target.push_back(arch);
    }
}

bool TryParsePe(std::span<const std::uint8_t> bytes, std::vector<BinaryArch>& outArches)
{
    if (bytes.size() < 64 || bytes[0] != 'M' || bytes[1] != 'Z')
    {
        return false;
    }

    const std::uint32_t peOffset = ReadLe32(bytes, 0x3Cu);

    if (peOffset > bytes.size() || bytes.size() - peOffset < 6)
    {
        return false;
    }

    if (bytes[peOffset] != 'P' || bytes[peOffset + 1] != 'E' || bytes[peOffset + 2] != 0 || bytes[peOffset + 3] != 0)
    {
        return false;
    }

    const std::uint16_t machine = ReadLe16(bytes, peOffset + 4);
    AppendUnique(outArches, MapPeMachine(machine));
    return true;
}

bool TryParseElf(std::span<const std::uint8_t> bytes, std::vector<BinaryArch>& outArches)
{
    if (bytes.size() < 20 || bytes[0] != 0x7Fu || bytes[1] != 'E' || bytes[2] != 'L' || bytes[3] != 'F')
    {
        return false;
    }

    const std::uint8_t endian = bytes[5]; // 1 = little, 2 = big
    const std::uint16_t machine =
        endian == 2 ? static_cast<std::uint16_t>((static_cast<std::uint16_t>(bytes[18]) << 8) | bytes[19])
                    : ReadLe16(bytes, 18);
    AppendUnique(outArches, MapElfMachine(machine));
    return true;
}

bool TryParseMachO(std::span<const std::uint8_t> bytes, std::vector<BinaryArch>& outArches)
{
    if (bytes.size() < 8)
    {
        return false;
    }

    const std::uint32_t magicBe = ReadBe32(bytes, 0);

    // Thin Mach-O (big-endian or little-endian 32/64-bit)
    if (magicBe == 0xFEEDFACEu || magicBe == 0xFEEDFACFu)
    {
        AppendUnique(outArches, MapMachOCpuType(ReadBe32(bytes, 4)));
        return true;
    }

    if (magicBe == 0xCEFAEDFEu || magicBe == 0xCFFAEDFEu)
    {
        AppendUnique(outArches, MapMachOCpuType(ReadLe32(bytes, 4)));
        return true;
    }

    // Universal (Fat) Mach-O (32-bit or 64-bit fat header, always big-endian)
    if (magicBe == 0xCAFEBABEu || magicBe == 0xCAFEBABFu)
    {
        const std::uint32_t sliceCount = ReadBe32(bytes, 4);
        const std::size_t entrySize = (magicBe == 0xCAFEBABFu) ? 32u : 20u;

        // Guard against Java .class files (which also start with 0xCAFEBABE, where bytes 4..7 are minor/major version >= 45).
        if (sliceCount == 0 || sliceCount > 32)
        {
            return false;
        }

        for (std::uint32_t i = 0; i < sliceCount; ++i)
        {
            const std::size_t offset = 8u + static_cast<std::size_t>(i) * entrySize;

            if (offset + 4 > bytes.size())
            {
                break;
            }

            AppendUnique(outArches, MapMachOCpuType(ReadBe32(bytes, offset)));
        }

        return !outArches.empty();
    }

    return false;
}

std::string ToLowerAscii(std::string value)
{
    std::transform(value.begin(), value.end(), value.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });
    return value;
}

BinaryInspection InspectSingleFile(const std::filesystem::path& filePath, BinaryArch hostArch)
{
    std::ifstream stream(filePath, std::ios::binary);

    if (!stream.is_open())
    {
        return {BinaryCompatibility::Unreadable, {}};
    }

    std::array<std::uint8_t, 4096> buffer{};
    stream.read(reinterpret_cast<char*>(buffer.data()), static_cast<std::streamsize>(buffer.size()));
    const std::streamsize bytesRead = stream.gcount();

    if (bytesRead <= 0)
    {
        return {BinaryCompatibility::NotABinary, {}};
    }

    return InspectBinaryBytes(std::span<const std::uint8_t>(buffer.data(), static_cast<std::size_t>(bytesRead)),
                              hostArch);
}

std::vector<std::filesystem::path> CollectBundleBinaryCandidates(const std::filesystem::path& bundlePath)
{
    std::vector<std::filesystem::path> candidates;
    std::error_code ec;
    const auto contents = bundlePath / "Contents";

    if (std::filesystem::is_directory(contents, ec) && !ec)
    {
        for (std::filesystem::directory_iterator it(contents, ec), end; !ec && it != end; it.increment(ec))
        {
            if (!it->is_directory(ec))
            {
                continue;
            }

            const std::string folder = ToLowerAscii(util::PathToUtf8(it->path().filename()));
            const bool isBinaryFolder =
                folder == "macos" || folder.ends_with("-win") || folder.ends_with("-linux");

            if (!isBinaryFolder)
            {
                continue;
            }

            std::error_code innerEc;

            for (std::filesystem::directory_iterator fileIt(it->path(), innerEc), fileEnd;
                 !innerEc && fileIt != fileEnd; fileIt.increment(innerEc))
            {
                if (fileIt->is_regular_file(innerEc))
                {
                    candidates.push_back(fileIt->path());
                }
            }
        }
    }

    // LV2 bundles keep their .dll/.so/.dylib directly in the bundle root.
    if (candidates.empty())
    {
        for (std::filesystem::directory_iterator it(bundlePath, ec), end; !ec && it != end; it.increment(ec))
        {
            if (!it->is_regular_file(ec))
            {
                continue;
            }

            const std::string ext = ToLowerAscii(util::PathToUtf8(it->path().extension()));

            if (ext == ".dll" || ext == ".so" || ext == ".dylib")
            {
                candidates.push_back(it->path());
            }
        }
    }

    return candidates;
}
} // namespace

BinaryArch HostBinaryArch() noexcept
{
#if defined(_M_ARM64EC)
    return BinaryArch::Arm64EC;
#elif defined(_M_ARM64) || defined(__aarch64__)
    return BinaryArch::Arm64;
#elif defined(_M_X64) || defined(__x86_64__)
    return BinaryArch::X86_64;
#elif defined(_M_IX86) || defined(__i386__)
    return BinaryArch::X86;
#elif defined(_M_ARM) || defined(__arm__)
    return BinaryArch::Arm32;
#else
    return BinaryArch::Unknown;
#endif
}

std::string BinaryArchDisplayName(BinaryArch arch)
{
    switch (arch)
    {
    case BinaryArch::X86:
        return "32-bit (x86)";
    case BinaryArch::X86_64:
        return "64-bit (x86_64)";
    case BinaryArch::Arm32:
        return "32-bit (ARM)";
    case BinaryArch::Arm64:
        return "64-bit (ARM64)";
    case BinaryArch::Arm64EC:
        return "64-bit (ARM64EC)";
    case BinaryArch::Other:
        return "unsupported architecture";
    case BinaryArch::Unknown:
        break;
    }

    return "unknown architecture";
}

BinaryInspection InspectBinaryBytes(std::span<const std::uint8_t> bytes, BinaryArch hostArch)
{
    BinaryInspection result;

    if (TryParsePe(bytes, result.architectures) || TryParseElf(bytes, result.architectures) ||
        TryParseMachO(bytes, result.architectures))
    {
        result.compatibility = ClassifyArchitectures(result.architectures, hostArch);
        return result;
    }

    result.compatibility = BinaryCompatibility::NotABinary;
    return result;
}

BinaryInspection InspectPluginBinary(const std::filesystem::path& pluginPath, BinaryArch hostArch)
{
    std::error_code ec;

    if (std::filesystem::is_regular_file(pluginPath, ec) && !ec)
    {
        return InspectSingleFile(pluginPath, hostArch);
    }

    if (std::filesystem::is_directory(pluginPath, ec) && !ec)
    {
        const auto candidates = CollectBundleBinaryCandidates(pluginPath);

        if (candidates.empty())
        {
            return {BinaryCompatibility::Unreadable, {}};
        }

        std::vector<BinaryArch> allArches;

        for (const auto& candidate : candidates)
        {
            const auto inspected = InspectSingleFile(candidate, hostArch);

            for (const BinaryArch arch : inspected.architectures)
            {
                AppendUnique(allArches, arch);
            }
        }

        if (allArches.empty())
        {
            return {BinaryCompatibility::NotABinary, {}};
        }

        return {ClassifyArchitectures(allArches, hostArch), std::move(allArches)};
    }

    return {BinaryCompatibility::Unreadable, {}};
}

std::string DescribeBinaryMismatch(const BinaryInspection& inspection, const std::filesystem::path& pluginPath)
{
    const std::string name = util::PathToUtf8(pluginPath.filename());

    switch (inspection.compatibility)
    {
    case BinaryCompatibility::Compatible:
    case BinaryCompatibility::Unreadable:
        return {};

    case BinaryCompatibility::WrongBitness32On64:
        return "'" + name +
               "' is a 32-bit plugin, which cannot be loaded in 64-bit Soundshed Guitar. "
               "Please select the 64-bit version of this plugin instead.";

    case BinaryCompatibility::WrongBitness64On32:
        return "'" + name +
               "' is a 64-bit plugin, which cannot be loaded in 32-bit Soundshed Guitar. "
               "Please select the 32-bit version of this plugin instead.";

    case BinaryCompatibility::WrongArchitecture: {
        std::string found;

        for (std::size_t i = 0; i < inspection.architectures.size(); ++i)
        {
            if (i > 0)
            {
                found += ", ";
            }

            found += BinaryArchDisplayName(inspection.architectures[i]);
        }

        return "'" + name + "' is built for " + (found.empty() ? std::string{"a different CPU architecture"} : found) +
               ", which does not match this host (" + BinaryArchDisplayName(HostBinaryArch()) + ").";
    }

    case BinaryCompatibility::NotABinary:
        return "'" + name + "' is not a valid plugin binary for this platform.";
    }

    return {};
}
} // namespace guitarfx::pluginpath
