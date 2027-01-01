/// @file
/// Changes of a tileset's sheets and metatiles. Functions that change one belong inside its document's edit().
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/images.h"
#include "compilers/tileset.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper
{

/// Tiles picked on a sheet: a block of at most 2 x 2.
struct SheetPick
{
   std::string sheet;
   int index = 0;   ///< Its top-left tile's number.
   int w = 1;
   int h = 1;

   bool operator==(const SheetPick&) const = default;
};

namespace tileset_edits
{

/// Metatiles are 2 x 2 tiles; their slots count row by row.
inline constexpr int kSide = 2;

/// Rows of tile references; nothing is an empty tile.
using TileRows = std::vector<std::vector<std::optional<TileRef>>>;

/// @name Helpers the tileset's other edits share
///@{

/// A whole number inside a range; anything else is refused by name.
int64_t whole(const json::Value& value, int64_t least, int64_t most, const std::string& what);

/// A name with a number added when it is taken.
std::string unique_name(const std::vector<std::string>& existing, const std::string& base);

/// The names of a list's entries.
std::vector<std::string> names(const json::Object& tileset, std::string_view list);

/// An entry of a list by its name; an unknown one is refused.
/// @param list  "sheets" or "metatiles"
const json::Object& find(const json::Object& tileset, std::string_view list, const std::string& name);
json::Object& edit(json::Object& tileset, std::string_view list, const std::string& name);
///@}

/// @name Sheets
///@{

/// Adds an imported image as a sheet with a palette of its own.
/// @return the sheet's name
std::string add_image_sheet(Document& document, const std::string& wanted, const PixelImage& image);

/// Copies a palette PNG next to the tileset, as it is: its indices are the data.
/// @return the sheet's name
std::string add_indexed_sheet(Document& document, const std::string& wanted, const std::filesystem::path& source);

/// Makes a color of an image sheet transparent, or none.
void set_transparent(json::Object& tileset, const std::string& sheet, const std::optional<std::string>& color);

/// The color of a pixel of a sheet's own image, or nothing.
std::optional<Rgb> source_color(const Document& document, const std::string& sheet, int x, int y);
///@}

/// @name Tile references
///@{

/// A reference as the manifest writes it: "sheet:index", with "h" and "v" for mirrored tiles.
std::string text_of(const TileRef& ref);

/// Reads a reference; nothing when it is empty or none.
std::optional<TileRef> parse(const json::Value& value);

/// The references of a block of a sheet, mirrored as a whole.
/// @param columns  tiles in a row of the sheet
TileRows block(const SheetPick& picked, int columns, int flips);

/// The slots a block covers when its top-left tile lands on one, each with the block's row and column there. Tiles past
/// the metatile's edge are left out.
struct Landing
{
   int slot;
   int row;
   int column;
};

std::vector<Landing> landing(int w, int h, int slot);
///@}

/// @name Metatiles
///@{

/// Adds a metatile, an empty one unless tiles are given.
/// @return its name
std::string add_metatile(json::Object& tileset, const std::string& wanted,
                         const std::vector<std::optional<TileRef>>& tiles = {});

/// Puts a block into a metatile, its top-left tile on a slot.
void place(json::Object& tileset, const std::string& name, int slot, const TileRows& rows);

/// Mirrors the tile of a slot; an empty one stays.
void toggle_flip(json::Object& tileset, const std::string& name, int slot, int flip);

void rename_metatile(json::Object& tileset, const std::string& old_name, const std::string& new_name);
void remove_metatile(json::Object& tileset, const std::string& name);

/// Adds a metatile for every 2 x 2 block of a sheet that is not empty.
/// @return their names
std::vector<std::string> add_metatiles(json::Object& tileset, const Sheet& sheet);
///@}

} // namespace tileset_edits

} // namespace jasper
