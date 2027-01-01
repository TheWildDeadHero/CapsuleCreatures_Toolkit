/// @file
/// Reads and edits proportional fonts (capsule.font/2). Changes belong inside the font's edit().
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "documents/document.h"
#include "game_text/code_page.h"

namespace jasper::font_edits
{

/// @name The metrics of a font
///@{
inline constexpr const char* kLineHeight = "line_height";
inline constexpr const char* kLetterSpacing = "letter_spacing";
inline constexpr const char* kGlyphHeight = "glyph_height";   ///< Cuts off a cell's lower rows.
///@}

/// One glyph of a font's list.
struct Glyph
{
   std::string key;                  ///< Its character, or "#name".
   std::optional<int> code;          ///< Its code in the game's page, or nothing when the page has none.
   int width;                        ///< Pixels the pen moves.
   std::vector<std::string> rows;    ///< Its rows of pixel digits.
};

/// The size of the cells, in pixels.
struct CellSize
{
   int w = 0;
   int h = 0;
};

/// Compiles the font as it is in the editor; throws DocumentError.
CompiledFont compile(const Document& font, const CodePage& page);

/// Why the font does not compile, or nothing.
std::optional<std::string> problem(const Document& font, const CodePage& page);

CellSize cell(const Document& font);

/// The glyphs, by code; those without one last.
std::vector<Glyph> glyphs(const Document& font, const CodePage& page);

/// One glyph; one the font lacks has no rows.
Glyph glyph(const Document& font, const std::string& key, const CodePage& page);

/// The characters of the page the font has no glyph for, by code.
std::vector<std::string> missing_characters(const Document& font, const CodePage& page);

/// The set glyph height, 0 for the whole cell.
int glyph_height(const Document& font);

/// The rows of a glyph that are drawn.
int drawn_rows(const Document& font);

/// Sets how far a glyph moves the pen.
void set_width(Document& font, const std::string& key, int width);

/// Sets a glyph's pixels.
void set_rows(Document& font, const std::string& key, const std::vector<std::string>& rows);
void set_pixel(Document& font, const std::string& key, int x, int y, int value);

/// Adds an empty glyph.
/// @param width  pixels the pen moves, or nothing for the cell's width
void add_glyph(Document& font, const std::string& key, std::optional<int> width = {});
void remove_glyph(Document& font, const std::string& key);

/// Sets the line height, letter spacing or glyph height.
void set_metric(Document& font, const std::string& name, int value);

/// Sets the size of the cells; glyphs are cut or filled up at the right and below.
void set_cell(Document& font, int w, int h);

} // namespace jasper::font_edits
