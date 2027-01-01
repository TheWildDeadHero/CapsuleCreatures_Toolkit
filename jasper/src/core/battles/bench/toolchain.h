/// @file
/// What building a bench needs on this computer.
#pragma once

#include <optional>
#include <string>
#include <vector>

namespace jasper::battle_edits::toolchain
{

inline constexpr const char* kCmake = "cmake";

/// The programs that are missing or too old, in words.
std::vector<std::string> missing();

/// What is wrong with CMake, or nothing.
std::optional<std::string> missing_cmake();

/// What to install when there is no C++ compiler, or nothing.
std::optional<std::string> missing_compiler();

/// What to do about missing programs.
std::string advice(const std::vector<std::string>& missing);

} // namespace jasper::battle_edits::toolchain
