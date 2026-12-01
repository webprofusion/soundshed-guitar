#pragma once

#include <cstdint>
#include <filesystem>
#include <span>
#include <string>
#include <vector>

namespace guitarfx::pluginpath
{
enum class BinaryArch
{
    Unknown,
    X86,
    X86_64,
    Arm32,
    Arm64,
    Arm64EC,
    Other
};

enum class BinaryCompatibility
{
    Compatible,
    WrongBitness32On64,
    WrongBitness64On32,
    WrongArchitecture,
    NotABinary,
    Unreadable
};

struct BinaryInspection
{
    BinaryCompatibility compatibility = BinaryCompatibility::Unreadable;
    std::vector<BinaryArch> architectures;
};

/// Architecture of the running host process.
[[nodiscard]] BinaryArch HostBinaryArch() noexcept;

/// Human-readable name for a detected architecture (e.g. "32-bit x86", "64-bit x86_64", "ARM64").
[[nodiscard]] std::string BinaryArchDisplayName(BinaryArch arch);

/// Inspects the header bytes of a single PE, ELF, or Mach-O (thin or universal fat) binary.
[[nodiscard]] BinaryInspection InspectBinaryBytes(std::span<const std::uint8_t> bytes,
                                                  BinaryArch hostArch = HostBinaryArch());

/// Inspects a single-file plugin or a bundle directory's executable payload(s).
[[nodiscard]] BinaryInspection InspectPluginBinary(const std::filesystem::path& pluginPath,
                                                   BinaryArch hostArch = HostBinaryArch());

/// Returns an actionable user-facing explanation when a binary cannot be loaded on the host,
/// or an empty string when compatible or indeterminate.
[[nodiscard]] std::string DescribeBinaryMismatch(const BinaryInspection& inspection,
                                                 const std::filesystem::path& pluginPath);
} // namespace guitarfx::pluginpath
