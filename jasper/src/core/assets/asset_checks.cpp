/// @file
/// See asset_checks.h.
#include "assets/asset_checks.h"

#include <algorithm>
#include <map>

#include "assets/asset_list.h"
#include "assets/text_box_fonts.h"
#include "compilers/assets/asset_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

AssetRules AssetRules::of(const std::filesystem::path& engine, std::shared_ptr<const CodePage> page)
{
   constexpr int64_t kUsualTilesPerSlot = 64;
   int64_t tiles = engine_folder::header_constant(engine, "capsule/gfx/sprites.h", "kTilesPerSlot",
                                                  kUsualTilesPerSlot);
   return {page != nullptr ? std::move(page) : std::make_shared<const CodePage>(engine_folder::default_page(engine)),
           static_cast<int>(tiles)};
}

const CompiledSprite* AssetReport::sprite() const
{
   return compiled != nullptr && !compiled->sprites.empty() ? &compiled->sprites.front() : nullptr;
}

const AssetReport* AssetReports::find(const std::string& key) const
{
   auto found = std::ranges::find(reports, key, &std::pair<std::string, AssetReport>::first);
   return found != reports.end() ? &found->second : nullptr;
}

void AssetReports::put(const std::string& key, AssetReport report)
{
   auto same = std::ranges::find(reports, key, &std::pair<std::string, AssetReport>::first);

   if (same != reports.end())
   {
      same->second = std::move(report);
   }
   else
   {
      reports.emplace_back(key, std::move(report));
   }
}

size_t AssetReports::errors() const
{
   return static_cast<size_t>(std::ranges::count_if(reports, [](const auto& entry)
   {
      return entry.second.error.has_value();
   }));
}

namespace asset_checks
{

namespace
{

/// A refusal without the place of the only asset: the report names it.
std::string without_place(const std::string& refusal)
{
   constexpr std::string_view kOwnPlace = "asset 0 (";
   std::string said = refusal;

   if (said.starts_with(kOwnPlace))
   {
      said.erase(0, said.find(')') + 1);
      said.erase(0, std::min(said.find_first_not_of(" :"), said.size()));
   }

   return said.empty() ? "invalid" : said;
}

AssetReport compile_box(const Document& manifest, const json::Object& box)
{
   auto compiled = std::make_shared<CompiledAssets>();

   try
   {
      compiled->text_boxes.push_back(text_box_fonts::compile(box, manifest.path().parent_path()));
   }
   catch (const DocumentError& e)
   {
      return {box.get("key"), e.what(), nullptr};
   }

   std::vector<std::string> missing = text_box_fonts::named(box);
   std::erase_if(missing, [known = text_box_fonts::known(manifest)](const std::string& font)
   {
      return contains(known, font);
   });
   std::optional<std::string> error;

   if (!missing.empty())
   {
      error = message("names ", join(missing, ", "), ": no font asset of this manifest");
   }

   return {box.get("key"), error, compiled};
}

} // namespace

AssetReport compile(const Document& manifest, const json::Object& asset, const AssetRules& rules)
{
   if (asset.get("kind").is(text_box_fonts::kKind))
   {
      return compile_box(manifest, asset);
   }

   json::Object alone = {{"schema", assets::kSchema},
                         {"palettes", manifest.data().get("palettes", json::Object())},
                         {"assets", json::Array{asset}}};
   assets::Options options = {{rules.page}};
   options.unsaved = &manifest.pending_images();
   std::shared_ptr<const CompiledAssets> compiled;

   try
   {
      compiled = std::make_shared<const CompiledAssets>(assets::compile(alone, manifest.path().parent_path(),
                                                                        options));
   }
   catch (const StudioError& e)
   {
      return {asset.get("key"), without_place(e.what()), nullptr};
   }

   AssetReport report = {asset.get("key"), std::nullopt, compiled};

   // The build checks this as well; it is said here first.
   if (const CompiledSprite* sprite = report.sprite();
       sprite != nullptr && sprite->tiles_total > static_cast<size_t>(rules.tiles_per_slot))
   {
      report.error = message("frames use ", sprite->tiles_total, " tiles; a sprite slot holds ", rules.tiles_per_slot,
                             " (fewer frames, or a smaller size)");
   }

   return report;
}

std::vector<std::string> key_problems(const Document& manifest)
{
   std::vector<std::string> problems;
   std::map<uint32_t, json::Value> seen;

   for (const json::Object* asset : asset_list::assets(manifest.data()))
   {
      const json::Value& key = asset->get("key");
      std::optional<uint32_t> hash = asset_list::hash_of(key);

      if (!hash)
      {
         continue;
      }

      if (auto other = seen.find(*hash); other != seen.end())
      {
         problems.push_back(message(json::repr(key), " has the same key as ", json::repr(other->second)));
      }

      seen[*hash] = key;
   }

   return problems;
}

AssetReports compile_all(const Document& manifest, const AssetRules& rules)
{
   AssetReports all = {key_problems(manifest), {}};

   for (const json::Object* asset : asset_list::assets(manifest.data()))
   {
      all.put(json::words(asset->get("key")), compile(manifest, *asset, rules));
   }

   return all;
}

} // namespace asset_checks

// -- AssetChecker -----------------------------------------------------------------------------------------------------

void AssetChecker::start(const Document& manifest, AssetRules rules)
{
   json::Object others = manifest.data();
   others.remove("assets");

   // Palettes and the page count for every asset.
   if (others != others_ || rules.page != rules_.page)
   {
      known_.clear();
   }

   manifest_ = &manifest;
   revision_ = manifest.revision();
   rules_ = std::move(rules);
   others_ = std::move(others);
   found_ = {asset_checks::key_problems(manifest), {}};
   next_ = 0;
}

bool AssetChecker::is_current() const
{
   return manifest_ != nullptr && revision_ == manifest_->revision();
}

AssetReport AssetChecker::report_of(const std::string& key, const json::Object& asset) const
{
   auto known = known_.find(key);
   return known != known_.end() && known->second.first == asset ? known->second.second
                                                                : asset_checks::compile(*manifest_, asset, rules_);
}

bool AssetChecker::step(std::chrono::milliseconds limit)
{
   auto end = std::chrono::steady_clock::now() + limit;
   std::vector<const json::Object*> assets = asset_list::assets(manifest_->data());

   while (next_ < assets.size())
   {
      const json::Object& asset = *assets[next_++];
      std::string key = json::words(asset.get("key"));
      AssetReport report = report_of(key, asset);

      // What the next check finds unchanged is not compiled again.
      known_[key] = {asset, report};
      found_.put(key, std::move(report));

      if (std::chrono::steady_clock::now() >= end && next_ < assets.size())
      {
         return false;
      }
   }

   reports_ = std::move(found_);
   found_ = {};
   return true;
}

void AssetChecker::forget()
{
   *this = {};
}

const AssetReports& AssetChecker::reports() const
{
   return reports_;
}

} // namespace jasper
