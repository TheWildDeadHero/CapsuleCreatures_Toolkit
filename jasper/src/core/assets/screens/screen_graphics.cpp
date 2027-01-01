/// @file
/// See screen_graphics.h.
#include "assets/screens/screen_graphics.h"

#include <algorithm>
#include <climits>

#include "assets/asset_list.h"
#include "assets/screens/map_entry.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_tiles.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name Keys of the assets
///@{
constexpr const char* kCells = "cells";
constexpr const char* kData = "data";
constexpr const char* kColors = "colors";
constexpr const char* kColumns = "columns";
constexpr const char* kShapes = "shapes";
///@}

/// The first entries of a list, then others up to a count.
json::Array resized(const json::Array* from, size_t count, const json::Array& added)
{
   json::Array made;

   for (size_t i = 0; i < count; i++)
   {
      made.add(from != nullptr && i < from->size() ? (*from)[i] : added[i]);
   }

   return made;
}

} // namespace

namespace screen_graphics
{

bool is_graphics(const json::Object& asset)
{
   const std::string* kind = asset.text("kind");
   return kind != nullptr && std::ranges::find(kKinds, *kind) != kKinds.end();
}

std::string full_key(const std::string& kind, const std::string& name)
{
   return name.starts_with(kind + ":") ? name : message(kind, ":", name);
}

std::string stem(const std::string& name)
{
   return name.substr(name.find(':') + 1);
}

int columns_of(const json::Object& asset)
{
   return static_cast<int>(std::clamp<int64_t>(asset.integer(kColumns, kRowCells), 1, INT_MAX));
}

std::shared_ptr<const CompiledAssets> compile(const Document& manifest, const json::Object& asset,
                                              const AssetRules& rules)
{
   AssetReport report = asset_checks::compile(manifest, asset, rules);

   if (report.error || report.compiled == nullptr)
   {
      throw DocumentError(report.error.value_or("not a screen graphics asset"));
   }

   return report.compiled;
}

} // namespace screen_graphics

ScreenGraphics::ScreenGraphics(Document& manifest, AssetRules rules) : manifest_(manifest), rules_(std::move(rules))
{
}

std::string ScreenGraphics::add(const json::Object& asset)
{
   screen_graphics::compile(manifest_, asset, rules_);
   asset_list::add(manifest_, asset);
   return *asset.text("key");
}

std::string ScreenGraphics::create(const std::string& kind, const std::string& name)
{
   constexpr int kNewRows = 32;
   constexpr int kNewWidth = 32;
   constexpr int kNewHeight = 8;
   json::Object asset = {{"key", screen_graphics::full_key(kind, name)}, {"kind", kind}};

   if (kind == screen_graphics::kTiles)
   {
      asset.set("bpp", screen_tiles::kBpp4);
      asset.set("width", kNewWidth);
      asset.set("height", kNewHeight);
      asset.set("fill", 0);
      asset.set(kShapes, json::Array());
   }
   else if (kind == screen_graphics::kTilemap)
   {
      asset.set(kCells, json::Array::repeat(0, kNewRows * screen_graphics::kRowCells));
   }
   else
   {
      asset.set(kColors, json::Array::of(screen_colors::gray_ramp()));
   }

   return add(asset);
}

void ScreenGraphics::set_fields(const std::string& key, const Fields& fields)
{
   change(key, [&](json::Object& asset)
   {
      for (const auto& [name, value] : fields)
      {
         if (value.is_null())
         {
            asset.remove(name);
         }
         else
         {
            asset.set(name, value);
         }
      }
   });
}

void ScreenGraphics::set_shapes(const std::string& key, const json::Value& shapes)
{
   if (shapes.array() == nullptr)
   {
      throw DocumentError("shapes is a list of shape objects");
   }

   if (asset_list::get(manifest_.data(), key).contains(kData))
   {
      throw DocumentError(message(key, " is a data file; its tiles have no shapes"));
   }

   set_fields(key, {{kShapes, shapes}});
}

