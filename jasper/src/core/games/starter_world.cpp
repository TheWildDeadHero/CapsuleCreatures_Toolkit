/// @file
/// See starter_world.h.
#include "games/starter_world.h"

#include <algorithm>
#include <array>

#include "errors.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "text.h"
#include "tilesets/tileset_edits.h"
#include "worlds/map_border.h"
#include "worlds/map_cells.h"
#include "worlds/map_dictionary.h"
#include "worlds/map_format.h"
#include "worlds/world.h"

namespace jasper::starter_world
{

namespace
{

constexpr const char* kTileset = "basic";
constexpr const char* kMap = "start";
constexpr const char* kSheet = "shapes";
constexpr const char* kFacing = "down";
constexpr const char* kEditor = "editor";

constexpr const char* kTilesetNote = "New game's tileset: simple shapes drawn by the engine's compiler (no image). "
                                     "Add sheets and metatiles on the Tileset tab, or replace it.";
constexpr const char* kMapNote = "New game's first map: ground in a ring of wall (blocked), a path across the middle "
                                 "where the world starts. Paint it on the Map tab.";

/// The metatiles, left to right on the sheet.
constexpr std::array<const char*, 3> kMetatiles = {"ground", "path", "wall"};

/// Their places in kMetatiles.
enum Block
{
   kGround,
   kPath,
   kWall,
};

constexpr int kTilePixels = 8;
constexpr int kBlockTiles = tileset_edits::kSide;
constexpr int kBlockPixels = kTilePixels * kBlockTiles;
constexpr int kSheetTiles = static_cast<int>(kMetatiles.size()) * kBlockTiles;

/// The sheet's colors. Shapes name them by their place, counted from 1.
constexpr std::array<const char*, 6> kPalette = {"#58a838", "#387828", "#d0b070", "#a08048", "#888888", "#505050"};

enum Color
{
   kGroundColor = 1,
   kGroundDotColor,
   kPathColor,
   kPathDotColor,
   kWallColor,
   kWallLineColor,
};

/// @name Dots on the ground and the path; the seeds are fixed, so every game gets the same
///@{
constexpr int kGroundDots = 8;
constexpr int kGroundSeed = 1;
constexpr int kPathDots = 6;
constexpr int kPathSeed = 2;
constexpr int kDotSize = 1;
///@}

/// @name The wall's lines: a frame, a seam across the middle, and one down each half, as in bricks
///@{
constexpr int kLine = 1;
constexpr int kHalf = 2;
constexpr int kQuarter = 4;
constexpr int kSeamRow = kBlockPixels / kHalf - kLine;
constexpr int kTopSeam = kBlockPixels / kHalf;
constexpr int kBottomSeam = kBlockPixels / kQuarter;
///@}

/// @name The screen, when the engine's header can't be read
///@{
constexpr const char* kVideoHeader = "capsule/hal/video.h";
constexpr int64_t kScreenWidth = 240;
constexpr int64_t kScreenHeight = 160;
///@}

constexpr int kBackLayer = 0;
constexpr int kBlocked = 1;

json::Object shape(const char* kind, CellArea area, int color)
{
   return {{"shape", kind}, {"x", area.x}, {"y", area.y}, {"w", area.w}, {"h", area.h}, {"color", color}};
}

/// A block filled with one color and strewn with dots of another.
void add_dotted(json::Array& shapes, Block block, int color, int dot_color, int count, int seed)
{
   CellArea area = {block * kBlockPixels, 0, kBlockPixels, kBlockPixels};
   shapes.add(shape("rect", area, color));
   json::Object dots = shape("dots", area, dot_color);
   dots.set("count", count);
   dots.set("seed", seed);
   dots.set("size", kDotSize);
   shapes.add(std::move(dots));
}

json::Array sheet_shapes()
{
   json::Array shapes;
   add_dotted(shapes, kGround, kGroundColor, kGroundDotColor, kGroundDots, kGroundSeed);
   add_dotted(shapes, kPath, kPathColor, kPathDotColor, kPathDots, kPathSeed);

   constexpr int kLeft = kWall * kBlockPixels;
   CellArea block = {kLeft, 0, kBlockPixels, kBlockPixels};
   shapes.add(shape("rect", block, kWallColor));
   json::Object frame = shape("frame", block, kWallLineColor);
   frame.set("width", kLine);
   shapes.add(std::move(frame));
   shapes.add(shape("rect", {kLeft, kSeamRow, kBlockPixels, kLine}, kWallLineColor));
   shapes.add(shape("rect", {kLeft + kTopSeam, 0, kLine, kSeamRow}, kWallLineColor));
   shapes.add(shape("rect", {kLeft + kBottomSeam, kSeamRow, kLine, kBlockPixels - kSeamRow}, kWallLineColor));
   return shapes;
}

/// A side of the map: whole chunks that cover the screen's.
int covering(int64_t pixels)
{
   auto rounded_up = [](int64_t size, int64_t step) { return (size + step - 1) / step; };
   return static_cast<int>(rounded_up(rounded_up(pixels, kBlockPixels), kChunk) * kChunk);
}

void add_tileset(World& world)
{
   Document& tileset = world.add_tileset(kTileset);

   tileset.edit("Starter tileset", [&]
   {
      json::Object& data = tileset.edit_data();
      json::Array palette;
      std::ranges::for_each(kPalette, [&](const char* color) { palette.add(color); });
      data.set(kEditor, json::Object{{"notes", kTilesetNote}});
      data.array_or_new("sheets").add(json::Object
      {
         {"name", kSheet},
         {"palette", std::move(palette)},
         {"size", json::Array{kSheetTiles * kTilePixels, kBlockPixels}},
         {"shapes", sheet_shapes()},
      });

      for (int block = kGround; block <= kWall; block++)
      {
         SheetPick picked = {kSheet, block * kBlockTiles, kBlockTiles, kBlockTiles};
         std::vector<std::optional<TileRef>> tiles;

         for (const auto& row : tileset_edits::block(picked, kSheetTiles, 0))
         {
            tiles.insert(tiles.end(), row.begin(), row.end());
         }

         tileset_edits::add_metatile(data, kMetatiles[static_cast<size_t>(block)], tiles);
      }
   });
}

void paint(json::Object& map, CellArea area, int metatile)
{
   map_cells::paint_all(map, kBackLayer, area.cells(), [metatile](Cell) { return std::optional(metatile); });
}

void add_map(World& world, CellArea size, Cell start)
{
   Document& map = world.add_map(kMap, {kTileset}, {});

   map.edit("Starter map", [&]
   {
      json::Object& data = map.edit_data();
      data.set(kEditor, json::Object{{"notes", kMapNote}});

      auto index = [&](Block block)
      {
         return map_dictionary::index_of(data, message(kTileset, "/", kMetatiles[static_cast<size_t>(block)]),
                                         [&](const std::string& name) { return world.metatile_names(name); });
      };

      int ground = index(kGround);
      int path = index(kPath);
      int wall = index(kWall);
      paint(data, size, ground);
      paint(data, {0, start.y, size.w, 1}, path);

      // The ring of wall: the top and bottom rows, then the left and right columns.
      for (CellArea side : {CellArea{0, 0, size.w, 1}, CellArea{0, size.h - 1, size.w, 1}, CellArea{0, 0, 1, size.h},
                            CellArea{size.w - 1, 0, 1, size.h}})
      {
         paint(data, side, wall);

         for (Cell cell : side.cells())
         {
            map_cells::set_attribute(data, cell, AttributeField::Collision, kBlocked);
         }
      }

      // Outside the map: wall on the back layer, nothing on the others.
      MapBorder border = MapBorder::of(data);
      border.patterns[kBackLayer] = {wall};
      border.store(data);
   });

   Document& file = world.file();
   file.edit("Start position", [&]
   {
      file.edit_data().set("start",
                           json::Object{{"map", kMap}, {"x", start.x}, {"y", start.y}, {"facing", kFacing}});
   });
}

} // namespace

std::vector<std::string> fill(World& world, const std::filesystem::path& engine)
{
   if (contains(world.tileset_names(), kTileset) || contains(world.map_names(), kMap))
   {
      throw DocumentError(message("the world has a tileset ", json::repr(kTileset), " or a map ", json::repr(kMap),
                                  " already"));
   }

   CellArea size = {0, 0, covering(engine_folder::header_constant(engine, kVideoHeader, "kScreenWidth", kScreenWidth)),
                    covering(engine_folder::header_constant(engine, kVideoHeader, "kScreenHeight", kScreenHeight))};
   Cell start = {size.w / kHalf, size.h / kHalf};
   add_tileset(world);
   add_map(world, size, start);

   std::vector<std::string> names(kMetatiles.begin(), kMetatiles.end());
   return {message("tileset ", kTileset, ": ", kMetatiles.size(), " simple-shape metatiles (", join(names, ", "), ")"),
           message("map ", kMap, ": ", size.w, " x ", size.h, ", start at ", start.x, ",", start.y, " facing ",
                   kFacing)};
}

} // namespace jasper::starter_world
