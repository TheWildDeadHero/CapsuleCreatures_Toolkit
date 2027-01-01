/// @file
/// The Locations tab: the world's named places with their name banners and previews, the maps in them, and the
/// transition of warps.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "pages/engine_folder.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class LocationsPanel : public WorldPanel
{
public:
   LocationsPanel(World& world, EngineFinder engine);

   /// @name Keys of its controls
   ///@{
   static constexpr const char* kStyles = "banner styles";
   static constexpr const char* kAddStyle = "add style";
   static constexpr const char* kRemoveStyle = "remove style";
   static constexpr const char* kStyleName = "style name";
   static constexpr const char* kLocations = "locations";
   static constexpr const char* kAddLocation = "add location";
   static constexpr const char* kRemoveLocation = "remove location";
   static constexpr const char* kSequences = "sequences";
   static constexpr const char* kAddSequence = "add sequence";
   static constexpr const char* kRemoveSequence = "remove sequence";
   ///@}

   Node view() override;
   void appear(const std::optional<std::string>& map) override;

private:
   /// Drops choices that are gone, and checks the world again if it changed.
   void update();
   Node problems_view() const;

   /// Asks for a file and hands over its path from the world's folder.
   void ask_file(const std::string& title, const char* ending, std::function<void(std::string)> then) const;

   /// @name Banner styles
   ///@{
   Node styles_view();

   /// The chosen style's fields, or nothing.
   std::optional<Node> style_form();
   void set_style(const std::string& field, const json::Value& value);
   void pick_color(const std::string& field);
   void add_style();
   void rename_style(const std::string& name);
   ///@}

   /// @name The map
   ///@{
   Node map_view();
   void set_map_location(const std::string& location);
   ///@}

   /// @name Locations
   ///@{
   Node locations_view();

   /// The chosen location's fields, or nothing.
   std::optional<Node> location_form();
   void add_location();
   void rename_location(const std::string& key);
   ///@}

   /// @name Previews
   ///@{
   Node sequences_view();
   Node sequence_form(const json::Object& entry);
   ///@}

   EngineFinder engine_;

   /// What is chosen (empty: none).
   std::string style_;
   std::string key_;
   int sequence_ = -1;
   std::string map_name_;
   bool does_follow_map_ = true;

   /// The problems found, and the state of the world they belong to.
   std::vector<std::string> problems_;
   std::string checked_;
};

} // namespace jasper
