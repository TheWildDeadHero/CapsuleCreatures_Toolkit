/// @file
/// The tiles, maps and palettes of an asset manifest and their edits. A change that would not compile is refused; every
/// change belongs inside the document's edit().
#pragma once

#include <array>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "assets/asset_checks.h"
#include "compilers/assets/asset_records.h"
#include "compilers/assets/screen_asset_compiler.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

namespace screen_graphics
{

/// @name The kinds
///@{
inline constexpr const char* kTiles = "tiles";
inline constexpr const char* kTilemap = "tilemap";
inline constexpr const char* kPalette = "palette";
inline constexpr std::array<const char*, 3> kKinds = {kTiles, kTilemap, kPalette};
///@}

/// Cells per row of a map that doesn't say, and of the GBA's.
inline constexpr int kRowCells = screen_assets::kDefaultColumns;

/// Whether an asset is one of these kinds.
bool is_graphics(const json::Object& asset);

/// A name with its kind in front.
std::string full_key(const std::string& kind, const std::string& name);

/// A name without its kind.
std::string stem(const std::string& name);

/// Cells per row of a map.
int columns_of(const json::Object& asset);

/// Compiles one of these assets; throws DocumentError when it does not compile.
std::shared_ptr<const CompiledAssets> compile(const Document& manifest, const json::Object& asset,
                                              const AssetRules& rules);

} // namespace screen_graphics

class ScreenGraphics
{
public:
   /// Fields of an asset by name; null takes one out.
   using Fields = std::vector<std::pair<std::string, json::Value>>;

   /// A rectangle of a map that is painted.
   struct Area
   {
      int x = 0;      ///< The left column.
      int y = 0;      ///< The top row.
      int w = 1;      ///< Columns.
      int h = 1;      ///< Rows.
      int step = 0;   ///< What is added to the tile from cell to cell.
   };

   /// @param manifest  the manifest; it must outlive this
   ScreenGraphics(Document& manifest, AssetRules rules);

   /// Adds an asset that compiles.
   /// @return its key
   std::string add(const json::Object& asset);

   /// Adds an empty canvas to draw shapes on, a map of tile 0, or a bank of grays.
   /// @return its key
   std::string create(const std::string& kind, const std::string& name);

   void set_fields(const std::string& key, const Fields& fields);

   /// Sets the shapes tiles are drawn with.
   void set_shapes(const std::string& key, const json::Value& shapes);

   /// Sets a color of a palette, or adds the one after its last.
   void set_color(const std::string& key, int index, const json::Value& color);

   /// Sets how many banks a palette fills; new ones are gray.
   void set_banks(const std::string& key, int banks);

   /// Copies the entries of a map's file into the manifest.
   void to_cells(const std::string& key);

   void paint(const std::string& key, int entry, Area area);

   /// Sets how many rows a map has; new cells show tile 0.
   void set_rows(const std::string& key, int rows);

private:
   /// Changes a copy of an asset and keeps it when it compiles.
   template <typename Change>
   void change(const std::string& key, const Change& edit);

   /// Refuses a map that reads a file.
   const json::Object& painted(const std::string& key) const;

   Document& manifest_;
   AssetRules rules_;
};

} // namespace jasper
