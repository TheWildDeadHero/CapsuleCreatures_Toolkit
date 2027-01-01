/// @file
/// The Settings tab of the Scripts page: how the scripts are built, and the size of the result.
#pragma once

#include <optional>
#include <string>

#include "json/value.h"
#include "panels/panel.h"

namespace jasper
{

class ScriptsPage;

class ScriptSettingsPanel : public Panel
{
public:
   explicit ScriptSettingsPanel(ScriptsPage& page);

   Node view() override;

private:
   /// Changes a setting; nothing removes it.
   void set(const std::string& key, const std::optional<json::Value>& value);

   /// Sets a path. An absolute one becomes relative to the scripts manifest.
   void set_file(const std::string& key, const std::string& text);

   Node build_settings(const json::Object& manifest);
   std::optional<Node> glitches(const json::Object& manifest);
   Node machine(const json::Object& manifest);

   ScriptsPage& page_;
};

} // namespace jasper
