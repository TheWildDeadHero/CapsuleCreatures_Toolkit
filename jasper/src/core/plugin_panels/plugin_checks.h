/// @file
/// What the game's plugins find wrong in its world and bestiary. Their checks are Python code: they are asked beside
/// the window, and what they said last stands until the next answer.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "panels/panel.h"
#include "plugin_panels/open_plugins.h"

namespace jasper
{

/// Something a plugin says.
struct PluginNotice
{
   static constexpr const char* kError = "error";
   static constexpr const char* kInfo = "info";

   std::string level;                      ///< How bad it is: "error", "warning" or "info".
   std::string text;
   std::optional<std::string> map = {};    ///< The map it is about, or nothing for the whole world.
};

/// It shows nothing itself; on_change tells that there is a newer answer.
class PluginChecks : public Panel
{
public:
   /// @param plugins  the open game's plugins, which must outlive this
   explicit PluginChecks(OpenPlugins& plugins);

   Node view() override;

   /// What is wrong on a map, or in the whole world; remarks are left out.
   std::vector<PluginNotice> world_notices(const std::filesystem::path& world, const std::string& map);

   /// What is wrong in the bestiary, with the plugin that says so.
   std::vector<PluginNotice> bestiary_notices(const std::filesystem::path& world);

   /// Forgets what was said: the plugins were read again.
   void forget();

private:
   using Notices = std::vector<PluginNotice>;

   /// What the plugins said last, and to what.
   struct Answer
   {
      std::string key = {};   ///< What was asked about, in which state of the documents.
      bool is_asking = false;
      Notices notices = {};
   };

   void ask(Answer& answer, const std::string& about, const std::vector<PluginCall>& calls);
   static Notices read(const PluginAnswer& answer, const std::string& call);

   OpenPlugins& plugins_;
   Answer of_world_;
   Answer of_bestiary_;
};

} // namespace jasper
