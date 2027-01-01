/// @file
/// See screen_forms.h.
#include "asset_panels/screen_forms.h"

#include <algorithm>
#include <array>
#include <climits>

#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_tiles.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr int kMaxCanvas = 512;
constexpr int kMaxRows = 256;
constexpr int kMaxBrush = screen_graphics::kRowCells * 2;
constexpr float kShapeLines = 14;

/// A depth of tiles and its name.
struct Depth
{
   const char* name;
   int bpp;
};

constexpr std::array<Depth, 2> kDepths = {{
   {"4bpp (16 colors, a bank)", screen_tiles::kBpp4},
   {"8bpp (256 colors)", screen_tiles::kBpp8},
}};

/// A cell count as rows.
int rows_of(size_t cells, int columns)
{
   return (static_cast<int>(cells) + columns - 1) / columns;
}

size_t cells_in(const json::Object& asset)
{
   const json::Array* cells = asset.array("cells");
   return cells != nullptr ? cells->size() : 0;
}

} // namespace

void ScreenFormHost::set(const std::string& name, const json::Value& value) const
{
   edit(message("Set ", name), [&](ScreenGraphics& graphics, const std::string& key)
   {
      graphics.set_fields(key, {{name, value}});
   });
}

// -- tiles ------------------------------------------------------------------------------------------------------------

TileForm::TileForm(ScreenFormHost host) : host_(std::move(host))
{
}

void TileForm::reset()
{
   typed_.reset();
   problem_.clear();
}

Node TileForm::view(const json::Object& asset)
{
   bool is_file = asset.contains("data");
   int64_t bpp = asset.integer("bpp", screen_tiles::kBpp4);
   auto depth = std::ranges::find(kDepths, bpp, &Depth::bpp);
   std::vector<std::string> depths;
   std::ranges::transform(kDepths, std::back_inserter(depths), &Depth::name);

   return nodes::column({
      nodes::label(message("Source: ", is_file ? message("data file ", asset.text_or("data", ""))
                                               : "shapes drawn on a canvas")).with({.key = "source"}),
      nodes::choice_at("Colors", std::move(depths),
                       depth != kDepths.end() ? static_cast<int>(depth - kDepths.begin()) : -1, [this](int place)
      {
         host_.set("bpp", kDepths.at(static_cast<size_t>(place)).bpp);
      }),
      nodes::number("Sheet columns", asset.integer("columns", 0), 0, UCHAR_MAX, [this](int64_t columns)
      {
         host_.set("columns", columns == 0 ? json::Value() : json::Value(columns));
      }).with({.tip = "0: not recorded"}),
      nodes::row({size(asset, "Canvas", "width"), size(asset, "x", "height"), nodes::label("pixels")})
         .with({.enabled = !is_file}),
      nodes::number("Fill index", asset.integer("fill", 0), 0, UCHAR_MAX, [this](int64_t fill)
      {
         host_.set("fill", fill);
      }).with({.enabled = !is_file}),
      blocks(asset).with({.enabled = !is_file}),
      shapes(asset, is_file),
   });
}

Node TileForm::size(const json::Object& asset, const std::string& label, const std::string& name) const
{
   // The fields step by pixels, and a canvas is whole tiles.
   int64_t held = asset.integer(name, Tile::kSize);
   return nodes::number(label, held, Tile::kSize, kMaxCanvas, [this, name, held](int64_t pixels)
   {
      int64_t whole = pixels > held ? (pixels + Tile::kSize - 1) / Tile::kSize : pixels / Tile::kSize;
      host_.set(name, whole * Tile::kSize);
   }).with({.key = name, .tip = message("In steps of ", Tile::kSize, " pixels")});
}

Node TileForm::blocks(const json::Object& asset) const
{
   const json::Array* sides = asset.array("block");
   constexpr size_t kSides = 2;
   bool is_used = sides != nullptr;
   bool has_sides = is_used && sides->size() == kSides;
   int64_t w = has_sides ? (*sides)[0].whole().value_or(1) : 1;
   int64_t h = has_sides ? (*sides)[1].whole().value_or(1) : 1;
   auto cut = [this](int64_t columns, int64_t rows) { host_.set("block", json::Array{columns, rows}); };

   return nodes::column({
      nodes::check("cut by blocks (sprite frames)", is_used, [this, cut, w, h](bool is_on)
      {
         is_on ? cut(w, h) : host_.set("block", {});
      }),
      nodes::row({
         nodes::number("Block", w, 1, kMaxCanvas / Tile::kSize, [cut, h](int64_t columns) { cut(columns, h); })
            .with({.key = "block columns"}),
         nodes::number("x", h, 1, kMaxCanvas / Tile::kSize, [cut, w](int64_t rows) { cut(w, rows); })
            .with({.key = "block rows"}),
         nodes::label("tiles"),
      }).with({.enabled = is_used}),
   });
}

