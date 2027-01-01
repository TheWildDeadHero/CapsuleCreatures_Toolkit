/// @file
/// See direction_grid.h.
#include "compilers/assets/direction_grid.h"

#include <algorithm>
#include <set>

#include "compilers/assets/sprite_compiler.h"
#include "compilers/assets/tile_packing.h"

namespace jasper::direction_grid
{

namespace
{

const manifests::Keys kSheetKeys = {"image", "indexed"};
const manifests::Keys kGridKeys = {"layout", "grid", "rows", "columns"};
const manifests::Keys kKeptAnimationKeys = {"period", "durations", "loop"};

bool is_column_count(int64_t count)
{
   return count == static_cast<int64_t>(kMirroredColumns) || count == static_cast<int64_t>(kDirections.size());
}

std::vector<std::string> rows_of(const json::Object& asset, const std::string& where)
{
   std::vector<std::string> rows = asset.texts("rows");
   const json::Array* given = asset.array("rows");

   if (given == nullptr || rows.empty() || rows.size() != given->size() || contains(rows, "") ||
       distinct(rows).size() != rows.size())
   {
      throw ManifestError(where + ": rows names the grid's rows, each once");
   }

   return rows;
}

/// The frames of a sheet: as many as rows and columns make, in reading order.
json::Array sheet_frames(const json::Object& asset, size_t rows, size_t& columns, const std::string& where)
{
   json::Value given = asset.get("columns", static_cast<int64_t>(kMirroredColumns));

   if (given.integer() == nullptr || !is_column_count(*given.integer()))
   {
      throw ManifestError(where + ": columns is 3 (right mirrors left) or 4");
   }

   std::string at = where + " grid";
   const json::Object& sheet = manifests::check_keys(asset.get("grid"), kSheetKeys, at);
   const bool* is_indexed = sheet.get("indexed").flag();

   if (is_indexed == nullptr || !*is_indexed)
   {
      throw ManifestError(at + ": a grid sheet is an indexed image (\"indexed\": true)");
   }

   columns = static_cast<size_t>(*given.integer());
   json::Array frames;

   for (size_t i = 0; i < rows * columns; i++)
   {
      frames.add(json::Object{{"image", sheet.get("image")}, {"frame", static_cast<int64_t>(i)}, {"indexed", true}});
   }

   return frames;
}

/// The frames of a grid that lists them row by row.
json::Array listed_frames(const json::Object& asset, size_t& columns, const std::string& where)
{
   const json::Array& listed = *asset.array("grid");
   columns = listed[0].array() != nullptr ? listed[0].array()->size() : 0;
   int64_t across = static_cast<int64_t>(columns);
   json::Value given = asset.get("columns", across);
   bool is_even = std::all_of(listed.begin(), listed.end(), [&](const json::Value& row)
   {
      return row.array() != nullptr && row.array()->size() == columns;
   });

   if (!is_column_count(across) || given.integer() == nullptr || *given.integer() != across || !is_even)
   {
      throw ManifestError(where + ": every grid row has 3 frames (down, up, left) or 4 (and right)");
   }

   json::Array frames;

   for (const json::Value& row : listed)
   {
      for (const json::Value& frame : *row.array())
      {
         frames.add(frame);
      }
   }

   return frames;
}

json::Array frames_of(const json::Object& asset, size_t rows, size_t& columns, const std::string& where)
{
   if (asset.child("grid") != nullptr)
   {
      return sheet_frames(asset, rows, columns, where);
   }

   if (asset.array("grid") != nullptr && asset.array("grid")->size() == rows)
   {
      return listed_frames(asset, columns, where);
   }

   throw ManifestError(where + ": grid is an indexed sheet or one row of frames per row name");
}

/// Adds a grid's animation as one per direction, or as one when it names its direction.
void add_animations(json::Array& animations, const json::Value& value, const std::vector<std::string>& rows,
                    size_t columns, const std::string& where)
{
   const json::Object& given = manifests::check_keys(value, kAnimationKeys, where);
   std::vector<std::string> names = given.texts("rows");
   bool are_known = std::all_of(names.begin(), names.end(), [&](const std::string& name)
   {
      return contains(rows, name);
   });

   if (names.empty() || names.size() != given.array("rows")->size() || !are_known)
   {
      throw ManifestError(message(where, ": rows lists row names of the grid (", join(rows, ", "), ")"));
   }

   int only = manifests::place_in(kDirections, given.get("direction"));

   if (given.contains("direction") && only < 0)
   {
      throw ManifestError(message(where, ": direction is one of ", join(kDirections, ", ")));
   }

   for (size_t d = 0; d < kDirections.size(); d++)
   {
      if (only >= 0 && d != static_cast<size_t>(only))
      {
         continue;
      }

      bool is_mirrored = d == kDirections.size() - 1 && columns == kMirroredColumns;
      size_t column = is_mirrored ? kMirroredFrom : d;
      json::Object made;

      for (const auto& [key, entry] : given)
      {
         if (kKeptAnimationKeys.contains(key))
         {
            made.set(key, entry);
         }
      }

      json::Array frames;

      for (const std::string& name : names)
      {
         frames.add(static_cast<int64_t>(static_cast<size_t>(index_of(rows, name)) * columns + column));
      }

      made.set("frames", std::move(frames));

      if (is_mirrored)
      {
         made.set("flips", json::Array::repeat(1, names.size()));
      }

      animations.add(std::move(made));
   }
}

/// Stores equal frames once.
void merge_frames(CompiledSprite& sprite)
{
   auto size = static_cast<ptrdiff_t>(sprite.tiles.size() / sprite.frames);
   std::vector<TileWords> kept;
   std::vector<int> places;

   for (auto frame = sprite.tiles.begin(); frame != sprite.tiles.end(); frame += size)
   {
      auto found = std::find_if(kept.begin(), kept.end(), [&](const TileWords& other)
      {
         return std::equal(other.begin(), other.end(), frame);
      });
      places.push_back(static_cast<int>(found - kept.begin()));

      if (found == kept.end())
      {
         kept.emplace_back(frame, frame + size);
      }
   }

   sprite.tiles.clear();
   sprite.frames = kept.size();

   for (const TileWords& frame : kept)
   {
      sprite.tiles.insert(sprite.tiles.end(), frame.begin(), frame.end());
   }

   for (CompiledAnimation& animation : sprite.animations)
   {
      for (int& frame : animation.frames)
      {
         frame = places[static_cast<size_t>(frame)];
      }
   }

   if (!sprite.streams)
   {
      sprite.tiles_total = sprite.tiles.size() / tile_packing::kWords4bpp;
   }
}

} // namespace

const std::vector<std::string> kDirections = {"down", "up", "left", "right"};

const manifests::Keys kAnimationKeys = {"rows", "direction", "period", "durations", "loop"};

Expanded expand(const json::Object& asset, const std::string& where)
{
   if (asset.contains("frames"))
   {
      throw ManifestError(where + ": a direction grid's frames are its grid");
   }

   Expanded plain = {{}, 0, rows_of(asset, where)};
   json::Array frames = frames_of(asset, plain.rows.size(), plain.columns, where);
   json::Array given = {json::Object{{"rows", json::Array{plain.rows[0]}}, {"period", 1}}};

   if (asset.contains("animations"))
   {
      given = asset_input::entries(asset.get("animations"), where + ": animations must be a list");
   }

   json::Array animations;

   for (size_t i = 0; i < given.size(); i++)
   {
      add_animations(animations, given[i], plain.rows, plain.columns, message(where, " animation ", i));
   }

   for (const auto& [key, value] : asset)
   {
      if (!kGridKeys.contains(key))
      {
         plain.sprite.set(key, value);
      }
   }

   plain.sprite.set("frames", std::move(frames));
   plain.sprite.set("animations", std::move(animations));
   return plain;
}

CompiledSprite compile(const json::Object& asset, const json::Object& named, AssetInput& input,
                       const std::string& where)
{
   Expanded plain = expand(asset, where);
   CompiledSprite sprite = sprites::compile(plain.sprite, named, input, where);
   size_t frames = sprite.frames;
   size_t frame_bytes = sprite.tiles.size() / frames * tile_packing::kWordBytes;
   size_t mirrored = plain.columns == kMirroredColumns ? plain.rows.size() : 0;

   merge_frames(sprite);
   sprite.grid = CompiledGrid{std::move(plain.rows), plain.columns, (frames - sprite.frames + mirrored) * frame_bytes};
   return sprite;
}

} // namespace jasper::direction_grid
