/// @file
/// What the texts of a text table compile to, and whether they fit the table's box.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "assets/tables/text_tables.h"
#include "assets/texts/game_writing.h"
#include "documents/document.h"
#include "game_text/code_page.h"

namespace jasper
{

/// An authored line against its box.
struct LineFit
{
   size_t number;      ///< From 1.
   int width;          ///< In pixels; a placeholder counts what the game's word takes, or nothing.
   int box;            ///< The box's width.
   bool is_open;       ///< Whether a placeholder counts nothing, so the game's text may be longer.
   std::string text;   ///< Empty when the authored lines are not the measured ones.

   /// Whether it is wider than the box.
   bool is_over() const
   {
      return width > box;
   }
};

/// A text that was compiled and measured.
struct TextFit
{
   std::string key;
   std::optional<std::string> error = {};           ///< Why it does not compile, or nothing.
   CodePage::Codes codes = {};                      ///< Broken to the box when the text asks for it.
   std::vector<LineFit> lines = {};                 ///< The authored lines; none without a box or when broken.
   int box_width = 0;                               ///< 0 when nothing is fitted.
   std::optional<std::filesystem::path> font = {};  ///< The font's file.

   /// Compiles a text and measures it.
   static TextFit of(const GameWriting& writing, const Document& table, const text_tables::Row& row);

   /// How many lines are wider than the box.
   size_t over() const;

   /// Whether it compiles and fits.
   bool is_fine() const;
};

/// How a table's texts fit its box.
struct TableFit
{
   size_t texts = 0;                     ///< Authored texts that were checked.
   size_t over = 0;                      ///< Lines wider than the box.
   size_t open = 0;                      ///< Lines measured without the text of a placeholder.
   std::vector<TextFit> problems = {};   ///< The texts that do not fit or do not compile.

   static TableFit of(const GameWriting& writing, const Document& table);
};

} // namespace jasper