void ScreenGraphics::set_color(const std::string& key, int index, const json::Value& color)
{
   screen_colors::number_of(color);
   change(key, [&](json::Object& asset)
   {
      json::Array& colors = asset.array_or_new(kColors);
      auto count = static_cast<int>(colors.size());

      if (index < 0 || index > count)
      {
         throw DocumentError(message("entry ", index, ": the palette has ", count, " colours"));
      }

      if (index == count)
      {
         colors.add(color);
      }
      else
      {
         colors.edit(static_cast<size_t>(index)) = color;
      }
   });
}

void ScreenGraphics::set_banks(const std::string& key, int banks)
{
   constexpr int kMost = screen_colors::kMaxColors / screen_colors::kBankSize;

   if (banks < 1 || banks > kMost)
   {
      throw DocumentError(message("a palette has 1-", kMost, " banks"));
   }

   change(key, [&](json::Object& asset)
   {
      json::Array grays = json::Array::of(screen_colors::gray_ramp(banks));
      asset.set(kColors, resized(asset.array(kColors), grays.size(), grays));
   });
}

void ScreenGraphics::to_cells(const std::string& key)
{
   auto compiled = screen_graphics::compile(manifest_, asset_list::get(manifest_.data(), key), rules_);
   json::Array cells;

   if (!compiled->tilemaps.empty())
   {
      std::ranges::for_each(compiled->tilemaps.front().cells, [&](int cell) { cells.add(cell); });
   }

   change(key, [&](json::Object& asset)
   {
      asset.remove(kData);
      asset.set(kCells, cells);
   });
}

void ScreenGraphics::paint(const std::string& key, int entry, Area area)
{
   const json::Object& map = painted(key);
   int columns = screen_graphics::columns_of(map);
   bool is_affine = map.get("affine").is_truthy();
   change(key, [&](json::Object& asset)
   {
      json::Array& cells = asset.array_or_new(kCells);
      auto count = static_cast<int64_t>(cells.size());

      for (int n = 0; n < area.w * area.h; n++)
      {
         int column = area.x + n % area.w;
         int row = area.y + n / area.w;
         int64_t at = static_cast<int64_t>(row) * columns + column;

         if (column < 0 || column >= columns || at < 0 || at >= count)
         {
            throw DocumentError(message("cell ", column, ",", row, " is outside the map (", columns, " x ",
                                        count / columns, ")"));
         }

         int tile = is_affine ? (entry + n * area.step) & MapEntry::kMaxAffineTile
                              : ((entry & MapEntry::kMaxTile) + n * area.step) & MapEntry::kMaxTile;
         cells.edit(static_cast<size_t>(at)) = is_affine ? tile : (entry & ~MapEntry::kMaxTile) | tile;
      }
   });
}

void ScreenGraphics::set_rows(const std::string& key, int rows)
{
   int64_t count = std::max<int64_t>(0, static_cast<int64_t>(rows) * screen_graphics::columns_of(painted(key)));
   change(key, [&](json::Object& asset)
   {
      auto wanted = static_cast<size_t>(count);
      asset.set(kCells, resized(asset.array(kCells), wanted, json::Array::repeat(0, wanted)));
   });
}

template <typename Change>
void ScreenGraphics::change(const std::string& key, const Change& edit)
{
   const json::Object& asset = asset_list::get(manifest_.data(), key);

   if (!screen_graphics::is_graphics(asset))
   {
      throw DocumentError(message(json::repr(key), " is a ", json::words(asset.get("kind")),
                                  ", not tiles, a tilemap or a palette"));
   }

   json::Object changed = asset;
   edit(changed);
   screen_graphics::compile(manifest_, changed, rules_);
   asset_list::edit(manifest_, key) = std::move(changed);
}

const json::Object& ScreenGraphics::painted(const std::string& key) const
{
   const json::Object& asset = asset_list::get(manifest_.data(), key);

   if (!asset.contains(kCells))
   {
      throw DocumentError(message(key, " reads a data file; turn it into cells first"));
   }

   return asset;
}

} // namespace jasper
