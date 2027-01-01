/// @file
/// The world's maps, tinted by where an entry of the bestiary lives.
#pragma once

#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "bestiaries/bestiary.h"
#include "bestiaries/bestiary_views.h"
#include "compilers/images.h"
#include "panels/panel.h"

namespace jasper
{

class BestiaryPanel;

/// The color of a rarity tier, or of a map that is listed without one.
Rgb tier_color(const std::optional<int>& tier);

class HabitatMap
{
public:
   explicit HabitatMap(BestiaryPanel& panel);

   /// @param key      the entry's (empty: none is chosen)
   /// @param habitat  the entry's, or nothing when it is not computed
   Node view(const Bestiary& bestiary, const std::string& key,
             const std::optional<bestiary_views::HabitatView>& habitat);

   /// Stops drawing the maps that are still missing.
   void stop();

private:
   /// Whether an entry lives on a map, and how rare it is there.
   struct Listing
   {
      bool is_listed = false;
      std::optional<int> tier;

      auto operator<=>(const Listing&) const = default;
   };

   /// A map's small picture, and how it is shown for what was asked of it.
   struct Picture
   {
      std::optional<PixelImage> plain;   ///< Nothing when the map does not compile.
      std::map<Listing, std::shared_ptr<const PixelImage>> tinted = {};
   };

   static Node legend(const std::vector<std::string>& tiers, bool is_hidden);
   Node tile(const std::string& map, const Listing& listing, const std::vector<std::string>& tiers);

   /// Draws some of the maps that have no picture yet, and the rest soon.
   void draw_some(const Bestiary& bestiary);

   BestiaryPanel& panel_;
   std::map<std::string, Picture> pictures_;
   std::string drawn_;   ///< The state of the files the pictures were made of.
   std::shared_ptr<WaitingWork> waiting_;
};

} // namespace jasper
