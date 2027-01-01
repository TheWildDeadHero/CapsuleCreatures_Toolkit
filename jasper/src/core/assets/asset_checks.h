/// @file
/// Compiles the assets of an open manifest one by one, with images that are not saved yet.
#pragma once

#include <chrono>
#include <filesystem>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/assets/asset_records.h"
#include "documents/document.h"
#include "game_text/code_page.h"
#include "json/value.h"

namespace jasper
{

/// What a game's assets must keep to.
struct AssetRules
{
   std::shared_ptr<const CodePage> page;   ///< The game's code page.
   int tiles_per_slot = 0;                 ///< Tiles one sprite slot of the engine holds.

   /// The rules of an engine.
   /// @param page  the game's code page, or null for the engine's
   static AssetRules of(const std::filesystem::path& engine, std::shared_ptr<const CodePage> page = nullptr);
};

/// What compiling one asset said.
struct AssetReport
{
   json::Value key;                                    ///< The asset's key.
   std::optional<std::string> error;                   ///< Why it does not compile or fit, or nothing.
   std::shared_ptr<const CompiledAssets> compiled;     ///< What it compiled to, or null.

   /// The compiled sprite, or null when it is none.
   const CompiledSprite* sprite() const;
};

/// What compiling every asset said.
struct AssetReports
{
   std::vector<std::string> problems;                          ///< Keys that stand for the same asset.
   std::vector<std::pair<std::string, AssetReport>> reports;   ///< By the assets' keys.

   /// Sets the report of a key.
   void put(const std::string& key, AssetReport report);

   /// The report of a key, or null.
   const AssetReport* find(const std::string& key) const;

   /// How many assets have an error.
   size_t errors() const;
};

namespace asset_checks
{

/// Compiles one asset.
/// @param manifest  its palettes, folder and unsaved images count
/// @param asset     the asset, which may be a changed copy
AssetReport compile(const Document& manifest, const json::Object& asset, const AssetRules& rules);

/// Keys that stand for the same asset.
std::vector<std::string> key_problems(const Document& manifest);

/// Compiles every asset and finds keys that stand for the same asset.
AssetReports compile_all(const Document& manifest, const AssetRules& rules);

} // namespace asset_checks

/// Compiles every asset of an open manifest a little at a time, so the page stays usable. Assets that did not change
/// since the last check are not compiled again.
class AssetChecker
{
public:
   /// Begins a check; one that runs is dropped.
   /// @param manifest  it must outlive the check
   void start(const Document& manifest, AssetRules rules);

   /// Whether the check is of the manifest as it is now.
   bool is_current() const;

   /// Goes on until the time is up. Only while is_current().
   /// @return whether the check is done
   bool step(std::chrono::milliseconds limit);

   /// Lets go of the manifest and the reports.
   void forget();

   /// What the last check that was done found.
   const AssetReports& reports() const;

private:
   AssetReport report_of(const std::string& key, const json::Object& asset) const;

   const Document* manifest_ = nullptr;
   int revision_ = 0;
   AssetRules rules_ = {};
   json::Object others_;    ///< The manifest without its assets.
   std::map<std::string, std::pair<json::Object, AssetReport>> known_;
   size_t next_ = 0;        ///< The asset that is next.
   AssetReports found_;     ///< By the check that runs.
   AssetReports reports_;
};

} // namespace jasper
