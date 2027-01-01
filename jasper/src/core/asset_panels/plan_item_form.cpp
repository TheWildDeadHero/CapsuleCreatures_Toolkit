/// @file
/// See plan_item_form.h.
#include "asset_panels/plan_item_form.h"

#include <algorithm>
#include <map>

#include "assets/asset_list.h"
#include "assets/screens/plans/plan_fields.h"
#include "compilers/images.h"
#include "text.h"

namespace jasper::plan_item_form
{

namespace
{

constexpr const char* kNoAsset = "(none)";

/// Bytes of a window's tile: four bits per pixel.
constexpr int64_t kWindowTileBytes = Tile::kPixels / 2;

Node asset_choice(const PlanField& field, const std::string& current, const Document* manifest, const SetField& set)
{
   std::vector<std::string> values = {""};
   std::vector<std::string> shown = {kNoAsset};

   if (manifest != nullptr)
   {
      std::vector<std::string> keys = asset_list::keys(manifest->data(), field.asset_kind);
      values.insert(values.end(), keys.begin(), keys.end());
      shown.insert(shown.end(), keys.begin(), keys.end());
   }

   if (!contains(values, current))
   {
      values.push_back(current);
      shown.push_back(message(current, " (missing)"));
   }

   int chosen = index_of(values, current);
   return nodes::choice_at(field.key, std::move(shown), chosen, [set, name = field.key, values](int place)
   {
      set(name, values.at(static_cast<size_t>(place)));
   });
}

Node field_of(const PlanWords& words, const std::string& section, const json::Object& item, const PlanField& field,
              const Document* manifest, const SetField& set)
{
   const std::string& name = field.key;
   auto commit = [set, name](const auto& value) { set(name, value); };

   switch (field.kind)
   {
   case PlanField::Kind::Number:
      return nodes::number(name, plan_fields::number(item, section, name), field.lowest, field.highest, commit);

   case PlanField::Kind::Switch:
      return nodes::check(name, plan_fields::is_on(item, section, name), commit);

   case PlanField::Kind::Word:
      return nodes::choice(name, field.words_of(words), plan_fields::text(item, section, name), commit);

   case PlanField::Kind::Asset:
      return asset_choice(field, plan_fields::text(item, section, name), manifest, set);

   case PlanField::Kind::Name:
      break;
   }

   std::string held = plan_fields::text(item, section, name);
   return nodes::text(name, held, [set, name, held](const std::string& text)
   {
      if (trimmed(text) != held)
      {
         set(name, trimmed(text));
      }
   });
}

} // namespace

std::string title_of(const std::string& section)
{
   static const std::map<std::string, std::string> kTitles = {
      {plan_fields::kLayers, "Layers"}, {plan_fields::kPalettes, "Palettes"}, {plan_fields::kWindows, "Windows"},
      {plan_fields::kSheets, "Sprite sheets"}, {plan_fields::kSprites, "Sprites"}};
   return kTitles.at(section);
}

std::string label_of(const ScreenPlan& plan, const std::string& section, const json::Object& item)
{
   if (section == plan_fields::kLayers)
   {
      PlanLayer layer = PlanLayer::of(item, plan.mode());
      std::string loads = trimmed(message(layer.tiles, " ", layer.tilemap));
      return message("BG", layer.bg, layer.is_later ? " (later)" : "", ": char ", layer.char_block, ", screen ",
                     layer.screen_block, loads.empty() ? "" : "  ", loads);
   }

   if (section == plan_fields::kPalettes)
   {
      PlanPalette palette = PlanPalette::of(item);
      return message(palette.palette.empty() ? kNoAsset : palette.palette, " -> ",
                     palette.is_for_sprites ? message("OBJ tag ", palette.tag) : message("BG bank ", palette.bank));
   }

   if (section == plan_fields::kWindows)
   {
      PlanWindow window = PlanWindow::of(item);
      return message(window.name, ": BG", window.bg, " ", window.w, "x", window.h, " at ", window.x, ",", window.y,
                     ", ", window.tiles(), " tiles ", window.tiles() * kWindowTileBytes, " B");
   }

   if (section == plan_fields::kSheets)
   {
      PlanSheet sheet = PlanSheet::of(item);
      return message("tag ", sheet.tag, ": ",
                     sheet.tiles.empty() ? message(sheet.reserve, " reserved tiles") : sheet.tiles);
   }

   PlanSprite sprite = PlanSprite::of(item, plan.words());
   return message(sprite.name, ": sheet ", sprite.sheet, " at ", sprite.x, ",", sprite.y);
}

Node view(const PlanWords& words, const std::string& section, const json::Object& item, const Document* manifest,
          const SetField& set)
{
   std::vector<Node> fields;
   std::ranges::transform(plan_fields::of(section), std::back_inserter(fields), [&](const PlanField& field)
   {
      return field_of(words, section, item, field, manifest, set).with({.tip = field.help});
   });
   return nodes::column(std::move(fields));
}

} // namespace jasper::plan_item_form