Node TileForm::shapes(const json::Object& asset, bool is_file)
{
   json::Value held = asset.get("shapes", json::Array());
   CodeNode code = {.text = typed_.value_or(json::format(held)), .is_read_only = is_file, .has_line_numbers = false,
                    .commit = [this](const std::string& text) { typed_ = text; }, .color = {}, .complete = {},
                    .help = {}};
   std::string problem = is_file ? "a data file's tiles have no shapes" : problem_;

   return nodes::column({
      nodes::label("Shapes"),
      Node{std::move(code)}.with({.key = kShapes + asset.text_or("key", ""),
                                  .tip = "The asset compiler's shapes (rect, frame, circle, ring, ellipse, gradients, "
                                         "stripes, checker, dots ...) drawn in order with palette indices",
                                  .height = kShapeLines}),
      nodes::row({nodes::button("Apply shapes", [this] { apply(); }).with({.enabled = !is_file}),
                  nodes::label(problem, TextStyle::Warning).with({.key = "shapes problem", .fills = true})}),
   });
}

void TileForm::apply()
{
   if (!typed_)
   {
      return;
   }

   try
   {
      json::Value shapes = json::parse(*typed_);
      problem_.clear();

      if (host_.edit("Tile shapes", [&](ScreenGraphics& graphics, const std::string& key)
          {
             graphics.set_shapes(key, shapes);
          }))
      {
         reset();
      }
   }
   catch (const StudioError& e)
   {
      // What was typed stays, so it can be corrected.
      problem_ = message("JSON error: ", e.what());
   }

   host_.refresh();
}

// -- maps -------------------------------------------------------------------------------------------------------------

MapForm::MapForm(ScreenFormHost host) : host_(std::move(host))
{
}

int MapForm::bank() const
{
   return brush_.bank;
}

int MapForm::entry_of(const json::Object& asset) const
{
   return asset.get("affine").is_truthy() ? brush_.tile & MapEntry::kMaxAffineTile : brush_.number();
}

Node MapForm::part(const std::string& label, int& held, int least, int most)
{
   return nodes::number(label, held, least, most, [this, &held](int64_t number)
   {
      held = static_cast<int>(number);
      host_.refresh();
   });
}

Node MapForm::view(const json::Object& asset, const CompiledTilemap* compiled)
{
   constexpr int kEntryDigits = 4;
   bool is_file = asset.contains("data");
   bool is_affine = asset.get("affine").is_truthy();
   int columns = screen_graphics::columns_of(asset);
   size_t count = !is_file ? cells_in(asset) : compiled != nullptr ? compiled->cells.size() : 0;
   int entry = entry_of(asset);
   auto flip = [this](const std::string& label, bool& held)
   {
      return nodes::check(label, held, [this, &held](bool is_on)
      {
         held = is_on;
         host_.refresh();
      });
   };

   return nodes::column({
      nodes::row({
         nodes::label(message("Source: ", is_file ? message("data file ", asset.text_or("data", ""))
                                                  : "cells in the manifest")).with({.key = "source", .fills = true}),
         nodes::button("Turn into cells", [this]
         {
            host_.edit("Tilemap to cells",
                       [](ScreenGraphics& graphics, const std::string& key) { graphics.to_cells(key); });
         }).with({.tip = "Copy the file's entries into the manifest, so they can be painted (the file stays)",
                  .enabled = is_file && compiled != nullptr}),
      }),
      nodes::number("Columns", columns, 1, UCHAR_MAX, [this](int64_t wanted)
      {
         host_.set("columns", wanted == screen_graphics::kRowCells ? json::Value() : json::Value(wanted));
      }),
      nodes::number("Rows", std::max(1, rows_of(count, columns)), 1, kMaxRows, [this](int64_t rows)
      {
         host_.edit("Tilemap rows", [rows](ScreenGraphics& graphics, const std::string& key)
         {
            graphics.set_rows(key, static_cast<int>(rows));
         });
      }).with({.enabled = !is_file}),
      nodes::check("affine (one tile byte a cell, 8bpp tiles)", is_affine, [this](bool is_on)
      {
         host_.set("affine", is_on ? json::Value(true) : json::Value());
      }),
      nodes::group("Brush", nodes::column({
         nodes::row({part("Paint tile", brush_.tile, 0, MapEntry::kMaxTile),
                     part("bank", brush_.bank, 0, MapEntry::kMaxBank)}),
         nodes::row({flip("h-flip", brush_.is_flipped_h), flip("v-flip", brush_.is_flipped_v)}),
         nodes::row({part("Rectangle", across_, 1, kMaxBrush), part("x", down_, 1, kMaxBrush),
                     nodes::label("cells")}),
         part("Tile step", step_, 0, MapEntry::kMaxTile)
            .with({.tip = "0: the same tile everywhere; 1: a run of tiles, cell by cell, row by row"}),
         nodes::label(message("Entry: ", MapEntry::text_of(entry, is_affine), " (",
                              hex_text(static_cast<uint32_t>(entry), kEntryDigits), ")")).with({.key = "entry"}),
      })),
      nodes::label("Click a cell of the preview to paint the entry there; click the tiles strip to pick a tile.",
                   TextStyle::Muted),
   });
}

