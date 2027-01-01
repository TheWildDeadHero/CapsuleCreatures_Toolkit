/// @file
/// Draws texts in proportional fonts, with the effects of their control codes.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "assets/texts/text_pens.h"
#include "compilers/assets/asset_records.h"
#include "compilers/images.h"
#include "game_text/code_page.h"

namespace jasper::text_picture
{

/// What a preview shows for each placeholder, by argument.
using StandIns = std::map<int, CodePage::Codes>;

/// @name Pixels of a glyph
///@{
inline constexpr int kInk = 1;
inline constexpr int kShadow = 2;
///@}

/// Rows of glyph pixels: 0 clear, 1 ink, 2 shadow, 3 fill.
using GlyphRows = std::vector<std::vector<int>>;

/// Pixels of a glyph, without letter spacing.
int glyph_width(const CompiledFont& font, int code);

/// Pixels a glyph moves the pen in a window: nothing for a code outside the font.
int advance(const CompiledFont& font, int code);

/// Rows of a glyph that are drawn.
int glyph_rows(const CompiledFont& font);

/// How far a glyph moves the pen.
/// @param min_spacing  the least it moves, instead of the letter spacing (0: none)
int pen_after(const CompiledFont& font, int code, int min_spacing);

/// A glyph's pixels that are drawn.
GlyphRows drawn_pixels(const CompiledFont& font, int code);

/// The palette entry of a glyph's pixel.
int glyph_entry(int pixel, int ink, int shadow, int background);

/// What stands for a placeholder: its name in capitals, as far as the page has the letters.
CodePage::Codes stand_in(const std::string& name, const CodePage& page);

/// Draws a whole text, its lines below each other. Page breaks and waits only break lines.
/// @param margin  pixels around it
PixelImage render(const CompiledFont& font, const CodePage::Codes& codes, const TextPens& pens, int margin = 0,
                  const StandIns& stand_ins = {});

} // namespace jasper::text_picture
