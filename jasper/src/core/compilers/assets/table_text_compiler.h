/// @file
/// Encodes the texts of text tables, breaks their lines and checks that they fit their box.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/asset_records.h"
#include "game_text/field_text.h"

namespace jasper::table_texts
{

/// How a game writes its texts.
struct Writing
{
   std::shared_ptr<const CodePage> page;
   std::optional<FieldText> field = {};   ///< Nothing when the game declares no placeholders: braces are characters.
};

/// A text's key and codes.
using EncodedText = std::pair<std::string, CodePage::Codes>;

/// A line's width in pixels.
struct LineWidth
{
   int width = 0;
   bool is_open = false;   ///< Whether it holds placeholders that were not measured.
};

/// Encodes texts.
/// @param texts  the texts of the build's language
/// @param fit    gets what does not fit
/// @param files  gets the files read, or null
std::vector<EncodedText> compile(const std::vector<TableText>& texts, const Writing& writing, FitReport& fit,
                                 FilesRead* files);

/// A text's codes, with the end code.
CodePage::Codes encode(const json::Value& text, const std::string& where, const Writing& writing);

/// The width of each line.
std::vector<LineWidth> measure(const CodePage::Codes& codes, const CompiledFont& font, const FieldText* field);

/// Breaks lines at spaces, and starts a new page after a number of lines.
CodePage::Codes wrap(CodePage::Codes codes, const CompiledFont& font, int64_t width, int64_t lines);

/// The glyph codes of a text, without controls and placeholders.
std::vector<int> glyphs_of(const CodePage::Codes& codes);

} // namespace jasper::table_texts
