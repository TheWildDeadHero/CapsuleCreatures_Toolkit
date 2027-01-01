/// @file
/// See plan_fields.h.
#include "assets/screens/plans/plan_fields.h"

#include <algorithm>
#include <cctype>
#include <climits>
#include <map>

#include "assets/screens/map_entry.h"
#include "assets/screens/plans/plan_limits.h"
#include "assets/screens/screen_colors.h"
#include "assets/screens/screen_graphics.h"
#include "assets/texts/screen_picture.h"
#include "errors.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper
{

namespace
{

using Kind = PlanField::Kind;
using Words = PlanField::Words;

/// The highest tag of sprite tiles and palettes.
constexpr int kMaxTag = 0xFFFE;

/// The highest size of a sprite.
constexpr int kMaxSize = 3;

PlanField number_field(const char* key, int missing, const char* help, int lowest, int highest)
{
   return {key, Kind::Number, missing, help, lowest, highest};
}

PlanField flag(const char* key, bool missing, const char* help)
{
   return {key, Kind::Switch, missing, help};
}

PlanField name(const char* missing)
{
   return {"name", Kind::Name, missing, "its name (the export's)"};
}

PlanField asset(const char* key, const char* help, const char* kind)
{
   return {key, Kind::Asset, "", help, 0, 0, Words::None, kind};
}

PlanField word(const char* key, const char* missing, const char* help, Words words)
{
   return {key, Kind::Word, missing, help, 0, 0, words};
}

std::vector<PlanField> layer_fields()
{
   return {
      number_field("bg", 0, "background layer", 0, plan_limits::kLayers - 1),
      number_field("char_block", 0, "character block of its tiles (16 KB each)", 0, plan_limits::kCharBlocks - 1),
      number_field("screen_block", plan_limits::kScreenBlocks - 1, "first screen block of its map (2 KB each)", 0,
                   plan_limits::kScreenBlocks - 1),
      number_field("screen_size", 0,
                   "0 = 32x32 cells, 1 = 64x32, 2 = 32x64, 3 = 64x64 (affine: 16 << size square)", 0,
                   plan_limits::kMaxScreenSize),
      flag("bpp8", false, "8bpp tiles (an affine layer's always are)"),
      number_field("priority", 0, "0 is in front", 0, plan_limits::kPriorities - 1),
      number_field("first_tile", 0, "the tile loads and fills count from (the template's base tile)", 0,
                   MapEntry::kMaxTile),
      asset("tiles", "tiles loaded into its character block (preview)", screen_graphics::kTiles),
      number_field("tiles_offset", 0, "first tile of the load, from first_tile", 0, MapEntry::kMaxTile),
      asset("tilemap", "tilemap copied into its map as stored (preview)", screen_graphics::kTilemap),
      number_field("tilemap_offset", 0, "first map entry the tilemap writes", 0, plan_limits::kMaxMapOffset),
      flag("shown", true, "shown once set up (layers::show())"),
      number_field("scroll_x", 0, "scroll offset across, pixels", SHRT_MIN, SHRT_MAX),
      number_field("scroll_y", 0, "scroll offset down, pixels", SHRT_MIN, SHRT_MAX),
      flag("later", false, "applied later with layers::init() (not part of the Plan)"),
   };
}

std::vector<PlanField> palette_fields()
{
   constexpr int kBanks = screen_colors::kMaxColors / screen_colors::kBankSize;
   return {
      asset("palette", "the palette asset", screen_graphics::kPalette),
      word("target", "bg", "BG palette memory at a bank, or OBJ memory under a tag", Words::Targets),
      number_field("bank", 0, "BG: the first bank it loads into", 0, MapEntry::kMaxBank),
      number_field("tag", 0, "OBJ: its palette tag (the first free bank)", 0, kMaxTag),
      number_field("from_bank", 0, "the asset's first bank loaded", 0, kBanks - 1),
      number_field("banks", 1, "banks loaded (OBJ: one per tag)", 1, MapEntry::kBanks),
   };
}

std::vector<PlanField> window_fields()
{
   constexpr int kNewColumns = 8;
   constexpr int kNewRows = 2;
   return {
      name("window"),
      number_field("bg", 0, "the layer it is mirrored into", 0, plan_limits::kLayers - 1),
      number_field("x", 1, "left column", 0, plan_limits::kMaxCells - 1),
      number_field("y", 1, "top row", 0, plan_limits::kMaxCells - 1),
      number_field("w", kNewColumns, "columns", 1, plan_limits::kMaxCells),
      number_field("h", kNewRows, "rows", 1, plan_limits::kMaxCells),
      number_field("first_tile", 1, "its first tile in the layer's character block", 0, MapEntry::kMaxTile),
      number_field("palette", 0, "its palette bank", 0, MapEntry::kMaxBank),
      number_field("fill", 1, "the colour index it is cleared to (preview)", 0, screen_colors::kBankSize - 1),
   };
}

std::vector<PlanField> sheet_fields()
{
   return {
      number_field("tag", 1, "its tile tag", 0, kMaxTag),
      asset("tiles", "4bpp tiles loaded (sprites::load_sheet())", screen_graphics::kTiles),
      number_field("reserve", 0, "or tiles reserved for the screen to write (sprites::reserve_sheet())", 0,
                   plan_limits::kSpriteTiles),
   };
}

std::vector<PlanField> sprite_fields()
{
   return {
      name("sprite"),
      number_field("sheet", 1, "its sheet's tag", 0, kMaxTag),
      number_field("palette_tag", 0, "its palette's tag", 0, kMaxTag),
      word("shape", "square", "OBJ shape (hal::video::ObjShape)", Words::Shapes),
      number_field("size", 1, "OBJ size 0-3 (with the shape: its pixels)", 0, kMaxSize),
      number_field("x", screen_picture::kWidth / kHalves, "centre x", SHRT_MIN, SHRT_MAX),
      number_field("y", screen_picture::kHeight / kHalves, "centre y", SHRT_MIN, SHRT_MAX),
      number_field("priority", 0, "0 is in front (over layers of the same priority)", 0, plan_limits::kPriorities - 1),
      number_field("subpriority", 0, "lower is in front among equal priorities", 0, UCHAR_MAX),
      number_field("frame", 0, "tile shown, from the sheet's first (an animation frame's value)", 0,
                   plan_limits::kSpriteTiles - 1),
      flag("hflip", false, "mirrored horizontally"),
      flag("vflip", false, "mirrored vertically"),
      word("mode", "normal", "drawing mode (hal::video::ObjMode)", Words::Modes),
      word("affine", plan_fields::kPlain, "affine mode (double: drawn in a box twice its size)", Words::Affine),
   };
}

json::Value check_number(const PlanField& field, const json::Value& raw)
{
   json::Value value = raw;

   if (const std::string* text = raw.text())
   {
      std::optional<int64_t> number = written_number(*text);

      if (!number)
      {
         throw DocumentError(message(field.key, ": a number, got ", json::repr(raw)));
      }

      value = *number;
   }

   const int64_t* number = value.integer();

   if (number == nullptr || *number < field.lowest || *number > field.highest)
   {
      throw DocumentError(message(field.key, ": ", field.lowest, "-", field.highest, ", got ", json::repr(value)));
   }

   return value;
}

json::Value check_switch(const PlanField& field, const json::Value& raw)
{
   static const std::map<std::string, bool> kWords = {{"1", true},  {"true", true},   {"on", true},   {"yes", true},
                                                      {"0", false}, {"false", false}, {"off", false}, {"no", false}};

   if (raw.flag() != nullptr)
   {
      return raw;
   }

   if (const std::string* text = raw.text())
   {
      std::string lower = *text;
      std::ranges::transform(lower, lower.begin(),
                             [](unsigned char c) { return static_cast<char>(std::tolower(c)); });

      if (auto found = kWords.find(lower); found != kWords.end())
      {
         return found->second;
      }

      throw DocumentError(message(field.key, ": on or off, got ", json::repr(raw)));
   }

   throw DocumentError(message(field.key, ": true or false, got ", json::repr(raw)));
}

json::Value check_text(const PlanField& field, const json::Value& raw)
{
   const std::string* text = raw.text();

   if (text == nullptr)
   {
      throw DocumentError(message(field.key, ": a word, got ", json::repr(raw)));
   }

   if (field.kind == Kind::Asset && !text->empty() && !text->starts_with(field.asset_kind + ":"))
   {
      throw DocumentError(message(field.key, ": a ", field.asset_kind, " key (", field.asset_kind, ":NAME), got ",
                                  json::repr(raw)));
   }

   if (field.kind == Kind::Name && !plan_fields::is_name(raw))
   {
      throw DocumentError(message(field.key, ": snake_case (the export's names), got ", json::repr(raw)));
   }

   return raw;
}

} // namespace

std::vector<std::string> PlanField::words_of(const PlanWords& known) const
{
   switch (words)
   {
   case Words::Targets:
      return {"bg", plan_fields::kSpriteColors};

   case Words::Shapes:
      return known.shapes.names();

   case Words::Modes:
      return known.modes.names();

   case Words::Affine:
      return known.affine.names();

   case Words::None:
      break;
   }

   return {};
}

namespace plan_fields
{

const std::vector<PlanField>& of(const std::string& section)
{
   static const std::map<std::string, std::vector<PlanField>> kFields = {
      {kLayers, layer_fields()}, {kPalettes, palette_fields()}, {kWindows, window_fields()},
      {kSheets, sheet_fields()}, {kSprites, sprite_fields()},
   };
   return kFields.at(section);
}

const PlanField& of(const std::string& section, const std::string& key)
{
   const std::vector<PlanField>& fields = of(section);
   auto found = std::ranges::find(fields, key, &PlanField::key);

   if (found == fields.end())
   {
      std::vector<std::string> known;
      std::ranges::transform(fields, std::back_inserter(known), &PlanField::key);
      throw DocumentError(message(section, " have no field ", json::repr(key), " (known: ", join(known, ", "), ")"));
   }

   return *found;
}

json::Value value(const json::Object& item, const std::string& section, const std::string& key)
{
   return item.get(key, of(section, key).missing);
}

int number(const json::Object& item, const std::string& section, const std::string& key)
{
   // A file changed by hand may hold any number; this keeps products of two of them small.
   constexpr int64_t kMost = 1 << 20;
   int64_t missing = *of(section, key).missing.integer();
   return static_cast<int>(std::clamp<int64_t>(item.integer(key, missing), -kMost, kMost));
}

bool is_on(const json::Object& item, const std::string& section, const std::string& key)
{
   const bool* flag = item.get(key).flag();
   return flag != nullptr ? *flag : *of(section, key).missing.flag();
}

std::string text(const json::Object& item, const std::string& section, const std::string& key)
{
   return item.text_or(key, *of(section, key).missing.text());
}

bool is_name(const json::Value& value)
{
   constexpr std::string_view kFirst = "abcdefghijklmnopqrstuvwxyz";
   constexpr std::string_view kOthers = "abcdefghijklmnopqrstuvwxyz0123456789_";
   const std::string* text = value.text();
   return text != nullptr && !text->empty() && kFirst.find(text->front()) != std::string_view::npos &&
          text->find_first_not_of(kOthers) == std::string::npos;
}

json::Value check(const PlanWords& words, const std::string& section, const std::string& key, const json::Value& raw)
{
   const PlanField& field = of(section, key);

   switch (field.kind)
   {
   case Kind::Number:
      return check_number(field, raw);

   case Kind::Switch:
      return check_switch(field, raw);

   case Kind::Word:
      if (std::vector<std::string> known = field.words_of(words);
          raw.text() == nullptr || !contains(known, *raw.text()))
      {
         throw DocumentError(message(key, ": one of ", join(known, ", "), ", got ", json::repr(raw)));
      }

      return raw;

   case Kind::Asset:
   case Kind::Name:
      break;
   }

   return check_text(field, raw);
}

json::Object new_item(const PlanWords& words, const std::string& section,
                      const std::vector<std::pair<std::string, json::Value>>& given)
{
   json::Object item;

   for (const PlanField& field : of(section))
   {
      item.set(field.key, field.missing);
   }

   for (const auto& [key, value] : given)
   {
      item.set(key, check(words, section, key, value));
   }

   return item;
}

} // namespace plan_fields

} // namespace jasper
