/// @file
/// Reads the text fonts of fixed 8x8 cells, as the engine's font compiler does (tools/font_compiler.py).
#pragma once

#include <array>
#include <cstdint>
#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "game_text/code_page.h"

namespace jasper
{

class FontSheet
{
public:
   /// Pixels of a cell's side.
   static constexpr size_t kCell = 8;

   enum class Pixel : uint8_t
   {
      Empty,
      Ink,
      Shadow,
   };

   using Cell = std::array<std::array<Pixel, kCell>, kCell>;

   /// Reads a font file; throws ManifestError where the build would refuse it.
   static FontSheet read(const std::filesystem::path& file);

   /// Adds the glyphs of another font file; throws ManifestError when both have a character.
   void merge(const FontSheet& more, const std::filesystem::path& file);

   /// Adds the glyphs of the characters this font lacks.
   void fill_up(const FontSheet& more);

   /// Throws ManifestError when a character of the page has no glyph.
   void check(const CodePage& page) const;

   /// The cell of each code whose character has a glyph, with the shadow the build adds.
   std::map<int, Cell> cells(const CodePage& page) const;

private:
   /// The rows of a glyph, "." and "#".
   using Rows = std::vector<std::string>;

   std::vector<std::string> order_;   ///< The characters as the files list them.
   std::map<std::string, Rows> glyphs_;
};

} // namespace jasper
