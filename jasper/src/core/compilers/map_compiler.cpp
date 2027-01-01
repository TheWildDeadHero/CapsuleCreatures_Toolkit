/// @file
/// See map_compiler.h.
#include "compilers/map_compiler.h"

#include <algorithm>
#include <array>
#include <climits>
#include <cstdint>
#include <unordered_set>
#include <utility>

#include "compilers/manifests.h"
#include "compilers/tileset_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::map_compiler
{

namespace
{

using tileset_compiler::kMaxEntry;
using manifests::Keys;

constexpr int kMinChunkPosition = -2048;
constexpr int kMaxChunkPosition = 2047;

/// Chunk positions the rectangle around a map's chunks may hold (64 x 64).
constexpr int kMaxChunkPositions = 4096;


/// Parts of a dictionary entry: "tileset/metatile".
constexpr size_t kNameParts = 2;

constexpr size_t kMaxOverrideSets = 32;

/// @name Map flags
///@{
constexpr int kNoRun = 1;         ///< Running is off.
constexpr int kEscapePoint = 2;   ///< An escape rope leads here.
///@}

const Keys kMapKeys = {
   "schema", "id", "tilesets", "layers", "metatiles", "behaviors", "chunks", "border", "backdrop", "encounters",
   "area", "events", "objects", "location", "can_run", "darkness", "tags", "kind", "escape_point", "object_view",
   "stacked_objects", "unpainted_events", "override_sets", "rule_modules", "flight_menu", "transition", "fade_rules",
};

/// Keys the world's tree of worlds resolves before a map is compiled; a map of a world without one cannot use them.
constexpr std::array<std::string_view, 4> kTreeOnlyKeys = {"flight_menu", "rule_modules", "transition", "fade_rules"};

const Keys kLayerKeys = {"bg", "priority", "content", "purpose"};
const Keys kChunkKeys = {"at", "cells", "layers"};
const Keys kBorderKeys = {"size", "layers", "phase"};
const Keys kOverrideSetKeys = {"name", "persist", "cells"};
const Keys kPersistKeys = {"flag", "var", "value"};
const Keys kOverrideCellKeys = {"cell", "layer", "metatile", "entries"};

/// Layer purposes in the order the engine's message lists them.
constexpr std::string_view kPurposeList =
   "unused, terrain, geometry, canopy, infrastructure, backdrop, environment_effect";

/// Names in a message, or a word for none.
std::string listed_or(const std::vector<std::string>& names, std::string_view none)
{
   return names.empty() ? std::string(none) : join(names, ", ");
}

/// Whether every entry of a list is text, each once.
bool are_distinct_texts(const json::Array& listed)
{
   return distinct(listed.texts()).size() == listed.size();
}

/// Reads a chunk's 8 x 8 grid.
/// @param convert  (value, location) -> cell
template <typename T, typename Convert>
std::vector<T> grid_values(const json::Value& value, const Convert& convert, const std::string& at,
                           const std::string& problem)
{
   auto is_row = [](const json::Value& row) { return row.array() != nullptr && row.array()->size() == kChunk; };
   const json::Array* rows = value.array();

   if (rows == nullptr || rows->size() != kChunk || !std::all_of(rows->begin(), rows->end(), is_row))
   {
      throw ManifestError(problem);
   }

   std::vector<T> values;
   values.reserve(kChunkCells);

   for (size_t y = 0; y < kChunk; y++)
   {
      for (size_t x = 0; x < kChunk; x++)
      {
         // The location is only put together for a value that needs it.
         auto where = [&] { return message(at, " cell ", x, ",", y); };
         values.push_back(convert((*(*rows)[y].array())[x], where));
      }
   }

   return values;
}

/// Two whole numbers of an object, each in a range of its own.
template <typename Highest>
std::pair<int, int> read_pair(const json::Object& from, std::string_view key, int missing, int lowest,
                              const Highest& highest, const std::string& at)
{
   json::Value value = from.get(key, json::Array{missing, missing});
   const json::Array* values = value.array();

   if (values == nullptr || values->size() < kPairSize)
   {
      throw ManifestError(message(at, ": ", key, " must be two whole numbers"));
   }

   int first = manifests::integer((*values)[0], lowest, highest(0), at);
   int second = manifests::integer((*values)[1], lowest, highest(1), at);
   return {first, second};
}

/// One run of the compiler.
class Compiler
{
public:
   Compiler(const std::string& name, const json::Object& source, const Tilesets& tilesets, const WorldRules& rules) :
      where_("map " + json::repr(name)),
      stripped_(manifests::map_without_extensions(*manifests::strip(source).object())),
      map_(checked_map(stripped_, where_)), tilesets_(tilesets), rules_(rules)
   {
      out_.name = name;
   }

   CompiledMap run()
   {
      if (!map_.get("schema").is(kMapSchema))
      {
         throw ManifestError(message(where_, ": schema must be '", kMapSchema, "'"));
      }

      read_tilesets();
      read_layers();
      read_dictionary();
      read_behaviors();

      if (draws_from_fixed())
      {
         load_fixed();
      }
      else
      {
         pack_tiles();
      }

      if (out_.tiles.size() > kMaxTiles)
      {
         throw ManifestError(message(where_, ": ", out_.tiles.size(), " unique tiles; the map's VRAM holds ",
                                     kMaxTiles));
      }

      read_chunks();
      read_border();
      out_.backdrop = Color5::parse(map_.get("backdrop", kDefaultBackdrop), where_ + " backdrop");
      bool can_run = read_flag("can_run", true);
      MapFieldRules field = MapFieldRules::read(map_, rules_.tags, rules_.darkest, where_);
      out_.darkness = field.darkness;
      out_.tags = field.tags;
      out_.flags = (can_run ? 0 : kNoRun) | (field.is_escape_point ? kEscapePoint : 0);
      MapFieldRules::check_kind(map_, rules_.kinds, where_);
      read_object_view();
      read_override_sets();
      out_.key = manifests::asset_key("map", out_.name, where_);
      return std::move(out_);
   }

private:
   /// A dictionary entry, resolved.
   struct Resolved
   {
      const Tileset* tileset;
      const Metatile* metatile;
   };

   /// A map's manifest, once its keys are known to be ones it may have.
   static const json::Object& checked_map(const json::Value& given, const std::string& at)
   {
      for (std::string_view key : kTreeOnlyKeys)
      {
         if (given.object() != nullptr && given.object()->contains(key))
         {
            throw ManifestError(message(at, ": ", key, " needs the world's worlds tree"));
         }
      }

      return manifests::check_keys(given, kMapKeys, at);
   }

   // -- what the map uses ---------------------------------------------------------------------------------------------

   void read_tilesets()
   {
      const json::Value& raw = map_.get("tilesets");

      if (raw.is_null())
      {
         return;
      }

      if (raw.array() == nullptr || !are_distinct_texts(*raw.array()))
      {
         throw ManifestError(where_ + ": tilesets lists tileset names, each once");
      }

      uses_ = raw.array()->texts();

      for (const std::string& name : *uses_)
      {
         if (!tilesets_.contains(name))
         {
            throw ManifestError(message(where_, ": tilesets: unknown tileset ", json::repr(name)));
         }
      }
   }

   void read_layers()
   {
      json::Value raw = map_.get("layers", json::Array());

      if (raw.array() == nullptr || raw.array()->size() > kMaxLayers)
      {
         throw ManifestError(message(where_, ": layers lists up to ", kMaxLayers, " tile layers"));
      }

      for (size_t i = 0; i < raw.array()->size(); i++)
      {
         std::string at = message(where_, " layer ", i);
         const json::Object& layer = manifests::check_keys((*raw.array())[i], kLayerKeys, at);
         int bg = manifests::integer(layer.get("bg"), 0, kMaxBg, at + " bg");

         if (std::any_of(out_.layers.begin(), out_.layers.end(), [&](const auto& other) { return other.bg == bg; }))
         {
            throw ManifestError(message(at, ": BG", bg, " already holds another layer"));
         }

         if (!layer.get("content", kLayerContent).is(kLayerContent))
         {
            throw ManifestError(message(at, ": content must be one of ", kLayerContent, " (other kinds come later)"));
         }

         json::Value purpose = layer.get("purpose", kDefaultPurpose);

         if (std::none_of(kPurposes.begin(), kPurposes.end(), [&](auto known) { return purpose.is(known); }))
         {
            throw ManifestError(message(at, ": purpose must be one of ", kPurposeList));
         }

         out_.layers.push_back({bg, manifests::integer(layer.get("priority", bg), 0, kMaxPriority, at + " priority")});
      }
   }

   /// A map's "metatiles" as a list: "all" is every metatile of its tilesets.
   json::Value listed_dictionary() const
   {
      json::Value raw = map_.get("metatiles", json::Array());

      if (!raw.is(kAllMetatiles))
      {
         return raw;
      }

      if (!uses_)
      {
         throw ManifestError(where_ + ": metatiles \"all\" needs the map's tilesets");
      }

      json::Array every;

      for (const std::string& tileset : *uses_)
      {
         for (const auto& [metatile, definition] : tilesets_.at(tileset)->metatiles)
         {
            every.add(tileset + "/" + metatile);
         }
      }

      return every;
   }

   void read_dictionary()
   {
      json::Value raw = listed_dictionary();

      if (raw.array() == nullptr || raw.array()->size() > kMaxMetatiles)
      {
         throw ManifestError(message(where_, ": metatiles needs up to ", kMaxMetatiles,
                                     " \"tileset/metatile\" names"));
      }

      for (size_t i = 0; i < raw.array()->size(); i++)
      {
         const json::Value& entry = (*raw.array())[i];
         std::string at = message(where_, " metatiles ", i);
         std::vector<std::string> parts = entry.text() != nullptr ? split(*entry.text(), '/')
                                                                  : std::vector<std::string>();

         if (parts.size() != kNameParts)
         {
            throw ManifestError(message(at, ": expected \"tileset/metatile\", got ", json::repr(entry)));
         }

         auto tileset = tilesets_.find(parts[0]);

         if (tileset == tilesets_.end())
         {
            throw ManifestError(message(at, ": unknown tileset ", json::repr(parts[0])));
         }

         if (uses_ && !contains(*uses_, parts[0]))
         {
            throw ManifestError(message(at, ": ", json::repr(entry), " is from tileset ", json::repr(parts[0]),
                                        ", which the map's tilesets (", listed_or(*uses_, "none"), ") leave out"));
         }

         const Metatile* metatile = tileset->second->metatiles.find(parts[1]);

         if (metatile == nullptr)
         {
            throw ManifestError(message(at, ": tileset ", json::repr(parts[0]), " has no metatile ",
                                        json::repr(parts[1])));
         }

         out_.dictionary.push_back(*entry.text());
         metatiles_.push_back({tileset->second.get(), metatile});
      }
   }

   void read_behaviors()
   {
      json::Value raw = map_.get("behaviors", json::Array{rules_.behaviors.front()});

      if (raw.array() == nullptr || raw.array()->empty() || raw.array()->size() > kMaxBehaviors)
      {
         throw ManifestError(message(where_, ": behaviors lists 1-", kMaxBehaviors, " world behavior names"));
      }

      for (size_t i = 0; i < raw.array()->size(); i++)
      {
         const json::Value& entry = (*raw.array())[i];
         int index = entry.text() != nullptr ? index_of(rules_.behaviors, *entry.text()) : -1;

         if (index < 0)
         {
            throw ManifestError(message(where_, " behaviors ", i, ": unknown behavior ", json::repr(entry),
                                        " (the world's: ", join(rules_.behaviors, ", "), ")"));
         }

         behaviors_.push_back(index);
      }
   }

   // -- tiles and palettes --------------------------------------------------------------------------------------------

   /// Adds a tile to VRAM and notes where each of its orientations is found.
   void add_tile(const Tile& tile)
   {
      int index = static_cast<int>(out_.tiles.size());

      for (int flips : Tile::kOrientations)
      {
         tile_index_.try_emplace(tile.flipped(flips), index, flips);
      }

      out_.tiles.push_back(tile);
   }

   /// Gives every tile the map's metatiles draw a place in VRAM, equal tiles (also flipped ones) only once, and every
   /// palette a bank in order of first use.
   void pack_tiles()
   {
      // Tile 0 is transparent.
      add_tile(Tile{});
      std::vector<const Tileset*> used;

      for (const Resolved& entry : metatiles_)
      {
         if (std::find(used.begin(), used.end(), entry.tileset) == used.end())
         {
            used.push_back(entry.tileset);
         }
      }

      for (const Tileset* tileset : used)
      {
         place_animations(*tileset);
      }

      check_animations();

      for (const Resolved& entry : metatiles_)
      {
         std::array<int, kMetatileTiles> entries{};

         for (size_t i = 0; i < entries.size(); i++)
         {
            const std::optional<TileRef>& tile = entry.metatile->tiles[i];
            entries[i] = tile ? map_entry(*entry.tileset, *tile) : 0;
         }

         out_.metatiles.push_back(entries);
      }
   }

   /// Gives the tiles a tileset's animations overwrite places of their own.
   void place_animations(const Tileset& tileset)
   {
      for (const TileAnimation& animation : tileset.animations)
      {
         MapAnimation placed = {tileset.name + "/" + animation.name, animation, {}};

         for (const AnimationTarget& target : animation.targets)
         {
            const Sheet& sheet = tileset.sheets.at(target.sheet);
            placed.first.push_back(static_cast<int>(out_.tiles.size()));

            for (int tile = target.first; tile < target.first + animation.count; tile++)
            {
               animated_[{&sheet, tile}] = static_cast<int>(out_.tiles.size());
               out_.tiles.push_back(sheet.tile(tile, where_));
            }

            bank_of(tileset, sheet);
         }

         out_.animations.push_back(std::move(placed));
      }
   }

   int map_entry(const Tileset& tileset, const TileRef& wanted)
   {
      const Sheet& sheet = tileset.sheets.at(wanted.sheet);
      int bank = bank_of(tileset, sheet) << kEntryBankShift;
      auto moving = animated_.find({&sheet, wanted.index});

      if (moving != animated_.end())
      {
         return moving->second | wanted.flips | bank;
      }

      Tile tile = sheet.tile(wanted.index, where_);

      if (!tile_index_.contains(tile))
      {
         add_tile(tile);
      }

      // The stored tile may be a flipped copy: combining both flips gives the one to draw.
      auto [index, flips] = tile_index_.at(tile);
      return index | (flips ^ wanted.flips) | bank;
   }

   int bank_of(const Tileset& tileset, const Sheet& sheet)
   {
      auto [found, is_new] = banks_.try_emplace(sheet.group, static_cast<int>(out_.palettes.size()));

      if (is_new)
      {
         out_.palettes.push_back(tileset.palettes.at(sheet.group));

         if (out_.palettes.size() > kMaxPalettes)
         {
            throw ManifestError(message(where_, ": uses ", out_.palettes.size(), " palettes; a map has ", kMaxPalettes,
                                        " (fixed palettes for now; per-chunk palette streaming comes later)"));
         }
      }

      return found->second;
   }

   void check_animations() const
   {
      if (out_.animations.size() > kMaxAnimations)
      {
         throw ManifestError(message(where_, ": ", out_.animations.size(), " tile animations; at most ",
                                     kMaxAnimations));
      }

      size_t more = 0;

      for (const MapAnimation& animation : out_.animations)
      {
         more += animation.first.size() - 1;
      }

      if (more > tileset_compiler::kMaxAnimationTargets)
      {
         throw ManifestError(message(where_, ": its animations have ", more, " more targets; at most ",
                                     tileset_compiler::kMaxAnimationTargets));
      }
   }

   bool draws_from_fixed() const
   {
      auto is_fixed = [&](const std::string& name) { return tilesets_.at(name)->place.has_value(); };
      return (uses_ && std::any_of(uses_->begin(), uses_->end(), is_fixed)) ||
             std::any_of(metatiles_.begin(), metatiles_.end(),
                         [](const Resolved& entry) { return entry.tileset->place.has_value(); });
   }

   /// Loads each fixed tileset at its place: no renumbering and no removal of equal tiles.
   void load_fixed()
   {
      if (!uses_ || std::any_of(uses_->begin(), uses_->end(),
                                [&](const std::string& name) { return !tilesets_.at(name)->place; }))
      {
         throw ManifestError(where_ + ": a map drawing from fixed tilesets lists its tilesets, all of them fixed");
      }

      int tile_count = 0;
      int bank_count = 0;

      for (const std::string& name : *uses_)
      {
         const FixedPlace& place = *tilesets_.at(name)->place;
         tile_count = std::max(tile_count, place.tile + place.tiles);
         bank_count = std::max(bank_count, place.palette + place.palettes);
      }

      std::vector<std::string> tile_owner(static_cast<size_t>(tile_count));
      std::vector<std::string> bank_owner(static_cast<size_t>(bank_count));
      out_.tiles.resize(tile_owner.size());
      out_.palettes.resize(bank_owner.size());

      for (const std::string& name : *uses_)
      {
         const Tileset& tileset = *tilesets_.at(name);
         const FixedPlace& place = *tileset.place;
         claim(tile_owner, place.tile, place.tiles, name, "VRAM tile");
         claim(bank_owner, place.palette, place.palettes, name, "palette bank");
         load_place(tileset, place);
      }

      for (const Resolved& entry : metatiles_)
      {
         out_.metatiles.push_back(entry.metatile->entries);
      }

      check_animations();
   }

   void load_place(const Tileset& tileset, const FixedPlace& place)
   {
      const Sheet& sheet = tileset.sheets.at(place.sheet);

      for (int i = 0; i < sheet.tile_count(); i++)
      {
         out_.tiles[static_cast<size_t>(place.tile + i)] = sheet.tile(i, where_);
      }

      std::copy(tileset.bank_colors.begin(), tileset.bank_colors.end(), out_.palettes.begin() + place.palette);

      for (const TileAnimation& animation : tileset.animations)
      {
         MapAnimation placed = {tileset.name + "/" + animation.name, animation, {}};

         for (const AnimationTarget& target : animation.targets)
         {
            placed.first.push_back(place.tile + target.first);
         }

         out_.animations.push_back(std::move(placed));
      }
   }

   /// Notes who owns a range, refusing one that has an owner.
   void claim(std::vector<std::string>& owner, int first, int count, const std::string& tileset,
              std::string_view what) const
   {
      for (int i = first; i < first + count; i++)
      {
         std::string& current = owner[static_cast<size_t>(i)];

         if (!current.empty())
         {
            throw ManifestError(message(where_, ": tilesets ", json::repr(current), " and ", json::repr(tileset),
                                        " both place ", what, " ", i));
         }

         current = tileset;
      }
   }

   // -- chunks and border ---------------------------------------------------------------------------------------------

   void read_chunks()
   {
      json::Array listed = manifests::list(map_, "chunks", where_ + ": chunks must be a list");
      std::unordered_map<Cell, size_t, CellHash> seen;

      for (size_t i = 0; i < listed.size(); i++)
      {
         std::string at = message(where_, " chunk ", i);
         const json::Object& chunk = manifests::check_keys(listed[i], kChunkKeys, at);
         const json::Array* position = chunk.array("at");

         if (position == nullptr || position->size() != kPairSize)
         {
            throw ManifestError(at + ": at must be [chunk x, chunk y]");
         }

         CompiledChunk compiled;
         compiled.at.x = manifests::integer((*position)[0], kMinChunkPosition, kMaxChunkPosition, at);
         compiled.at.y = manifests::integer((*position)[1], kMinChunkPosition, kMaxChunkPosition, at);
         auto [first, is_new] = seen.try_emplace(compiled.at, i);

         if (!is_new)
         {
            throw ManifestError(message(at, ": chunk ", compiled.at.x, ",", compiled.at.y,
                                        " appears twice (also chunk ", first->second, ")"));
         }

         auto convert = [&](const json::Value& value, const auto& where) { return attribute(value, where); };
         compiled.cells = grid_values<uint32_t>(chunk.get("cells"), convert, at,
                                                message(at, ": cells must be ", kChunk, " rows of ", kChunk,
                                                        " attribute cells or null"));
         compiled.layers = read_grids(chunk, at);
         out_.chunks.push_back(std::move(compiled));
      }

      if (out_.chunks.empty())
      {
         // A blank map is one unpainted chunk.
         out_.chunks.push_back({Cell{}, std::vector<uint32_t>(kChunkCells, kUnpainted),
                                {out_.layers.size(), std::vector<uint16_t>(kChunkCells, kNoMetatile)}});
      }

      std::stable_sort(out_.chunks.begin(), out_.chunks.end(), [](const CompiledChunk& a, const CompiledChunk& b)
      {
         return std::pair(a.at.y, a.at.x) < std::pair(b.at.y, b.at.x);
      });

      span_chunks();
   }

   std::vector<std::vector<uint16_t>> read_grids(const json::Object& chunk, const std::string& at) const
   {
      json::Value raw = chunk.get("layers", json::Array());

      if (raw.array() == nullptr || raw.array()->size() > out_.layers.size())
      {
         throw ManifestError(message(at, ": layers holds one grid per tile layer (", out_.layers.size(), ")"));
      }

      std::vector<std::vector<uint16_t>> grids;

      for (size_t k = 0; k < out_.layers.size(); k++)
      {
         if (k >= raw.array()->size() || (*raw.array())[k].is_null())
         {
            grids.emplace_back(kChunkCells, kNoMetatile);
            continue;
         }

         std::string here = message(at, " layer ", k);
         auto convert = [&](const json::Value& value, const auto& where) { return metatile(value, where); };
         grids.push_back(grid_values<uint16_t>((*raw.array())[k], convert, here,
                                               message(here, ": needs ", kChunk, " rows of ", kChunk,
                                                       " dictionary indices or null")));
      }

      return grids;
   }

   /// An attribute cell with the map's behavior number replaced by the world's.
   template <typename Where>
   uint32_t attribute(const json::Value& value, const Where& where) const
   {
      if (value.is_null())
      {
         return kUnpainted;
      }

      const int64_t* number = value.integer();

      if (number == nullptr || *number < 0 || *number > attribute_cell::kCellBits)
      {
         manifests::integer(value, 0, static_cast<int>(attribute_cell::kCellBits), where());
      }

      size_t behavior = static_cast<size_t>(attribute_cell::get(*number, AttributeField::Behavior));

      if (behavior >= behaviors_.size())
      {
         throw ManifestError(message(where(), ": behavior index ", behavior, " is past the map's behaviors (",
                                     behaviors_.size(), ")"));
      }

      return static_cast<uint32_t>(attribute_cell::with(*number, AttributeField::Behavior, behaviors_[behavior]));
   }

   template <typename Where>
   uint16_t metatile(const json::Value& value, const Where& where) const
   {
      if (value.is_null())
      {
         return kNoMetatile;
      }

      const int64_t* number = value.integer();
      int highest = static_cast<int>(out_.dictionary.size()) - 1;

      if (number == nullptr || *number < 0 || *number > highest)
      {
         manifests::integer(value, 0, highest, where() + (highest >= 0 ? "" : " (the map has no metatiles)"));
      }

      return static_cast<uint16_t>(*number);
   }

   /// The rectangle around the chunks, and where each one is.
   void span_chunks()
   {
      Cell lowest = out_.chunks.front().at;
      Cell highest = lowest;

      for (size_t i = 0; i < out_.chunks.size(); i++)
      {
         Cell at = out_.chunks[i].at;
         lowest = {std::min(lowest.x, at.x), std::min(lowest.y, at.y)};
         highest = {std::max(highest.x, at.x), std::max(highest.y, at.y)};
         out_.chunk_index[at] = i;
      }

      out_.grid = CellArea::between(lowest, highest);

      if (out_.grid.w * out_.grid.h > kMaxChunkPositions)
      {
         throw ManifestError(message(where_, ": chunks span ", out_.grid.w, "x", out_.grid.h, "; at most ",
                                     kMaxChunkPositions, " chunk positions (64x64)"));
      }
   }

   void read_border()
   {
      std::string at = where_ + " border";
      json::Value raw = map_.get("border", json::Object());
      const json::Object& border = manifests::check_keys(raw, kBorderKeys, at);
      auto [w, h] = read_pair(border, "size", 1, 1, [](int) { return kMaxBorderSize; }, at);
      size_t cells = static_cast<size_t>(w * h);
      json::Value patterns = border.get("layers", json::Array());

      if (patterns.array() == nullptr || patterns.array()->size() > out_.layers.size())
      {
         throw ManifestError(message(at, ": layers holds one pattern per tile layer (", out_.layers.size(), ")"));
      }

      for (size_t k = 0; k < out_.layers.size(); k++)
      {
         std::vector<uint16_t> pattern(cells, kNoMetatile);

         if (k < patterns.array()->size())
         {
            const json::Array* listed = (*patterns.array())[k].array();

            if (listed == nullptr || listed->size() != cells)
            {
               throw ManifestError(message(at, " layer ", k, ": needs ", cells, " dictionary indices or null"));
            }

            for (size_t i = 0; i < cells; i++)
            {
               const json::Value& value = (*listed)[i];
               pattern[i] = value.is_null() ? kNoMetatile : static_cast<uint16_t>(manifests::integer(
                  value, 0, static_cast<int>(out_.dictionary.size()) - 1, message(at, " layer ", k)));
            }
         }

         out_.border.push_back(std::move(pattern));
      }

      auto [x, y] = read_pair(border, "phase", 0, 0, [&, w = w, h = h](int side) { return (side == 0 ? w : h) - 1; },
                              at);
      out_.border_area = {x, y, w, h};
   }

   // -- the map's rules -----------------------------------------------------------------------------------------------

   bool read_flag(std::string_view key, bool missing) const
   {
      json::Value value = map_.get(key, missing);

      if (value.flag() == nullptr)
      {
         throw ManifestError(message(where_, ": ", key, " must be true or false"));
      }

      return *value.flag();
   }

   void read_object_view()
   {
      const json::Value& raw = map_.get("object_view");

      if (raw.is_null())
      {
         return;
      }

      if (raw.array() == nullptr || raw.array()->size() != out_.object_view.size())
      {
         throw ManifestError(where_ + ": object_view must be [left, right, up, down]");
      }

      for (size_t i = 0; i < out_.object_view.size(); i++)
      {
         out_.object_view[i] =
            manifests::integer((*raw.array())[i], 0, CompiledMap::kMaxViewCells, where_ + " object_view");
      }

      if (out_.object_view == decltype(out_.object_view){})
      {
         throw ManifestError(where_ + ": object_view needs a cell on some side (leave it out to spawn every object)");
      }
   }

   // -- override sets -------------------------------------------------------------------------------------------------

   void read_override_sets()
   {
      json::Value raw = map_.get("override_sets", json::Array());

      if (raw.array() == nullptr || raw.array()->size() > kMaxOverrideSets)
      {
         throw ManifestError(message(where_, ": override_sets lists up to ", kMaxOverrideSets, " sets"));
      }

      for (size_t i = 0; i < raw.array()->size(); i++)
      {
         std::string at = message(where_, " override set ", i);
         const json::Object& given = manifests::check_keys((*raw.array())[i], kOverrideSetKeys, at);
         const std::string* name = given.text("name");
         auto has_name = [&](const OverrideSet& other) { return other.name == *name; };

         if (name == nullptr || !is_identifier(*name) ||
             std::any_of(out_.override_sets.begin(), out_.override_sets.end(), has_name))
         {
            throw ManifestError(at + ": needs a unique name (letters, digits, '_')");
         }

         OverrideSet set;
         set.name = *name;
         read_persist(given, set, at + " persist");
         read_override_cells(given, set, at);
         out_.override_sets.push_back(std::move(set));
      }
   }

   static void read_persist(const json::Object& given_set, OverrideSet& set, const std::string& at)
   {
      set.persist = "map";

      if (!given_set.contains("persist"))
      {
         return;
      }

      const json::Object& given = manifests::check_keys(given_set.get("persist"), kPersistKeys, at);
      bool is_flag = given.contains("flag");
      bool is_var = given.contains("var");

      if (is_flag == is_var || given.contains("value") != is_var)
      {
         throw ManifestError(at + ": needs a flag, or a var and a value");
      }

      set.persist = is_flag ? "flag" : "var";

      if (is_var)
      {
         set.value = manifests::integer(given.get("value"), INT16_MIN, INT16_MAX, at + " value");

         if (set.value == 0)
         {
            throw ManifestError(at + ": the value must not be 0 (clearing the set writes 0)");
         }
      }

      const std::string* name = given.text(set.persist);

      if (name == nullptr)
      {
         throw ManifestError(message(at, ": ", set.persist, " must be text"));
      }

      set.persist_name = *name;
   }

   void read_override_cells(const json::Object& given, OverrideSet& set, const std::string& at) const
   {
      const json::Array* cells = given.array("cells");

      if (cells == nullptr || cells->empty())
      {
         throw ManifestError(at + ": cells lists the cells it changes");
      }

      for (size_t k = 0; k < cells->size(); k++)
      {
         std::string here = message(at, " cell ", k);
         OverrideCell change = read_override_cell((*cells)[k], here);
         auto is_same = [&](const OverrideCell& other)
         {
            return other.cell == change.cell && other.layer == change.layer;
         };

         if (std::any_of(set.cells.begin(), set.cells.end(), is_same))
         {
            throw ManifestError(message(here, ": the set changes ", change.cell.x, ",", change.cell.y, " layer ",
                                        change.layer, " twice"));
         }

         set.cells.push_back(std::move(change));
      }
   }

   OverrideCell read_override_cell(const json::Value& value, const std::string& at) const
   {
      const json::Object& given = manifests::check_keys(value, kOverrideCellKeys, at);
      const json::Array* position = given.array("cell");

      if (position == nullptr || position->size() != kPairSize)
      {
         throw ManifestError(at + ": cell must be [x, y]");
      }

      OverrideCell change;
      change.cell.x = manifests::integer((*position)[0], INT16_MIN, INT16_MAX, at);
      change.cell.y = manifests::integer((*position)[1], INT16_MIN, INT16_MAX, at);

      if (!out_.chunk_index.contains(chunk_of(change.cell)))
      {
         throw ManifestError(message(at, ": ", change.cell.x, ",", change.cell.y, " is outside the map's chunks"));
      }

      bool has_layers = !out_.layers.empty();
      std::string note = has_layers ? message("(the map has ", out_.layers.size(), " layers)")
                                    : "(the map has no layers)";
      change.layer = manifests::integer(given.get("layer", has_layers ? json::Value(0) : json::Value()), 0,
                                        static_cast<int>(out_.layers.size()) - 1, message(at, " layer ", note));

      if (given.contains("metatile") == given.contains("entries"))
      {
         throw ManifestError(at + ": needs a metatile (or null) or four entries");
      }

      if (given.contains("entries"))
      {
         change.entries = read_entries(given, at);
         return change;
      }

      const json::Value& metatile = given.get("metatile");
      int index = metatile.text() != nullptr ? index_of(out_.dictionary, *metatile.text()) : -1;

      if (!metatile.is_null() && index < 0)
      {
         throw ManifestError(message(at, ": metatile ", json::repr(metatile), " is not in the map's metatiles"));
      }

      change.metatile = metatile.is_null() ? kNoMetatile : index;
      return change;
   }

   static std::array<int, kMetatileTiles> read_entries(const json::Object& given, const std::string& at)
   {
      const json::Array* listed = given.array("entries");
      std::array<int, kMetatileTiles> entries{};

      if (listed == nullptr || listed->size() != entries.size())
      {
         throw ManifestError(message(at, ": entries are ", kMetatileTiles, " map entries"));
      }

      for (size_t i = 0; i < entries.size(); i++)
      {
         entries[i] = manifests::integer((*listed)[i], 0, kMaxEntry, at + " entries");
      }

      return entries;
   }

   std::string where_;
   json::Value stripped_;
   const json::Object& map_;
   const Tilesets& tilesets_;
   const WorldRules& rules_;
   CompiledMap out_;

   std::optional<std::vector<std::string>> uses_;   ///< The tilesets the map lists; nothing without a list.
   std::vector<Resolved> metatiles_;                ///< The dictionary, resolved.
   std::vector<int> behaviors_;                     ///< The world's number of each of the map's behaviors.

   /// Where a tile is in VRAM, and the flips that turn the stored one into it.
   std::unordered_map<Tile, std::pair<int, int>, TileHash> tile_index_;

   /// The VRAM tile of each tile an animation overwrites, by sheet and number.
   std::map<std::pair<const Sheet*, int>, int> animated_;

   /// The bank of each palette group.
   std::map<std::string, int> banks_;
};

} // namespace

CompiledMap compile(const std::string& name, const json::Object& source, const Tilesets& tilesets,
                    const WorldRules& rules)
{
   return Compiler(name, source, tilesets, rules).run();
}

} // namespace jasper::map_compiler
