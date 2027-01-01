/// @file
/// See fixed_tileset_edits.h.
#include "tilesets/fixed_tileset_edits.h"

#include <algorithm>

#include "compilers/colors.h"
#include "compilers/images.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "tilesets/tileset_edits.h"
#include "worlds/map_format.h"

namespace jasper::fixed_tileset
{

namespace
{

constexpr std::string_view kPlace = "place";
constexpr std::string_view kPalettes = "palettes";

} // namespace

Entry Entry::from(int64_t number)
{
   return {number & kEntryTileMask, static_cast<int>(number) & (Tile::kFlipH | Tile::kFlipV),
           number >> kEntryBankShift};
}

int64_t Entry::number() const
{
   tileset_edits::whole(tile, 0, kEntryTileMask, "tile");
   tileset_edits::whole(bank, 0, kMaxBank, "bank");
   return tile | flips | bank << kEntryBankShift;
}

const json::Object* place_of(const json::Object& tileset)
{
   return tileset.child(kPlace);
}

void set_place(json::Object& tileset, const std::vector<std::pair<std::string, json::Value>>& fields)
{
   if (place_of(tileset) == nullptr)
   {
      bool is_plain = std::ranges::any_of(tileset.objects("sheets"), [](const json::Object* sheet)
      {
         return !(sheet->get("indexed") == json::Value(true));
      }) || std::ranges::any_of(tileset.objects("metatiles"), [](const json::Object* metatile)
      {
         return metatile->contains("tiles");
      });

      if (is_plain)
      {
         throw DocumentError("only an empty tileset (or one of indexed sheets) becomes a fixed one: its sheets are "
                             "indexed images and its metatiles raw tilemap entries");
      }

      tileset.set(kPlace, json::Object{{"sheet", nullptr}, {"tile", 0}, {"tiles", 1}, {"palette", 0}, {"palettes", 1}});
   }

   json::Object& place = tileset.child_or_new(kPlace);

   for (const auto& [key, value] : fields)
   {
      place.set(key, value);
   }

   const json::Value& sheet = place.get("sheet");

   if (!sheet.is_null() && (sheet.text() == nullptr ||
                            !contains(tileset_edits::names(tileset, "sheets"), *sheet.text())))
   {
      throw DocumentError(message("the tileset has no sheet ", json::repr(sheet)));
   }

   int64_t tile = tileset_edits::whole(place.get("tile"), 0, kMaxTiles - 1, "tile (the first VRAM tile)");
   tileset_edits::whole(place.get("tiles"), 1, kMaxTiles - tile, "tiles (VRAM tiles it owns)");
   int64_t bank = tileset_edits::whole(place.get("palette"), 0, kMaxPalettes - 1, "palette (the first palette bank)");
   int64_t owned = tileset_edits::whole(place.get(kPalettes), 0, kMaxPalettes - bank, "palettes (banks it owns)");
   const json::Array* listed = tileset.array(kPalettes);

   if (listed != nullptr && static_cast<int64_t>(listed->size()) > owned)
   {
      throw DocumentError(message("the tileset lists ", listed->size(), " banks; remove some before owning fewer"));
   }
}

std::vector<std::vector<std::string>> banks(const json::Object& tileset)
{
   std::vector<std::vector<std::string>> found;

   if (const json::Array* listed = tileset.array(kPalettes))
   {
      for (const json::Value& bank : *listed)
      {
         found.push_back(bank.array() != nullptr ? bank.array()->texts() : std::vector<std::string>());
      }
   }

   return found;
}

void set_color(json::Object& tileset, int bank, int entry, const std::string& color)
{
   const json::Object* place = place_of(tileset);

   if (place == nullptr)
   {
      throw DocumentError("only a fixed tileset (one with a placement) lists palette banks");
   }

   int64_t last = std::max<int64_t>(0, place->integer(kPalettes, 0) - 1);
   tileset_edits::whole(bank, 0, last, "bank (the placement's banks)");
   tileset_edits::whole(entry, 0, static_cast<int64_t>(tileset_compiler::kBankColors) - 1, "entry");
   std::optional<Rgb> parsed = Rgb::parse(color);

   if (!parsed)
   {
      throw DocumentError(message("a color looks like #208020, not ", json::repr(color)));
   }

   json::Array& listed = tileset.array_or_new(kPalettes);

   while (static_cast<int>(listed.size()) <= bank)
   {
      listed.add(json::Array::repeat(kBlack, tileset_compiler::kBankColors));
   }

   if (json::Array* colors = listed.edit(static_cast<size_t>(bank)).edit_array())
   {
      colors->edit(static_cast<size_t>(entry)) = parsed->text();
   }
}

void remove_last_bank(json::Object& tileset)
{
   json::Array* listed = tileset.edit_array(kPalettes);

   if (listed == nullptr || listed->empty())
   {
      throw DocumentError("the tileset lists no banks");
   }

   listed->remove_at(listed->size() - 1);

   if (listed->empty())
   {
      tileset.remove(kPalettes);
   }
}

std::string add_metatile(json::Object& tileset, const std::string& wanted)
{
   const json::Object* place = place_of(tileset);

   if (place == nullptr)
   {
      throw DocumentError("raw entries belong to a fixed tileset (one with a placement)");
   }

   int64_t entry = Entry{place->integer("tile", 0), 0, place->integer("palette", 0)}.number();
   std::string name = tileset_edits::unique_name(tileset_edits::names(tileset, "metatiles"), wanted);
   tileset.array_or_new("metatiles").add(json::Object{{"name", name},
                                                      {"entries", json::Array::repeat(entry, kMetatileTiles)}});
   return name;
}

void set_entry(json::Object& tileset, const std::string& name, int slot, const std::optional<Entry>& entry)
{
   json::Array* entries = tileset_edits::edit(tileset, "metatiles", name).edit_array("entries");

   if (entries == nullptr)
   {
      throw DocumentError(message("metatile ", json::repr(name), " has tile references, not raw entries"));
   }

   entries->edit(static_cast<size_t>(slot)) = entry ? entry->number() : 0;
}

std::optional<int> bank_of_tile(const json::Object& tileset, int64_t at)
{
   const json::Object* place = place_of(tileset);
   int64_t tile = (place != nullptr ? place->integer("tile", 0) : 0) + at;

   for (const json::Object* metatile : tileset.objects("metatiles"))
   {
      const json::Array* entries = metatile->array("entries");

      for (size_t i = 0; entries != nullptr && i < entries->size(); i++)
      {
         const int64_t* number = (*entries)[i].integer();

         if (number != nullptr && Entry::from(*number).tile == tile)
         {
            return static_cast<int>(Entry::from(*number).bank);
         }
      }
   }

   return std::nullopt;
}

} // namespace jasper::fixed_tileset
