/// @file
/// See door_compiler.h.
#include "compilers/assets/door_compiler.h"

#include <climits>
#include <map>

#include "compilers/assets/direction_grid.h"
#include "compilers/assets/sprite_compiler.h"
#include "compilers/assets/tile_packing.h"
#include "json/json_text.h"

namespace jasper::doors
{

namespace
{

/// Map entries of a metatile on one layer.
constexpr size_t kCellEntries = 4;

constexpr int kMaxEntry = 0xFFFF;
constexpr int kMaxBank = 15;
constexpr int kBankShift = 12;
constexpr size_t kPair = 2;
constexpr size_t kMaxListed = sprites::kMaxAnimationFrames;

const manifests::Keys kSheetKeys = {"image", "indexed", "size", "shapes"};
const manifests::Keys kEntryKeys = {"tile", "palette", "flip"};
const manifests::Keys kSoundKeys = {"open", "close"};

const std::map<std::string, int> kFlips = {
   {"", 0}, {"h", Tile::kFlipH}, {"v", Tile::kFlipV}, {"hv", Tile::kFlipH | Tile::kFlipV},
};

/// The cells a door's map entries are for.
struct Cells
{
   size_t count;                 ///< How many metatiles.
   size_t layers;                ///< Layers of each.
   std::optional<int> load_at;   ///< The first map tile of a frame; nothing: entries are plain numbers.
   int frame_tiles;              ///< Tiles of a frame.
};

std::vector<Tile> sheet_of(const json::Object& asset, AssetInput& input, const std::string& where)
{
   if (asset.contains("frames"))
   {
      throw ManifestError(where + ": a tiles door gives a sheet and entries (frames are an override door's)");
   }

   return tile_packing::cut_all(sheet_picture(asset.get("sheet"), input, where + " sheet"));
}

/// Adds where the tiles of a frame load.
void read_loading(const json::Object& asset, size_t sheet_tiles, Cells& cells, const std::string& where)
{
   if (!asset_input::is_number(asset.get("frame_tiles"), 1, kMapTiles))
   {
      throw ManifestError(where + ": frame_tiles is the tiles of one frame");
   }

   cells.frame_tiles = static_cast<int>(asset.integer("frame_tiles", 0));
   auto frame_tiles = static_cast<size_t>(cells.frame_tiles);

   if (sheet_tiles % frame_tiles != 0 || sheet_tiles / frame_tiles > kMaxListed)
   {
      throw ManifestError(message(where, ": the sheet's ", sheet_tiles, " tiles are not whole frames of ",
                                  frame_tiles));
   }

   int last = kMapTiles - cells.frame_tiles;
   bool is_end = asset.get("load_at", kLoadAtEnd).is(kLoadAtEnd);
   cells.load_at = is_end ? last
                          : asset_input::number(asset, "load_at", {0, last, last},
                                                message(where, ": load_at is \"end\" or a map tile 0-", last));
}

int entry_of(const json::Value& value, const Cells& cells, const std::string& where)
{
   if (value.integer() != nullptr)
   {
      if (!asset_input::is_number(value, 0, kMaxEntry))
      {
         throw ManifestError(message(where, ": a map entry is 0-", kMaxEntry));
      }

      return static_cast<int>(*value.integer());
   }

   if (!cells.load_at || value.object() == nullptr)
   {
      throw ManifestError(message(where, ": an entry is a map entry",
                                  cells.load_at ? " or {\"tile\", \"palette\", \"flip\"}" : ""));
   }

   const json::Object& given = manifests::check_keys(value, kEntryKeys, where);
   int last = cells.frame_tiles - 1;
   int tile = asset_input::number(given, "tile", {0, last, -1},
                                  message(where, ": tile is one of the frame's tiles, 0-", last));
   int bank = asset_input::number(given, "palette", {0, kMaxBank, 0},
                                  message(where, ": palette is a map palette bank 0-", kMaxBank));
   json::Value flip = given.get("flip", "");
   auto bits = flip.text() != nullptr ? kFlips.find(*flip.text()) : kFlips.end();

   if (bits == kFlips.end())
   {
      throw ManifestError(where + ": flip is h, v or hv");
   }

   return (*cells.load_at + tile) | bits->second | bank << kBankShift;
}

/// Adds the map entries of a door's cells.
void add_entries(std::vector<int>& entries, const json::Value& value, const Cells& cells, const std::string& where)
{
   const json::Array* listed = value.array();

   if (listed == nullptr || listed->size() != cells.count)
   {
      throw ManifestError(message(where, ": needs ", cells.count, " cells (top row first, left to right)"));
   }

   for (size_t c = 0; c < listed->size(); c++)
   {
      const json::Array* layers = (*listed)[c].array();

      if (layers == nullptr || layers->size() != cells.layers)
      {
         throw ManifestError(message(where, " cell ", c, ": needs ", cells.layers, " layers of ", kCellEntries,
                                     " entries"));
      }

      for (size_t k = 0; k < layers->size(); k++)
      {
         std::string at = message(where, " cell ", c, " layer ", k);
         const json::Array* layer = (*layers)[k].array();

         if (layer == nullptr || layer->size() != kCellEntries)
         {
            throw ManifestError(message(at, ": needs ", kCellEntries, " entries (top-left, top-right, bottom-left, ",
                                        "bottom-right)"));
         }

         for (const json::Value& entry : *layer)
         {
            entries.push_back(entry_of(entry, cells, at));
         }
      }
   }
}

/// Adds the map entries of an override door.
/// @return how many frames it has
size_t add_override_entries(std::vector<int>& entries, const json::Object& asset, const Cells& cells,
                            const std::string& where)
{
   for (const char* key : {"sheet", "frame_tiles", "load_at", "entries"})
   {
      if (asset.contains(key))
      {
         throw ManifestError(message(where, ": ", key, " is a tiles door's (an override door lists frames)"));
      }
   }

   const json::Array* listed = asset.array("frames");

   if (listed == nullptr || listed->empty() || listed->size() > kMaxListed)
   {
      throw ManifestError(message(where, ": frames lists 1-", kMaxListed, " frames of the cells' map entries"));
   }

   for (size_t i = 0; i < listed->size(); i++)
   {
      add_entries(entries, (*listed)[i], cells, message(where, " frame ", i));
   }

   return listed->size();
}

std::vector<DoorStep> steps_of(const json::Value& value, size_t frames, const std::string& where)
{
   const json::Array* listed = value.array();

   if (listed == nullptr || listed->empty() || listed->size() > kMaxListed)
   {
      throw ManifestError(message(where, ": needs 1-", kMaxListed, " steps [frame or \"closed\", ticks]"));
   }

   std::vector<DoorStep> steps;

   for (size_t i = 0; i < listed->size(); i++)
   {
      std::string at = message(where, " step ", i);
      const json::Array* pair = (*listed)[i].array();

      if (pair == nullptr || pair->size() != kPair)
      {
         throw ManifestError(at + ": a step is [frame or \"closed\", ticks]");
      }

      const json::Value& frame = (*pair)[0];
      const json::Value& ticks = (*pair)[1];
      int64_t last = static_cast<int64_t>(frames) - 1;

      if (!frame.is(kClosedWord) && !asset_input::is_number(frame, 0, last))
      {
         throw ManifestError(message(at, ": frame is 0-", last, " or \"closed\""));
      }

      if (!asset_input::is_number(ticks, 1, sprites::kMaxDuration))
      {
         throw ManifestError(message(at, ": ticks is 1-", sprites::kMaxDuration, " display frames"));
      }

      steps.push_back({frame.integer() != nullptr ? static_cast<int>(*frame.integer()) : kClosed,
                       static_cast<int>(*ticks.integer())});
   }

   return steps;
}

uint32_t sound_of(const json::Object& sounds, const char* part, const std::string& where)
{
   const json::Value& key = sounds.get(part);
   return key.is_null() ? 0 : asset_input::key_of(key, message(where, " sounds ", part));
}

} // namespace

const manifests::Keys kKeys = {"key",     "kind",    "cells",  "show", "layers", "sheet",  "frame_tiles",
                               "load_at", "entries", "frames", "open", "close",  "sounds", "exit"};

IndexedImage sheet_picture(const json::Value& value, AssetInput& input, const std::string& where)
{
   if (value.object() == nullptr)
   {
      throw ManifestError(where + ": sheet is an indexed image or shapes");
   }

   const json::Object& sheet = manifests::check_keys(value, kSheetKeys, where);

   if (!sheet.contains("image"))
   {
      auto size = asset_input::numbers(sheet.get("size"), Tile::kSize, INT_MAX);

      if (!size || size->size() != kPair || size->front() % Tile::kSize != 0 || size->back() % Tile::kSize != 0)
      {
         throw ManifestError(where + ": a shapes sheet needs \"size\": [w, h], multiples of 8 pixels");
      }

      return asset_input::draw(size->front(), size->back(), 0, sheet.get("shapes", json::Array()), kPaletteColors,
                               where);
   }

   const bool* is_indexed = sheet.get("indexed").flag();

   if (is_indexed == nullptr || !*is_indexed || sheet.contains("shapes") || sheet.contains("size"))
   {
      throw ManifestError(where + ": an image sheet is indexed (\"indexed\": true) and has no size or shapes");
   }

   if (!asset_input::is_relative_path(sheet.get("image")))
   {
      throw asset_input::not_relative(sheet.get("image"), where);
   }

   const std::string& path = *sheet.text("image");
   const IndexedImage& image = input.indices(path, where);

   if (image.w % Tile::kSize != 0 || image.h % Tile::kSize != 0 || !asset_input::is_4bpp(image))
   {
      throw ManifestError(message(where, ": ", path, " must be multiples of 8 pixels with palette indices 0-15"));
   }

   return image;
}

CompiledDoor compile(const json::Object& asset, AssetInput& input, const std::string& where)
{
   auto extent = asset_input::numbers(asset.get("cells", json::Array{1, 1}), 1, kMaxCells);

   if (!extent || extent->size() != kPair)
   {
      throw ManifestError(message(where, ": cells is [width, height], 1-", kMaxCells, " metatiles each"));
   }

   json::Value show = asset.get("show", kShowTiles);

   if (!show.is(kShowTiles) && !show.is(kShowOverride))
   {
      throw ManifestError(where + ": show is tiles or override");
   }

   CompiledDoor door = {};
   door.key = json::words(asset.get("key"));
   door.is_override = show.is(kShowOverride);
   door.width = extent->front();
   door.height = extent->back();
   door.layers = asset_input::number(asset, "layers", {1, kMaxLayers, 1},
                                     message(where, ": layers is 1-", kMaxLayers));
   door.entry_frames = 1;

   Cells cells = {static_cast<size_t>(door.width * door.height), static_cast<size_t>(door.layers), std::nullopt, 0};

   if (door.is_override)
   {
      door.frames = add_override_entries(door.entries, asset, cells, where);
      door.entry_frames = door.frames;
   }
   else
   {
      std::vector<Tile> sheet = sheet_of(asset, input, where);
      read_loading(asset, sheet.size(), cells, where);
      door.tiles = tile_packing::pack(sheet);
      door.frames = sheet.size() / static_cast<size_t>(cells.frame_tiles);
      door.frame_tiles = cells.frame_tiles;
      door.load_at = *cells.load_at;
      add_entries(door.entries, asset.get("entries"), cells, where + " entries");
   }

   door.open = steps_of(asset.get("open"), door.frames, where + " open");
   door.close = asset.get("close", kReverse).is(kReverse)
                   ? std::vector<DoorStep>(door.open.rbegin(), door.open.rend())
                   : steps_of(asset.get("close"), door.frames, where + " close");

   json::Value sounds = asset.get("sounds", json::Object());

   if (sounds.object() == nullptr)
   {
      throw ManifestError(where + ": sounds is {\"open\", \"close\"}");
   }

   manifests::check_keys(sounds, kSoundKeys, where + " sounds");
   door.open_sound = sound_of(*sounds.object(), "open", where);
   door.close_sound = sound_of(*sounds.object(), "close", where);
   door.exit = manifests::place_in(direction_grid::kDirections, asset.get("exit", direction_grid::kDirections[0]));

   if (door.exit < 0)
   {
      throw ManifestError(message(where, ": exit is one of ", join(direction_grid::kDirections, ", ")));
   }

   return door;
}

} // namespace jasper::doors
