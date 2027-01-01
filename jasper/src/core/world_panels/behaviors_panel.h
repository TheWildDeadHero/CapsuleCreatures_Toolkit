/// @file
/// The Behaviors tab: what the ground does to who walks on it.
#pragma once

#include "world_edits/behavior_edits.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class BehaviorsPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// @name Keys of its lists
   ///@{
   static constexpr const char* kBehaviors = "behaviors";
   static constexpr const char* kPassable = "passable";
   ///@}

   Node view() override;

private:
   Node form(const behavior_edits::Row& behavior);
   Node wall_checks(const behavior_edits::Row& behavior);
   Node passable_list(const std::vector<std::string>& passable);

   void set_kind(const std::string& kind, const std::string& direction);
   void set_passable(const std::optional<std::vector<std::string>>& modes);
   void add();

   std::string selected_;
};

} // namespace jasper
