/// @file
/// A tab of the World page that edits one map at a time: the one the Map tab shows, or another.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "world_panels/world_panel.h"

namespace jasper
{

class MapPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// The map shown (empty: none).
   const std::string& map_name() const;

   /// Shows a map; another one than the Map tab's ends following it.
   void show_map(const std::string& name);

   void appear(const std::optional<std::string>& map) override;

protected:
   /// The document of the map shown, or null without one that can be read.
   Document* map() const;

   /// Finds another map when the one shown is gone. Call it first in view().
   void settle_map();

   /// The choice of the map.
   Node map_choice();

   /// Whether the panel shows the Map tab's map.
   Node follow_check();

   /// Changes the map shown.
   bool change_map(const std::string& label, const Change& work);

   /// The found problems of a map as labels.
   /// @param none  what is said without any
   static Node problem_list(const std::vector<std::string>& found, const std::string& none);

private:
   std::string map_name_;
   bool does_follow_ = true;

   /// The map the Map tab shows.
   std::string map_in_front_;
};

} // namespace jasper
