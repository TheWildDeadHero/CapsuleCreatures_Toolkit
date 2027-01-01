/// @file
/// See plan_assets.h.
#include "assets/screens/plans/plan_assets.h"

#include <utility>

#include "assets/asset_list.h"
#include "assets/screens/screen_graphics.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

template <typename Asset>
const Asset* first_of(const CompiledAssets* compiled, const std::vector<Asset> CompiledAssets::*list)
{
   return compiled != nullptr && !(compiled->*list).empty() ? &(compiled->*list).front() : nullptr;
}

} // namespace

PlanAssets::PlanAssets(const Document& manifest, AssetRules rules) : manifest_(manifest), rules_(std::move(rules))
{
}

const CompiledTiles* PlanAssets::tiles(const std::string& key)
{
   return first_of<CompiledTiles>(find(key, screen_graphics::kTiles), &CompiledAssets::tiles);
}

const CompiledTilemap* PlanAssets::tilemap(const std::string& key)
{
   return first_of<CompiledTilemap>(find(key, screen_graphics::kTilemap), &CompiledAssets::tilemaps);
}

const CompiledPalette* PlanAssets::palette(const std::string& key)
{
   return first_of<CompiledPalette>(find(key, screen_graphics::kPalette), &CompiledAssets::palettes);
}

std::optional<std::string> PlanAssets::problem(const std::string& key) const
{
   auto found = problems_.find(key);
   return found != problems_.end() ? std::optional(found->second) : std::nullopt;
}

const CompiledAssets* PlanAssets::find(const std::string& key, const std::string& kind)
{
   if (key.empty())
   {
      return nullptr;
   }

   auto known = compiled_.find(key);

   if (known == compiled_.end())
   {
      known = compiled_.emplace(key, compile(key, kind)).first;
   }

   return known->second.get();
}

PlanAssets::Compiled PlanAssets::compile(const std::string& key, const std::string& kind)
{
   const json::Object* asset = asset_list::find(manifest_.data(), key);

   if (asset == nullptr)
   {
      problems_[key] = "no such asset in the manifest";
      return nullptr;
   }

   if (!asset->get("kind").is(kind))
   {
      problems_[key] = message("is a ", json::words(asset->get("kind")), ", not a ", kind);
      return nullptr;
   }

   AssetReport report = asset_checks::compile(manifest_, *asset, rules_);

   if (report.error || report.compiled == nullptr)
   {
      problems_[key] = report.error.value_or("does not compile");
      return nullptr;
   }

   return report.compiled;
}

} // namespace jasper
