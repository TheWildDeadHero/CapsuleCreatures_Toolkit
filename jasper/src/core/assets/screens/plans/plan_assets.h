/// @file
/// The compiled assets a plan names, each compiled once, and why one is missing.
#pragma once

#include <map>
#include <memory>
#include <optional>
#include <string>

#include "assets/asset_checks.h"
#include "compilers/assets/asset_records.h"
#include "documents/document.h"

namespace jasper
{

class PlanAssets
{
public:
   /// @param manifest  the manifest; it must outlive this
   PlanAssets(const Document& manifest, AssetRules rules);

   /// @name An asset, or null when there is none
   ///@{
   const CompiledTiles* tiles(const std::string& key);
   const CompiledTilemap* tilemap(const std::string& key);
   const CompiledPalette* palette(const std::string& key);
   ///@}

   /// Why an asset asked for is missing, or nothing.
   std::optional<std::string> problem(const std::string& key) const;

private:
   using Compiled = std::shared_ptr<const CompiledAssets>;

   const CompiledAssets* find(const std::string& key, const std::string& kind);

   /// Compiles an asset, or notes why it does not.
   Compiled compile(const std::string& key, const std::string& kind);

   const Document& manifest_;
   AssetRules rules_;
   std::map<std::string, Compiled> compiled_;
   std::map<std::string, std::string> problems_;
};

} // namespace jasper
