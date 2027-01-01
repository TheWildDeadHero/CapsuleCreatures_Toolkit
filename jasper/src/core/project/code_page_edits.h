/// @file
/// The code page and the fonts of a game's language, and changes of a page. The changes belong inside the page's
/// Document::edit(); they throw DocumentError when the engine would refuse the page they make.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/font_sheet.h"
#include "game_text/code_page.h"
#include "json/value.h"

namespace jasper::code_page_edits
{

/// Files of the engine, from its folder: the page and the font of games that name none.
inline constexpr const char* kEnginePage = "assets/text/ascii.codepage.json";
inline constexpr const char* kEngineFont = "assets/fonts/default_8x8.txt";

/// The game's language, or an empty text when it names none.
std::string language(const json::Object& project);

/// The file of the game's code page, or nothing when it uses the engine's; throws DocumentError.
std::optional<std::filesystem::path> page_file(const json::Object& project, const std::filesystem::path& manifest);

/// The font files of the game's language: the font, then those that add glyphs.
std::vector<std::filesystem::path> font_files(const json::Object& project, const std::filesystem::path& manifest,
                                              const std::filesystem::path& engine);

/// The font for previews: a character two files have keeps its first glyph. Throws ManifestError or FileError.
FontSheet font(const std::vector<std::filesystem::path>& files);

/// Why the build refuses the fonts for a page, or an empty text.
std::string font_problem(const std::vector<std::filesystem::path>& files, const CodePage& page);

/// A page's data, checked; throws DocumentError.
CodePage check(const json::Object& page);

/// Gives a code a character in place of the one it had.
void set_code(json::Object& page, int code, const std::string& character);

/// Leaves a code without a character. A range it is in becomes two.
void unset_code(json::Object& page, int code);

/// Makes a text the page lacks count as a text it has.
void set_alias(json::Object& page, const std::string& text, const std::string& target);
void remove_alias(json::Object& page, const std::string& text);

/// Gives the game a copy of a page as its own and names it in the project (inside the project's edit()).
/// @param source  the page's file
void import_page(json::Object& project, const std::filesystem::path& manifest, const std::filesystem::path& source);

} // namespace jasper::code_page_edits
