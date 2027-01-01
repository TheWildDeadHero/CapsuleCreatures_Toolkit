/// @file
/// Draws texts in 8 x 8 cells the way the game's screen shows them.
#pragma once

#include <map>
#include <memory>
#include <string>

#include "compilers/font_sheet.h"
#include "compilers/images.h"
#include "game_text/code_page.h"

namespace jasper
{

/// A game's code page with the glyphs it shows.
struct PageFont
{
   std::shared_ptr<const CodePage> page;
   std::map<int, FontSheet::Cell> glyphs;   ///< By code.
};

namespace screen_picture
{

/// @name Pixels of the screen
///@{
inline constexpr int kWidth = 240;
inline constexpr int kHeight = 160;
///@}

/// How a line stands to its column.
enum class Align
{
   Left,     ///< Starts at it.
   Center,   ///< Has its middle there.
   Right,    ///< Ends there.
};

/// A page of the credits: a heading and names below it.
PixelImage credits_page(const PageFont& font, const std::string& heading, const std::string& names);

/// A text in the box at the bottom of the screen.
PixelImage text_box(const PageFont& font, const std::string& text);

/// A text on a layer.
PixelImage text_layer(const PageFont& font, const std::string& text, int column, int row, Align align = Align::Left);

} // namespace screen_picture

} // namespace jasper
