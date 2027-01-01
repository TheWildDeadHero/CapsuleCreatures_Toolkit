/// @file
/// Checks every map's events and objects with the compilers' rules, again only after a change.
#pragma once

#include <map>
#include <optional>
#include <string>

#include "json/value.h"
#include "world_edits/world_scripts.h"

namespace jasper
{

class EventCheck
{
public:
   /// @param world    the open world; it and the scripts must outlive this
   EventCheck(World& world, WorldScripts& scripts);

   /// What the build refuses, or nothing.
   const std::optional<std::string>& error();

private:
   /// The parts of a map the compilers read, with the revision they were taken at: a large map's tile layers need no
   /// copy.
   struct View
   {
      int revision;
      json::Object map;
   };

   /// What the last check read: it holds while this stays.
   std::string state();
   void compile(const WorldScripts::Names& names);
   const json::Object& view(const std::string& name);

   World& world_;
   WorldScripts& scripts_;
   std::string checked_;
   std::optional<std::string> problem_;
   std::map<std::string, View> views_;
};

} // namespace jasper
