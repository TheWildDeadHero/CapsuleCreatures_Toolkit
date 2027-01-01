/// @file
/// See fixed_place_panel.h.
#include "tilesets/fixed_place_panel.h"

#include <algorithm>
#include <array>

#include "compilers/colors.h"
#include "text.h"
#include "tilesets/tileset_panel.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

constexpr int kSwatchZoom = 18;

constexpr std::array<const char*, kMetatileTiles> kSlotNames = {"top-left", "top-right", "bottom-left", "bottom-right"};

} // namespace

FixedPlacePanel::FixedPlacePanel(TilesetPanel& owner) : owner_(owner)
{
}

std::string FixedPlacePanel::key(int slot, const std::string& part)
{
   return message("entry ", slot, " ", part);
}

Node FixedPlacePanel::view()
{
   const json::Object* data = owner_.tileset();

   if (data == nullptr)
   {
      return nodes::label("Make or choose a tileset first.", TextStyle::Muted);
   }

   const json::Object* place = fixed_tileset::place_of(*data);

   if (place == nullptr)
   {
      return nodes::column({
         nodes::label("A fixed tileset's sheet, palette banks and map entries are used as they are, at a place of its "
                      "own in video memory. Imported maps need it; others are packed for each map.", TextStyle::Muted),
         nodes::row({
            nodes::button("Make fixed placement", [this]
            {
               owner_.change_tileset("Make fixed", [this](Document& document)
               {
                  std::vector<std::string> sheets = owner_.sheet_names();
                  json::Value first = sheets.empty() ? json::Value() : json::Value(sheets.front());
                  fixed_tileset::set_place(document.edit_data(), {{"sheet", first}});
               });
            }).with({.tip = "Turn this (empty) tileset into a fixed-placement one: indexed sheets used as they are, "
                            "raw tilemap entries, its own palette banks"}),
            import_button().with({.enabled = owner_.sheet_names().empty()}),
         }),
      });
   }

   return nodes::column({
      nodes::row({place_form(*place).with({.fills = true}), banks_view(*place)}),
      nodes::row({
         import_button(),
         nodes::button("Remove last bank", [this]
         {
            owner_.change_tileset("Remove bank", [](Document& document)
            {
               fixed_tileset::remove_last_bank(document.edit_data());
            });
         }),
      }),
      entries_view(),
   });
}

Node FixedPlacePanel::import_button()
{
   return nodes::button("Import indexed sheet...", [this] { owner_.import_indexed_sheet(); })
      .with({.tip = "A palette PNG whose pixels are palette indices 0-15 (copied next to the tileset)"});
}

void FixedPlacePanel::set(const std::string& key, const json::Value& value)
{
   owner_.change_tileset("Placement", [&](Document& document)
   {
      fixed_tileset::set_place(document.edit_data(), {{key, value}});
   });
}

Node FixedPlacePanel::place_form(const json::Object& place)
{
   auto number = [&](const char* label, const char* key, int64_t least, int64_t most, const char* tip)
   {
      return nodes::number(label, place.integer(key, least), least, most, [this, key](int64_t entered)
      {
         set(key, entered);
      }).with({.tip = tip});
   };

   return nodes::column({
      nodes::choice("Sheet", owner_.sheet_names(), place.text_or("sheet", ""), [this](const std::string& name)
      {
         set("sheet", name);
      }).with({.tip = "The indexed sheet loaded at the first tile (the tileset's VRAM tiles)"}),
      number("First tile", "tile", 0, kMaxTiles - 1, "First VRAM tile the tileset's sheet is loaded at"),
      number("Tiles owned", "tiles", 1, kMaxTiles,
             "VRAM tiles the tileset owns (no other tileset of a map may place them)"),
      number("First bank", "palette", 0, kMaxPalettes - 1, "First palette bank the tileset's banks load to"),
      number("Banks owned", "palettes", 0, kMaxPalettes, "Palette banks the tileset owns"),
   });
}

