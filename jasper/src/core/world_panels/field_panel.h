/// @file
/// The Field tab: the world's object kinds, map tags, map kinds, darkness levels, fade rules and flight points, and how
/// dark a map is, its tags, its kind and whether it is an escape point.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "compilers/world_places.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class FieldPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// @name Keys of its controls
   /// The lists of names go by their keys in the world.
   ///@{
   static constexpr const char* kMapTags = "map's tags";
   static constexpr const char* kLevels = "levels";
   static constexpr const char* kFades = "fades";
   static constexpr const char* kAddFade = "add fade rule";
   static constexpr const char* kRemoveFade = "remove fade rule";
   static constexpr const char* kFlights = "flights";
   static constexpr const char* kAddFlight = "add flight point";
   static constexpr const char* kRemoveFlight = "remove flight point";
   ///@}

   Node view() override;
   void appear(const std::optional<std::string>& map) override;

private:
   /// A list of names of the world.
   struct NameList
   {
      const char* key;     ///< In the world.
      const char* title;
      const char* what;    ///< What one name is called.
   };

   static const std::vector<NameList> kNameLists;

   /// A change of the map shown; it gets the map and the world.
   using MapChange = std::function<void(json::Object&, const json::Object&)>;

   /// @name The lists of names
   ///@{
   Node names_view(const NameList& list);
   void add_name(const NameList& list);
   void rename(const NameList& list, const std::string& old_name);
   void remove(const NameList& list, const std::string& name);
   ///@}

   /// @name A map
   ///@{

   /// The map shown, or null when there is none or its file cannot be read.
   Document* map() const;
   Node map_view();
   void change_map(const std::string& label, const MapChange& work);
   ///@}

   /// @name Darkness levels
   ///@{
   Node levels_view();
   void set_level(int index, int column, const std::string& text);
   void add_level();
   ///@}

   /// @name Fade rules
   ///@{
   Node fades_view();
   void set_fade(int index, int column, const std::string& text);
   void add_fade();
   void move_fade(int step);
   ///@}

   /// @name Flight points
   ///@{
   Node flights_view();
   Node flight_form(const FlightPoint& point);
   void add_flight();
   ///@}

   /// The name chosen in each list.
   std::map<std::string, std::string> chosen_;

   std::string map_name_;
   std::string flight_;
   int level_ = -1;
   int fade_ = -1;
};

} // namespace jasper
