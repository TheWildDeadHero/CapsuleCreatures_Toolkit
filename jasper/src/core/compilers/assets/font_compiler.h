/// @file
/// Compiles proportional fonts (capsule.font/2).
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <string_view>

#include "compilers/assets/asset_records.h"
#include "game_text/code_page.h"
#include "json/value.h"

namespace jasper::fonts
{

/// The schema of a font file.
inline constexpr const char* kSchema = "capsule.font/2";

/// The digits of a glyph's rows: clear, ink, shadow and a third color.
inline constexpr std::string_view kPixelDigits = "0123";

/// Most pixels of a cell each way.
inline constexpr int kMaxCell = 32;

/// A cell's width is a multiple of this.
inline constexpr int kCellWidthStep = 4;

/// Largest width, line height or spacing.
inline constexpr int kMaxMetric = 255;

/// What a glyph's key starts with when it names a picture instead of a character.
inline constexpr char kNameMark = '#';

/// Compiles a font file.
CompiledFont compile(const std::filesystem::path& path, const CodePage& page);

/// Compiles a font.
/// @param value  the file's content
/// @param where  the file's name, for refusals
CompiledFont compile(const json::Value& value, const std::string& where, const CodePage& page);

/// The code of a glyph's key, or nothing when the code page has none (or several) for it.
std::optional<int> code_of(const std::string& key, const CodePage& page);

} // namespace jasper::fonts
