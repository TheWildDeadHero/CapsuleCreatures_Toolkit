/// @file
/// A cell of a screen's map: a tile, its palette bank and its flips.
#pragma once

#include <climits>
#include <cstdint>
#include <string>

#include "compilers/compiled_map.h"
#include "json/value.h"

namespace jasper
{

struct MapEntry
{
   static constexpr int kMaxTile = kEntryTileMask;       ///< The highest tile number.
   static constexpr int kBanks = 16;                     ///< Palette banks there are.
   static constexpr int kMaxBank = kBanks - 1;
   static constexpr int kMaxAffineTile = UCHAR_MAX;      ///< The highest tile of a map that turns and scales.

   int tile = 0;
   int bank = 0;
   bool is_flipped_h = false;   ///< Mirrored left to right.
   bool is_flipped_v = false;   ///< Mirrored top to bottom.

   /// The parts of an entry.
   static MapEntry of(int number);

   /// The entry as the GBA reads it; throws DocumentError when the tile or the bank does not fit.
   int number() const;

   /// An entry in words: "t12 p3 h".
   static std::string text_of(int number, bool is_affine = false);

   /// Reads an entry from words or a number; throws DocumentError when it is neither, or does not fit.
   static int64_t parse(const std::string& text, bool is_affine = false);
};

} // namespace jasper
