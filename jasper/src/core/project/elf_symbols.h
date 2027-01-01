/// @file
/// Reads the symbols of the programs a GBA build links, so the editor needs no nm.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <string>

namespace jasper::elf_symbols
{

/// Whether a file is an ELF program for ARM.
bool is_arm_program(const std::filesystem::path& file);

/// The addresses of a program's defined symbols by name. Throws FileError when it does not read.
std::map<std::string, uint32_t> read(const std::filesystem::path& file);

} // namespace jasper::elf_symbols
