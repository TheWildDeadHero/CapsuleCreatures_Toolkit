/// @file
/// The Movement modes tab: on foot, and what scripts switch to.
#pragma once

#include "world_edits/mode_edits.h"
#include "world_panels/world_panel.h"

namespace jasper
{

class ModesPanel : public WorldPanel
{
public:
   using WorldPanel::WorldPanel;

   /// @name Keys of its lists
   ///@{
   static constexpr const char* kModes = "modes";
   static constexpr const char* kPassable = "passable";
   ///@}

   Node view() override;

private:
   Node form(const mode_edits::Row& mode, bool is_foot);
   Node speed_choice(const std::string& label, const char* field, int64_t value);

   /// A check box whose cleared state is the default.
   Node default_off(const std::string& label, const char* field, bool value);
   Node passable_list(const std::vector<std::string>& passable);

   void set(const char* field, const json::Value& value);
   void add();
   void rename();
   void remove();
   void move(int delta);

   /// Goes on with a change the game's scripts do not follow, after asking when they name the mode.
   void with_scripts(const std::string& name, const std::string& action, std::function<void()> then);

   std::string selected_;
};

} // namespace jasper
