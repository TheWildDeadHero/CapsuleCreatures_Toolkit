/// @file
/// The palette entries a text is drawn with, and the colors behind them.
#pragma once

#include <array>
#include <cstddef>

#include "compilers/colors.h"

namespace jasper
{

struct TextPens
{
   /// Entries of a palette.
   static constexpr size_t kColors = 16;

   using Colors = std::array<Rgb, kColors>;

   /// The colors of a style that has none of its own.
   static constexpr Colors kUsualColors = {{{40, 48, 64}, {248, 248, 248}, {96, 96, 96}, {208, 208, 200},
                                            {48, 64, 96}, {144, 176, 216}}};

   int ink;                       ///< The letters' entry.
   int shadow;                    ///< The shadows' entry.
   int background;                ///< The background's entry; 0 leaves it clear.
   Colors colors = kUsualColors;

   /// The color of an entry; black for one the palette lacks.
   Rgb color(int entry) const
   {
      return entry >= 0 && entry < static_cast<int>(kColors) ? colors[static_cast<size_t>(entry)] : Rgb();
   }

   /// Dark letters on white, for previews.
   static constexpr TextPens preview()
   {
      constexpr int kInk = 2;
      constexpr int kShadow = 3;
      return {kInk, kShadow, 1};
   }
};

} // namespace jasper