Node FixedPlacePanel::banks_view(const json::Object& place)
{
   std::vector<std::vector<std::string>> listed = fixed_tileset::banks(*owner_.tileset());
   constexpr int kColors = static_cast<int>(tileset_compiler::kBankColors);
   int rows = std::max(static_cast<int>(listed.size()), static_cast<int>(place.integer("palettes", 0)));

   if (rows == 0)
   {
      return nodes::label("No banks owned", TextStyle::Muted);
   }

   auto image = std::make_shared<PixelImage>(PixelImage::blank(kColors, rows));

   for (size_t row = 0; row < listed.size(); row++)
   {
      for (size_t entry = 0; entry < std::min(listed[row].size(), tileset_compiler::kBankColors); entry++)
      {
         image->set(row * tileset_compiler::kBankColors + entry, Rgb::parse(listed[row][entry]).value_or(Rgb{}));
      }
   }

   PictureNode picture;
   picture.image = std::move(image);
   picture.zoom = kSwatchZoom;
   picture.line_step = 1;
   picture.is_checkered = true;
   picture.on_event = [this](const PictureEvent& event)
   {
      if (event.kind == PictureEvent::Kind::Press && !event.is_secondary)
      {
         change_color(event.y, event.x);
      }
   };

   int64_t first = place.integer("palette", 0);
   return nodes::column({
      nodes::label(message("Palette banks ", first, "-", first + rows - 1)),
      Node{std::move(picture)}.with(
         {.key = kBanks, .tip = "One row per bank, 16 colors each, entry 0 included: click a color to change it. A "
                                "bank without colors yet is empty; clicking adds it."}),
   });
}

void FixedPlacePanel::change_color(int bank, int entry)
{
   std::vector<std::vector<std::string>> listed = fixed_tileset::banks(*owner_.tileset());
   auto row = static_cast<size_t>(bank);
   auto column = static_cast<size_t>(entry);
   std::string now = row < listed.size() && column < listed[row].size() ? listed[row][column] : fixed_tileset::kBlack;

   ask_color(message("Bank ", bank, " entry ", entry), Rgb::parse(now).value_or(Rgb{}), [this, bank, entry](Rgb color)
   {
      owner_.change_tileset("Bank color", [&](Document& document)
      {
         fixed_tileset::set_color(document.edit_data(), bank, entry, color.text());
      });
   });
}

Node FixedPlacePanel::entries_view()
{
   const json::Object* metatile = owner_.metatile();
   const json::Array* numbers = metatile != nullptr ? metatile->array("entries") : nullptr;

   if (numbers == nullptr)
   {
      return nodes::label("Choose a metatile with raw entries to change them here.", TextStyle::Muted);
   }

   std::vector<Node> rows;

   for (size_t slot = 0; slot < kSlotNames.size() && slot < numbers->size(); slot++)
   {
      const int64_t* number = (*numbers)[slot].integer();
      rows.push_back(entry_row(owner_.metatile_name(), static_cast<int>(slot), kSlotNames[slot],
                               fixed_tileset::Entry::from(number != nullptr ? *number : 0)));
   }

   return nodes::group("Raw entries of " + owner_.metatile_name(), nodes::column(std::move(rows)))
      .with({.tip = "The metatile's tilemap entries: VRAM tile, mirrors and palette bank (any tile of any fixed "
                    "tileset the map loads)"});
}

Node FixedPlacePanel::entry_row(const std::string& name, int slot, const std::string& label,
                                const fixed_tileset::Entry& entry)
{
   auto set_entry = [this, name, slot](const fixed_tileset::Entry& next)
   {
      owner_.change_tileset("Set entry", [&](Document& document)
      {
         fixed_tileset::set_entry(document.edit_data(), name, slot, next);
      });
   };

   auto flip = [&](const char* text, int bit)
   {
      return nodes::check(text, (entry.flips & bit) != 0, [set_entry, entry, bit](bool)
      {
         set_entry({entry.tile, entry.flips ^ bit, entry.bank});
      }).with({.key = key(slot, text)});
   };

   return nodes::row({
      nodes::label(label).with({.fills = true}),
      nodes::number("Tile", entry.tile, 0, kEntryTileMask, [set_entry, entry](int64_t tile)
      {
         set_entry({tile, entry.flips, entry.bank});
      }).with({.key = key(slot, "Tile")}),
      flip("H", Tile::kFlipH),
      flip("V", Tile::kFlipV),
      nodes::number("Bank", entry.bank, 0, fixed_tileset::kMaxBank, [set_entry, entry](int64_t bank)
      {
         set_entry({entry.tile, entry.flips, bank});
      }).with({.key = key(slot, "Bank")}),
   });
}

} // namespace jasper
