/// @file
/// Reads a screen plan: its layers, palettes, windows and sprites, its frame order, fades and exit.
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "assets/screens/map_entry.h"
#include "assets/screens/plans/plan_exit.h"
#include "assets/screens/plans/plan_fade.h"
#include "assets/screens/plans/plan_words.h"
#include "json/value.h"

namespace jasper
{

/// A width and a height.
struct PlanSize
{
   int w;
   int h;
};

/// A background layer of a plan.
struct PlanLayer
{
   int bg;                 ///< Its number.
   int char_block;         ///< Where its tiles start, in blocks.
   int screen_block;       ///< Where its map starts, in blocks.
   int screen_size;        ///< The map's size, 0-3.
   int priority;           ///< Its place among the layers; 0 is in front.
   int first_tile;         ///< The tile its loads count from.
   std::string tiles;      ///< The tiles it loads.
   int tiles_offset;       ///< The first tile of the load.
   std::string tilemap;    ///< The map it copies.
   int tilemap_offset;     ///< The first entry the map writes.
   bool is_shown;
   int scroll_x;
   int scroll_y;
   bool is_later;          ///< Whether the screen applies it later itself.
   bool is_set_to_8bpp;    ///< Whether it is set to tiles with 8 bits per pixel.
   bool is_affine;         ///< Whether it turns and scales.

   /// @param mode  the plan's display mode
   static PlanLayer of(const json::Object& item, int mode);

   /// Whether its tiles have 8 bits per pixel.
   bool is_8bpp() const;

   /// Bits per pixel of its tiles.
   int bpp() const;

   int tile_bytes() const;

   /// Its map in cells.
   PlanSize cells() const;

   int map_bytes() const;

   /// The place of a cell in its map; the map repeats past its edges.
   int cell_at(int x, int y) const;

   /// A number kept from 0 to below a size, as the GBA repeats a layer.
   static int wrapped(int value, int size);
};

/// A palette a plan loads.
struct PlanPalette
{
   std::string palette;   ///< The asset.
   bool is_for_sprites;
   int bank;              ///< The first bank it loads into.
   int tag;               ///< Its tag among the sprites' palettes.
   int from_bank;         ///< The asset's first bank loaded.
   int banks;             ///< Banks loaded.

   static PlanPalette of(const json::Object& item);
};

/// A text window of a plan.
struct PlanWindow
{
   std::string name;
   int bg;           ///< Its layer.
   int x;            ///< Its left column.
   int y;            ///< Its top row.
   int w;            ///< Its columns.
   int h;            ///< Its rows.
   int first_tile;
   int palette;      ///< Its palette bank.
   int fill;         ///< The color index it is cleared to.

   static PlanWindow of(const json::Object& item);

   /// The tiles its owner gives it.
   int64_t tiles() const;
};

/// Tiles a plan loads for sprites.
struct PlanSheet
{
   int tag;
   std::string tiles;   ///< The asset.
   int reserve;         ///< Tiles reserved instead.

   static PlanSheet of(const json::Object& item);
};

/// A sprite of a plan.
struct PlanSprite
{
   std::string name;
   int sheet;               ///< Its sheet's tag.
   int palette_tag;
   std::string shape;       ///< Its shape's word.
   int size;                ///< 0-3.
   int x;                   ///< Its center across.
   int y;                   ///< Its center down.
   int priority;            ///< Its place among the layers; 0 is in front.
   int subpriority;         ///< Its place among sprites of the same priority.
   int frame;               ///< The tile shown, from its sheet's first.
   MapEntry flips;          ///< Its flips; one that turns has none.
   bool is_window;          ///< Whether it is not drawn but cuts out a window.
   PlanSize pixels;
   PlanSize box;            ///< The box it is drawn in; one that turns may have twice its size.

   static PlanSprite of(const json::Object& item, const PlanWords& words);

   int tiles() const;
};

class ScreenPlan
{
public:
   static constexpr std::string_view kSchema = "capsule.screen-plan/1";

   /// @name The transitions of a plan
   ///@{
   static constexpr const char* kOpen = "open";   ///< Over what is below, before the setup.
   static constexpr const char* kIn = "in";       ///< After the setup.
   static constexpr const char* kOut = "out";     ///< Before the screen leaves.
   static constexpr std::array<const char*, 3> kTransitions = {kOpen, kIn, kOut};
   ///@}

   /// Display modes there are.
   static constexpr int kModes = 3;

   /// @param words  the engine's words; they must outlive this
   ScreenPlan(json::Object data, const PlanWords& words);

   const json::Object& data() const;
   const PlanWords& words() const;
   std::string name() const;

   /// Its display mode, or nothing when it is none.
   std::optional<int> given_mode() const;

   /// Its display mode; 0 for one that is none.
   int mode() const;

   std::vector<PlanLayer> layers() const;
   std::vector<PlanPalette> palettes() const;
   std::vector<PlanWindow> windows() const;
   std::vector<PlanSheet> sheets() const;
   std::vector<PlanSprite> sprites() const;

   /// Its frame's steps, or nothing when they are no list of words.
   std::optional<std::vector<std::string>> steps() const;

   /// How its fades go on.
   FadeStyle fade_style() const;

   /// How it leaves.
   PlanExit exit() const;

   /// Calls its out fade takes.
   int out_calls() const;

   /// A transition as the plan has it: a preset's name or an object.
   json::Value transition(const std::string& which) const;

   /// The layers by number: those of the plan, and with "later" those the screen applies itself too.
   std::map<int, PlanLayer> active_layers(bool later) const;

   /// The tiles of all its windows.
   int64_t window_tiles() const;

   /// The state of one of its fades after a call, or nothing when it has none.
   std::optional<FadeState> fade_at(const std::string& which, int call) const;

   /// The layers a display mode has.
   static const std::vector<int>& layers_of(int mode);

   /// Whether a layer turns and scales in a mode.
   static bool is_affine(int mode, int bg);

private:
   json::Object data_;
   const PlanWords* words_;
};

} // namespace jasper
