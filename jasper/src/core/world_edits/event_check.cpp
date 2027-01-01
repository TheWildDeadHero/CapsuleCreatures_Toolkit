/// @file
/// See event_check.h.
#include "world_edits/event_check.h"

#include <array>

#include "compilers/manifests.h"
#include "compilers/world_events.h"
#include "errors.h"
#include "text.h"
#include "world_edits/event_edits.h"
#include "worlds/world.h"

namespace jasper
{

namespace
{

/// The keys of a map the event and object compilers read, besides its cells.
constexpr std::array kKeys = {
   "schema", "id", "events", "objects", "area", "object_view", "stacked_objects", event_edits::kUnpainted,
};

constexpr const char* kChunks = "chunks";

} // namespace

EventCheck::EventCheck(World& world, WorldScripts& scripts)
   : world_(world),
     scripts_(scripts)
{
}

const json::Object& EventCheck::view(const std::string& name)
{
   Document& map = world_.map(name);
   auto known = views_.find(name);

   if (known != views_.end() && known->second.revision == map.revision())
   {
      return known->second.map;
   }

   json::Object view;

   for (const char* key : kKeys)
   {
      if (const json::Value* value = map.data().find(key))
      {
         view.set(key, manifests::strip(*value));
      }
   }

   json::Array chunks;

   for (const json::Object* chunk : map.data().objects(kChunks))
   {
      json::Object part;

      for (const char* key : {"at", "cells"})
      {
         if (const json::Value* value = chunk->find(key))
         {
            part.set(key, *value);
         }
      }

      chunks.add(std::move(part));
   }

   view.set(kChunks, std::move(chunks));
   return views_.insert_or_assign(name, View{map.revision(), std::move(view)}).first->second.map;
}

std::string EventCheck::state()
{
   std::string state = message(world_.file().revision(), "|", scripts_.reading(), "|");

   for (const std::string& name : world_.map_names())
   {
      state += world_.map_problem(name) ? "-," : message(world_.map(name).revision(), ",");
   }

   return state;
}

void EventCheck::compile(const WorldScripts::Names& names)
{
   if (names.file && names.problem)
   {
      std::string compile = names.error ? message(names.file->filename().string(), " does not compile (", *names.error,
                                                  "); fix the scripts first")
                                        : *names.problem;
      throw ManifestError("world scripts: " + compile);
   }

   json::Value world = manifests::strip(world_.file().data());
   NamedMaps maps;

   for (const std::string& name : world_.map_names())
   {
      maps.emplace_back(name, view(name));
   }

   WorldEvents::compile(*world.object(), maps, names.checked());
}

const std::optional<std::string>& EventCheck::error()
{
   const WorldScripts::Names& names = scripts_.names();
   std::string now = state();

   if (now != checked_)
   {
      checked_ = std::move(now);
      problem_.reset();

      try
      {
         compile(names);
      }
      catch (const StudioError& e)
      {
         problem_ = e.what();
      }
   }

   return problem_;
}

} // namespace jasper
