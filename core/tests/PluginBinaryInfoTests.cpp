#include "resources/PluginBinaryInfo.h"

#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

using namespace guitarfx::pluginpath;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& message)
{
    if (!condition)
    {
        std::cerr << "  FAILED: " << message << "\n";
        ++gFailures;
    }
}

std::vector<std::uint8_t> MakePeHeader(std::uint16_t machine)
{
    std::vector<std::uint8_t> bytes(128, 0);
    bytes[0] = 'M';
    bytes[1] = 'Z';
    // e_lfanew = 0x40
    bytes[0x3C] = 0x40;
    bytes[0x40] = 'P';
    bytes[0x41] = 'E';
    bytes[0x42] = 0;
    bytes[0x43] = 0;
    bytes[0x44] = static_cast<std::uint8_t>(machine & 0xFFu);
    bytes[0x45] = static_cast<std::uint8_t>((machine >> 8) & 0xFFu);
    return bytes;
}

std::vector<std::uint8_t> MakeElfHeader(std::uint16_t machine)
{
    std::vector<std::uint8_t> bytes(64, 0);
    bytes[0] = 0x7Fu;
    bytes[1] = 'E';
    bytes[2] = 'L';
    bytes[3] = 'F';
    bytes[4] = 2; // 64-bit
    bytes[5] = 1; // little-endian
    bytes[18] = static_cast<std::uint8_t>(machine & 0xFFu);
    bytes[19] = static_cast<std::uint8_t>((machine >> 8) & 0xFFu);
    return bytes;
}

std::vector<std::uint8_t> MakeMachOThinHeader(std::uint32_t cpuType)
{
    std::vector<std::uint8_t> bytes(32, 0);
    // MH_MAGIC_64 little-endian: CF FA ED FE
    bytes[0] = 0xCFu;
    bytes[1] = 0xFAu;
    bytes[2] = 0xEDu;
    bytes[3] = 0xFEu;
    bytes[4] = static_cast<std::uint8_t>(cpuType & 0xFFu);
    bytes[5] = static_cast<std::uint8_t>((cpuType >> 8) & 0xFFu);
    bytes[6] = static_cast<std::uint8_t>((cpuType >> 16) & 0xFFu);
    bytes[7] = static_cast<std::uint8_t>((cpuType >> 24) & 0xFFu);
    return bytes;
}

std::vector<std::uint8_t> MakeMachOFatHeader(const std::vector<std::uint32_t>& cpuTypes)
{
    std::vector<std::uint8_t> bytes(8 + cpuTypes.size() * 20, 0);
    // FAT_MAGIC big-endian: CA FE BA BE
    bytes[0] = 0xCAu;
    bytes[1] = 0xFEu;
    bytes[2] = 0xBAu;
    bytes[3] = 0xBEu;
    const auto count = static_cast<std::uint32_t>(cpuTypes.size());
    bytes[4] = static_cast<std::uint8_t>((count >> 24) & 0xFFu);
    bytes[5] = static_cast<std::uint8_t>((count >> 16) & 0xFFu);
    bytes[6] = static_cast<std::uint8_t>((count >> 8) & 0xFFu);
    bytes[7] = static_cast<std::uint8_t>(count & 0xFFu);

    for (std::size_t i = 0; i < cpuTypes.size(); ++i)
    {
        const std::size_t off = 8 + i * 20;
        const std::uint32_t c = cpuTypes[i];
        bytes[off] = static_cast<std::uint8_t>((c >> 24) & 0xFFu);
        bytes[off + 1] = static_cast<std::uint8_t>((c >> 16) & 0xFFu);
        bytes[off + 2] = static_cast<std::uint8_t>((c >> 8) & 0xFFu);
        bytes[off + 3] = static_cast<std::uint8_t>(c & 0xFFu);
    }

    return bytes;
}

