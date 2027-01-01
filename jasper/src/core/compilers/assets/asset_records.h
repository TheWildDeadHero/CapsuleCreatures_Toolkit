/// @file
/// What the asset compiler makes of a manifest.
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "game_text/code_page.h"

namespace jasper
{

/// What an asset is, with the numbers of the engine's asset::Kind.
enum class AssetKind
{
   Background,   ///< A picture for a whole layer.
   Sprite,       ///< Frames of one object size, with animations.
   Text,         ///< A text in the game's code page.
   List,         ///< Keys in an order.
   Font,         ///< A proportional font.
   Door,         ///< A door's animation.
   TextBox,      ///< A text box style.
   Tiles,        ///< A block of tiles a screen loads.
   Tilemap,      ///< A block of map entries a screen loads.
   Palette,      ///< Colors a screen loads.
};

/// The names of the kinds in the engine's source.
inline constexpr std::array<const char*, 10> kAssetKindNames = {
   "Background", "Sprite", "Text", "List", "Font", "Door", "TextBox", "Tiles", "Tilemap", "Palette",
};

/// Pixels packed into 32-bit words, as the GBA reads them.
using TileWords = std::vector<uint32_t>;

/// Colors as BGR555 numbers.
using PaletteWords = std::vector<int>;

/// A row of the asset table.
struct AssetEntry
{
   uint32_t key;       ///< The key's hash.
   AssetKind kind;
   size_t index;       ///< Its place among the assets of its kind.
   std::string name;   ///< Its key as written.
};

/// One form of a background.
struct CompiledBackground
{
   TileWords tiles;
   size_t count;                          ///< How many tiles.
   std::vector<int> map;                  ///< One entry per cell.
   PaletteWords palette;
   int cells;                             ///< Cells per side.
   bool is_affine;                        ///< Whether it is for a layer that turns and scales.
   int priority;                          ///< Its place between the layers; 0 is the front.
   std::optional<size_t> other = {};      ///< The place of the asset's other form.
};

struct CompiledAnimation
{
   std::vector<int> frames;                           ///< In the order they show.
   int period;                                        ///< Display frames of each, or 0 when they have their own.
   bool loops;
   std::optional<std::vector<int>> durations = {};    ///< Each one's display frames.
   std::optional<std::vector<int>> flips = {};        ///< Each one's mirroring.
};

/// What a direction grid is made of.
struct CompiledGrid
{
   std::vector<std::string> rows;   ///< The rows' names.
   size_t columns;                  ///< 3 when right mirrors left.
   size_t saved;                    ///< Bytes the shared and mirrored frames save.
};

struct CompiledSprite
{
   int w;
   int h;
   int shape;                                    ///< The number of its object shape.
   int size;                                     ///< The number of its object size.
   TileWords tiles;                              ///< Of all frames.
   PaletteWords palette;
   size_t frames;
   size_t tiles_total;                           ///< Tiles it needs in video memory.
   std::vector<CompiledAnimation> animations;
   bool streams;                                 ///< Whether only the shown frame is in video memory.
   std::optional<std::vector<int>> steps;        ///< The walk animations' step table.
   std::optional<CompiledGrid> grid = {};        ///< The direction grid it came from.
};

struct CompiledList
{
   std::vector<uint32_t> keys;       ///< The keys' hashes.
   std::vector<std::string> names;   ///< The keys as written.
};

/// A step of a door's animation.
struct DoorStep
{
   int frame;   ///< The frame, or doors::kClosed.
   int ticks;   ///< Display frames it shows.
};

struct CompiledDoor
{
   std::string key;                 ///< Its key as written.
   bool is_override;                ///< Whether its frames are map entries instead of tiles.
   TileWords tiles;
   std::vector<int> entries;        ///< The map entries of its cells.
   std::vector<DoorStep> open;
   std::vector<DoorStep> close;
   uint32_t open_sound;             ///< The key of the sound of opening; 0 for none.
   uint32_t close_sound;
   int load_at;                     ///< The first map tile its tiles load into.
   size_t frames;
   int frame_tiles;                 ///< Tiles of a frame.
   int width;                       ///< Metatiles across.
   int height;                      ///< Metatiles down.
   int layers;                      ///< Map layers it draws.
   size_t entry_frames;             ///< Frames its map entries are given for.
   int exit;                        ///< The number of the direction a walker leaves in.
};

/// A proportional font.
struct CompiledFont
{
   int first;                                   ///< The first glyph's code.
   int cell_w;
   int cell_h;
   int line_height;                             ///< Pixels from line to line.
   int letter_spacing;                          ///< Pixels between glyphs.
   int glyph_height;                            ///< Rows of a glyph a window draws; 0: all.
   std::vector<int> widths;                     ///< Each code's width, from the first on.
   std::vector<std::vector<uint8_t>> glyphs;    ///< Each code's pixels, 2 bits each.
   std::set<int> codes;                         ///< The codes the font has.

