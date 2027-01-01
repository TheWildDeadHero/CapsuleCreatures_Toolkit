/// @file
/// A text in a box without a frame: what the box shows each time the text waits, and at its end.
#pragma once

#include <vector>

#include "assets/texts/text_picture.h"
#include "compilers/assets/asset_records.h"
#include "compilers/images.h"
#include "game_text/code_page.h"

namespace jasper::box_screens
{

/// The codes on show at each wait, as lines.
/// @param lines  the box's lines
std::vector<CodePage::Codes> of(const CodePage::Codes& codes, int lines, const text_picture::StandIns& stand_ins);

/// Draws one of the screens.
/// @param width  the box's width in pixels
/// @param lines  the box's lines
PixelImage draw(const CompiledFont& font, const CodePage::Codes& screen, int width, int lines);

} // namespace jasper::box_screens