void TestPeDetection()
{
    const auto pe32 = MakePeHeader(0x014Cu);
    const auto pe64 = MakePeHeader(0x8664u);
    const auto peArm64 = MakePeHeader(0xAA64u);

    Expect(InspectBinaryBytes(pe64, BinaryArch::X86_64).compatibility == BinaryCompatibility::Compatible,
           "64-bit PE matches x86_64 host");
    Expect(InspectBinaryBytes(pe32, BinaryArch::X86_64).compatibility == BinaryCompatibility::WrongBitness32On64,
           "32-bit PE flagged on x86_64 host");
    Expect(InspectBinaryBytes(pe64, BinaryArch::X86).compatibility == BinaryCompatibility::WrongBitness64On32,
           "64-bit PE flagged on x86 host");
    Expect(InspectBinaryBytes(peArm64, BinaryArch::X86_64).compatibility == BinaryCompatibility::WrongArchitecture,
           "ARM64 PE flagged on x86_64 host");
    Expect(InspectBinaryBytes(pe64, BinaryArch::Arm64EC).compatibility == BinaryCompatibility::Compatible,
           "x86_64 PE is compatible with ARM64EC host");

    const auto mismatch = InspectBinaryBytes(pe32, BinaryArch::X86_64);
    const std::string msg = DescribeBinaryMismatch(mismatch, "OldAmp.dll");
    Expect(msg.find("32-bit") != std::string::npos, "32-bit mismatch message mentions 32-bit");
}

void TestElfDetection()
{
    const auto elf64 = MakeElfHeader(62u);
    const auto elf32 = MakeElfHeader(3u);
    const auto elfArm64 = MakeElfHeader(183u);

    Expect(InspectBinaryBytes(elf64, BinaryArch::X86_64).compatibility == BinaryCompatibility::Compatible,
           "x86_64 ELF matches x86_64 host");
    Expect(InspectBinaryBytes(elf32, BinaryArch::X86_64).compatibility == BinaryCompatibility::WrongBitness32On64,
           "i386 ELF flagged on x86_64 host");
    Expect(InspectBinaryBytes(elfArm64, BinaryArch::X86_64).compatibility == BinaryCompatibility::WrongArchitecture,
           "aarch64 ELF flagged on x86_64 host");
}

void TestMachODetection()
{
    const auto x64 = MakeMachOThinHeader(0x01000007u);
    const auto arm64 = MakeMachOThinHeader(0x0100000Cu);
    const auto universal = MakeMachOFatHeader({0x01000007u, 0x0100000Cu});

    Expect(InspectBinaryBytes(arm64, BinaryArch::Arm64).compatibility == BinaryCompatibility::Compatible,
           "arm64 Mach-O matches arm64 host");
    Expect(InspectBinaryBytes(x64, BinaryArch::Arm64).compatibility == BinaryCompatibility::WrongArchitecture,
           "x86_64-only Mach-O flagged on arm64 host");
    Expect(InspectBinaryBytes(universal, BinaryArch::Arm64).compatibility == BinaryCompatibility::Compatible,
           "universal Mach-O matches arm64 host");
    Expect(InspectBinaryBytes(universal, BinaryArch::X86_64).compatibility == BinaryCompatibility::Compatible,
           "universal Mach-O matches x86_64 host");
}

void TestNonBinaryAndBundle()
{
    const std::array<std::uint8_t, 16> text{'H', 'e', 'l', 'l', 'o', ' ', 'w', 'o', 'r', 'l', 'd', '!', 0, 0, 0, 0};
    Expect(InspectBinaryBytes(text, BinaryArch::X86_64).compatibility == BinaryCompatibility::NotABinary,
           "plain text is classified as NotABinary");

    const auto tempRoot = std::filesystem::temp_directory_path() / "soundshed_plugin_binary_info_test";
    std::error_code ec;
    std::filesystem::remove_all(tempRoot, ec);
    const auto binDir = tempRoot / "Test.vst3" / "Contents" / "x86-win";
    std::filesystem::create_directories(binDir, ec);

    {
        std::ofstream out(binDir / "Test.vst3", std::ios::binary);
        const auto pe32 = MakePeHeader(0x014Cu);
        out.write(reinterpret_cast<const char*>(pe32.data()), static_cast<std::streamsize>(pe32.size()));
    }

    const auto bundleResult = InspectPluginBinary(tempRoot / "Test.vst3", BinaryArch::X86_64);
    Expect(bundleResult.compatibility == BinaryCompatibility::WrongBitness32On64,
           "bundle with only x86-win binary is detected as 32-bit on 64-bit host");

    std::filesystem::remove_all(tempRoot, ec);
}
} // namespace

int main()
{
    TestPeDetection();
    TestElfDetection();
    TestMachODetection();
    TestNonBinaryAndBundle();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " PluginBinaryInfo test(s) failed.\n";
        return 1;
    }

    std::cout << "PluginBinaryInfoTests passed.\n";
    return 0;
}
