/// @file
/// Banks of animation scripts as text (.canim files).
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "compilers/animation/anim_bank.h"

namespace jasper::anim_assembler
{

/// How often each command is used.
using Usage = std::map<std::string, int>;

/// Makes a bank from its text; throws ManifestError with the line of a mistake.
/// @param folder      where the manifests it names are
/// @param is_indexed  whether every symbol gets a number even when the text does not ask for it
/// @param usage       counts the commands, or null
std::vector<uint8_t> assemble(const std::string& text, const std::filesystem::path& folder = ".",
                              bool is_indexed = false, Usage* usage = nullptr);

/// Writes a bank as text that assembles to the same bank.
std::string disassemble(const AnimBank& bank);

/// A list, a symbol or a number as text.
std::string operand_text(const AnimBank& bank, char letter, const AnimOperand& operand);

/// An address in at least four digits.
std::string address_digits(int64_t address);

} // namespace jasper::anim_assembler
