/// @file
/// Compiles the world's locations, banners and previews (the engine's tools/location_compiler.py).
#pragma once

#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/images.h"
#include "compilers/manifest_sources.h"
#include "game_text/code_page.h"
#include "game_text/field_text.h"
#include "json/value.h"

namespace jasper
{

/// The look of the banner that shows a location's name.
struct BannerStyle
{
   std::string name;
   std::optional<std::vector<Tile>> tiles;   ///< The frame's nine tiles, or nothing for a plain box.
   std::vector<int> palette;                 ///< Its fifteen colors.
   int frames;                               ///< Frames it stays.
   int slide;                                ///< Pixels a frame it slides.
};

/// A place maps belong to.
struct Location
{
   std::string name;
   CodePage::Codes codes;          ///< Its shown name's codes.
   int banner;                     ///< Its banner style's index, or LocationCompiler::kNoBanner.
   bool is_first_visit_only;       ///< Whether its preview shows on the first visit only.
   int first_preview;              ///< Its first preview in the world's list.
   int preview_count;
};

class LocationCompiler
{
public:
   static constexpr int kNoBanner = 0xFF;

   /// What the locations' names and previews need besides the world.
   struct Inputs
   {
      std::filesystem::path folder;            ///< The folder the world's paths start from.
      std::vector<std::string> conditions;     ///< The encounter conditions' names.
      const CodePage& page;                    ///< The game's code page.
      const FieldText* field;                  ///< How the game writes field texts; null without placeholders.
      const ManifestSources& sources;
   };

   /// A map's name and its stripped manifest.
   using Maps = std::vector<std::pair<std::string, json::Object>>;

   /// Compiles a stripped world's locations; throws ManifestError.
   LocationCompiler(const json::Object& world, const Maps& maps, const Inputs& inputs);

   const std::vector<BannerStyle>& styles() const;
   const std::vector<Location>& locations() const;

   /// Per preview, a bit per encounter condition that must hold.
   const std::vector<uint32_t>& previews() const;

   /// The locations' index by map.
   const std::map<std::string, int>& location_of() const;

   /// The transition of warps that name none.
   int transition() const;

private:
   BannerStyle read_style(const std::string& name, const json::Value& value) const;
   Location read_location(const std::string& name, const json::Value& value);

   /// Adds a location's previews.
   /// @return whether they show on the first visit only
   bool read_preview(const json::Value& value, const std::string& where);
   uint32_t read_when(const json::Value& value, const std::string& where) const;

   Inputs inputs_;
   std::vector<BannerStyle> styles_;
   std::vector<Location> locations_;
   std::vector<uint32_t> previews_;
   std::map<std::string, int> location_of_;
   int transition_ = 0;
};

} // namespace jasper
