/// @file
/// What a screen plan puts into video memory and into the palettes.
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <optional>
#include <span>
#include <string>
#include <utility>
#include <vector>

#include "assets/screens/map_entry.h"
#include "assets/screens/plans/plan_assets.h"
#include "assets/screens/plans/screen_plan.h"
#include "assets/screens/screen_colors.h"
#include "compilers/assets/asset_records.h"

namespace jasper
{

/// Digits an address has at least.
inline constexpr int kAddressDigits = 4;

/// An address in hexadecimal, such as 0x07FF; a longer one is written whole.
std::string address_text(int64_t address, int digits = kAddressDigits);

/// A part of the backgrounds' video memory and what a plan puts there.
struct MemoryRegion
{
   std::string owner;    ///< What it is, in words.
   bool is_map;          ///< Whether it is a map; otherwise it holds tiles.
   int64_t start;        ///< Its first byte.
   int64_t end;          ///< The byte after its last.
   int bg;               ///< Its layer.
   std::string source;   ///< What tells it from others.

   /// Its bytes, as "0x0000-0x07FF".
   std::string span() const;
};

/// Where a sheet of sprite tiles lies.
struct SheetPlace
{
   int tag;
   int start;                    ///< Its first tile, or -1 when it does not fit.
   int count;                    ///< Its tiles.
   const CompiledTiles* tiles;   ///< What it loads, or null for tiles that are only reserved.
};

class PlanMemory
{
public:
   using Bytes = std::vector<uint8_t>;

   /// Banks by palette tag.
   using Banks = std::vector<std::pair<int, int>>;

   /// The colors of 16 banks, as BGR555 numbers.
   using Colors = std::array<int, static_cast<size_t>(MapEntry::kBanks* screen_colors::kBankSize)>;

   /// @param plan      the plan; it must outlive this
   /// @param assets    its assets; they must outlive this
   /// @param is_later  whether the layers the screen applies later are shown
   PlanMemory(const ScreenPlan& plan, PlanAssets& assets, bool is_later);

   /// The layers shown, by number.
   const std::map<int, PlanLayer>& layers() const;

   /// What lies where, layer by layer.
   std::vector<MemoryRegion> regions() const;

   /// Where each sheet of sprite tiles lies: the first gap it fits in, as the engine places them.
   std::vector<SheetPlace> sheets() const;

   /// The bank each palette tag of the sprites gets.
   Banks sprite_banks() const;

   /// The bank of a tag, or nothing.
   static std::optional<int> bank_of(const Banks& banks, int tag);

   /// The colors of the backgrounds and of the sprites.
   std::pair<Colors, Colors> palettes() const;

   /// The backgrounds' memory with tiles and maps loaded, the windows cleared.
   Bytes backgrounds() const;

   /// The sprites' tiles as bytes.
   Bytes sprite_tiles(const std::vector<SheetPlace>& places) const;

   /// What lies where, in words.
   std::vector<std::string> lines() const;

private:
   void write_tiles(Bytes& memory, const PlanLayer& layer) const;
   void write_map(Bytes& memory, const PlanLayer& layer) const;

   const ScreenPlan& plan_;
   PlanAssets& assets_;
   std::map<int, PlanLayer> layers_;
   std::vector<PlanWindow> windows_;
};

} // namespace jasper
