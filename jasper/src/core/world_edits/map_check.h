/// @file
/// Everything worth telling about a map: what the build refuses or ignores of its events, objects, encounters,
/// location and override sets. It is looked for again only after a change.
#pragma once

#include <string>
#include <vector>

#include "pages/engine_folder.h"
#include "panels/node.h"
#include "world_edits/event_check.h"
#include "world_edits/world_scripts.h"

namespace jasper
{

class World;

class MapCheck
{
public:
   /// @param world  the open world; it, the scripts and the check of the events must outlive this
   MapCheck(World& world, WorldScripts& scripts, EventCheck& events, EngineFinder engine);

   /// The problems of a map, each starting with how bad it is.
   const std::vector<std::string>& problems(const std::string& map);

   /// Problems as labels: the first few, with all of them as the tip.
   static Node view(const std::vector<std::string>& problems);

private:
   std::vector<std::string> find(const std::string& map);
   std::vector<std::string> location_problems(const std::string& map) const;

   World& world_;
   WorldScripts& scripts_;
   EventCheck& events_;
   EngineFinder engine_;
   std::string checked_;
   std::vector<std::string> found_;
};

} // namespace jasper
