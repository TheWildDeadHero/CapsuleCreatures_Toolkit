/// @file
/// The Build settings tab: the "build" object of the project manifest.
#pragma once

#include <map>
#include <string>

#include "project/project_build.h"
#include "project_panels/project_panel.h"

namespace jasper
{

class BuildSettingsPanel : public ProjectPanel
{
public:
   using ProjectPanel::ProjectPanel;

   Node view() override;

private:
   Node field(const project_build::Row& row);
   Node wait_states(const project_build::Row& row);

   /// Sets a setting from a number or a typed text, unless it has that value already.
   void set(const std::string& key, const json::Value& value);

   /// Turns a setting of the game's own on or off.
   void use(const std::string& key, bool is_own);

   /// The values of settings that were turned off, for turning them on again.
   std::map<std::string, int64_t> remembered_;
};

} // namespace jasper