   /// Pixels a code moves the pen, or only the spacing when the font lacks it.
   int advance(int code) const
   {
      int place = code - first;
      bool is_known = place >= 0 && place < static_cast<int>(widths.size());
      return (is_known ? widths[static_cast<size_t>(place)] : 0) + letter_spacing;
   }
};

/// The picture of a text box's arrow.
struct CompiledArrow
{
   TileWords rows;           ///< Each row's pixels.
   int height;               ///< Rows shown at a time.
   std::vector<int> steps;   ///< The first row of each step.
   int delay;                ///< Display frames per step.
};

struct CompiledTextBox
{
   std::string key;                                      ///< Its key as written.
   uint32_t font;                                        ///< The key of its font.
   std::map<int, uint32_t> fonts;                        ///< The fonts the Font control picks, by number.
   std::map<std::string, int> window;                    ///< The window's settings given; words are numbers here.
   std::map<std::string, int> frame;                     ///< The frame's settings given.
   std::optional<CompiledArrow> arrow;
   std::optional<std::map<std::string, std::string>> menu;   ///< The menu's settings as C++ values.
   std::optional<PaletteWords> palette;                  ///< The window's colors.
   std::optional<PaletteWords> frame_palette;
   std::optional<TileWords> frame_tiles;                 ///< The frame's nine tiles.
};

/// Tiles a screen loads.
struct CompiledTiles
{
   std::string key;   ///< The asset's key as written.
   TileWords words;
   size_t count;      ///< How many tiles.
   int bpp;           ///< Bits per pixel, 4 or 8.
   int columns;       ///< Tiles per row of the sheet; 0: no sheet.
};

/// Map entries a screen loads.
struct CompiledTilemap
{
   std::string key;
   std::vector<int> cells;
   bool is_affine;
   int columns;       ///< Entries per row.
};

/// Colors a screen loads.
struct CompiledPalette
{
   std::string key;
   PaletteWords colors;
};

/// A line of a text that is wider than its box.
struct WideLine
{
   std::string key;         ///< The text's key.
   size_t line;             ///< From 1.
   int width;               ///< In pixels.
   int box;                 ///< The box's width in pixels.
   bool has_placeholders;   ///< Whether it holds placeholders, whose width isn't counted.
};

/// How the texts with their own line breaks fit their boxes.
struct FitReport
{
   /// Most lines listed.
   static constexpr size_t kMaxListed = 500;

   int checked = 0;               ///< Texts checked.
   int over = 0;                  ///< Lines that are too wide.
   int with_placeholders = 0;     ///< Lines whose placeholders were not measured.
   std::vector<WideLine> lines;   ///< The first lines that are too wide.
};

/// A compiled asset manifest.
struct CompiledAssets
{
   std::vector<AssetEntry> entries;                ///< In the order of the keys' hashes.
   std::vector<CompiledBackground> backgrounds;    ///< One with both forms has two.
   std::vector<CompiledSprite> sprites;
   std::vector<CodePage::Codes> texts;
   std::vector<CompiledList> lists;
   std::vector<CompiledFont> fonts;
   std::vector<CompiledDoor> doors;
   std::vector<CompiledTextBox> text_boxes;
   std::vector<CompiledTiles> tiles;
   std::vector<CompiledTilemap> tilemaps;
   std::vector<CompiledPalette> palettes;
   FitReport fit;

   /// The place of each font by its key's hash.
   std::map<uint32_t, size_t> font_places() const
   {
      std::map<uint32_t, size_t> places;

      for (const AssetEntry& entry : entries)
      {
         if (entry.kind == AssetKind::Font)
         {
            places[entry.key] = entry.index;
         }
      }

      return places;
   }
};

} // namespace jasper
