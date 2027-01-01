/// @file
/// Changes of a fixed tileset: one whose sheet, palette banks and metatiles are used as they are, at a place in video
/// memory of its own. Functions that change one belong inside its document's edit().
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/tileset_rules.h"
#include "json/value.h"

namespace jasper::fixed_tileset
{

inline constexpr const char* kBlack = "#000000";

/// The highest palette bank a map entry names.
inline constexpr int kMaxBank = tileset_compiler::kMaxEntry >> kEntryBankShift;

/// A map entry in its parts.
struct Entry
{
   int64_t tile = 0;
   int flips = 0;
   int64_t bank = 0;

   static Entry from(int64_t number);

   /// The entry as one number; a tile or bank out of range is refused.
   int64_t number() const;
};

/// Where a fixed tileset loads, or null for another one.
const json::Object* place_of(const json::Object& tileset);

/// Changes where the tileset loads. An empty tileset, or one of indexed sheets, becomes a fixed one.
void set_place(json::Object& tileset, const std::vector<std::pair<std::string, json::Value>>& fields);

/// The colors of the banks the tileset lists.
std::vector<std::vector<std::string>> banks(const json::Object& tileset);

/// Changes a color. Banks up to its own are added when they are missing.
void set_color(json::Object& tileset, int bank, int entry, const std::string& color);
void remove_last_bank(json::Object& tileset);

/// Adds a metatile of four entries of the place's first tile.
/// @return its name
std::string add_metatile(json::Object& tileset, const std::string& wanted);

/// Changes a raw entry of a metatile; nothing clears it.
void set_entry(json::Object& tileset, const std::string& name, int slot, const std::optional<Entry>& entry);

/// The bank the metatiles draw a tile of the place in, or nothing.
std::optional<int> bank_of_tile(const json::Object& tileset, int64_t at);

} // namespace jasper::fixed_tileset