void MapForm::pick(int tile)
{
   brush_.tile = std::clamp(tile, 0, MapEntry::kMaxTile);
   host_.refresh();
}

void MapForm::paint(const json::Object& asset, int x, int y)
{
   int columns = screen_graphics::columns_of(asset);
   int rows = rows_of(cells_in(asset), columns);
   int entry = entry_of(asset);
   ScreenGraphics::Area area = {x, y, std::min(across_, columns - x), std::min(down_, rows - y), step_};
   host_.edit("Paint tilemap", [entry, area](ScreenGraphics& graphics, const std::string& key)
   {
      graphics.paint(key, entry, area);
   });
}

// -- palettes ---------------------------------------------------------------------------------------------------------

PaletteForm::PaletteForm(ScreenFormHost host) : host_(std::move(host))
{
}

int PaletteForm::chosen() const
{
   return chosen_;
}

void PaletteForm::choose(int color)
{
   chosen_ = std::clamp(color, 0, screen_colors::kMaxColors - 1);
   host_.refresh();
}

void PaletteForm::set(const json::Value& color) const
{
   host_.edit("Set color", [this, &color](ScreenGraphics& graphics, const std::string& key)
   {
      graphics.set_color(key, chosen_, color);
   });
}

Node PaletteForm::view(const CompiledPalette* palette)
{
   static const PaletteWords kNone;
   const PaletteWords& colors = palette != nullptr ? palette->colors : kNone;
   int banks = std::max(1, rows_of(colors.size(), screen_colors::kBankSize));
   auto place = static_cast<size_t>(chosen_);
   std::string shown = place < colors.size() ? screen_colors::hex_of(colors[place]) : "";
   Rgb color = screen_colors::shown(colors, chosen_);

   return nodes::column({
      nodes::number("Banks", banks, 1, screen_colors::kMaxColors / screen_colors::kBankSize, [this](int64_t wanted)
      {
         host_.edit("Palette banks", [wanted](ScreenGraphics& graphics, const std::string& key)
         {
            graphics.set_banks(key, static_cast<int>(wanted));
         });
      }),
      nodes::number("Entry", chosen_, 0, screen_colors::kMaxColors - 1,
                    [this](int64_t number) { choose(static_cast<int>(number)); })
         .with({.tip = "Or click a color of the preview"}),
      nodes::row({
         nodes::text("Color", shown, [this, shown](const std::string& text)
         {
            std::string wanted = trimmed(text);
            std::optional<int64_t> number = written_number(wanted);

            if (wanted == shown)
            {
               return;
            }

            if (!wanted.starts_with('#') && !number)
            {
               host_.refresh();
               host_.say(message(json::repr(wanted), ": a color is #rrggbb or a BGR555 number"));
               return;
            }

            set(number ? json::Value(*number) : json::Value(wanted));
         }).with({.key = kColor, .tip = "#rrggbb, or the GBA's number", .fills = true}),
         nodes::swatch(color),
         nodes::button("Pick...", [this, color]
         {
            ask_color(color, [this](Rgb picked) { set(picked.text()); });
         }).with({.tip = "Choose the color (5 bits a channel are kept)"}),
      }),
      nodes::label("Entry 0 of a bank is transparent for tiles and sprites; a BG bank 0's entry 0 is the backdrop.",
                   TextStyle::Muted),
   });
}

} // namespace jasper
