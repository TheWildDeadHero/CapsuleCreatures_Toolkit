/// @file
/// The parts of the "world edit" call whose changes name scripts: see world_parts.h.
#include <functional>
#include <map>

#include "text.h"
#include "world_edits/behavior_edits.h"
#include "world_edits/event_check.h"
#include "world_edits/event_edits.h"
#include "world_edits/interaction_edits.h"
#include "world_edits/object_checks.h"
#include "world_edits/object_edits.h"
#include "world_edits/object_words.h"
#include "world_edits/world_scripts.h"
#include "world_parts.h"
#include "worlds/world.h"

namespace jasper::probe
{

namespace
{

EngineFinder engine_of(const json::Object& request)
{
   return [folder = text_of(request, "engine")] { return std::filesystem::path(folder); };
}

/// A child object, or an empty one.
json::Object child_of(const json::Object& request, const char* key)
{
   return request.child(key) != nullptr ? *request.child(key) : json::Object();
}

EventKind kind_of(const std::string& key)
{
   for (EventKind kind : event_edits::kKinds)
   {
      if (event_edits::word(kind) + "s" == key)
      {
         return kind;
      }
   }

   throw DocumentError("unknown kind");
}

} // namespace

void change_ground(json::Object& data, const json::Object& request)
{
   std::string call = text_of(request, "do");
   std::string key = text_of(request, "key");
   int index = number_of(request, "index");
   Lines names = request.texts("names");
   json::Object rule = child_of(request, "rule");

   const std::map<std::string, std::function<void()>> changes = {
      {"add behavior", [&] { behavior_edits::add(data, key); }},
      {"kind", [&] { behavior_edits::set_kind(data, key, text_of(request, "new"), text_of(request, "direction")); }},
      {"walls", [&] { behavior_edits::set_walls(data, key, names); }},
      {"solid", [&] { behavior_edits::set_solid(data, key, index != 0); }},
      {"passable", [&]
       {
          behavior_edits::set_passable(data, key, request.array("names") != nullptr ? std::optional(names)
                                                                                    : std::nullopt);
       }},
      {"add rule", [&]
       {
          bool has_place = !request.get("index").is_null();
          interaction_edits::add(data, rule, has_place ? std::optional(index) : std::nullopt);
       }},
      {"set rule", [&] { interaction_edits::set(data, index, rule); }},
      {"remove rule", [&] { interaction_edits::remove(data, index); }},
      {"move rule", [&] { interaction_edits::move(data, index, number_of(request, "delta")); }},
   };

   auto change = changes.find(call);

   if (change == changes.end())
   {
      refuse_unknown();
   }

   change->second();
}

State ground_state(World& world, const json::Object& request)
{
   State state;

   for (const behavior_edits::Row& row : behavior_edits::rows(world.file().data()))
   {
      state.shown.push_back(message(row.name, " ", flag_word(row.is_solid), " ",
                                    row.passable ? join(*row.passable, ",") : "every", " ", row.kind, " ",
                                    row.direction.value_or("-"), " ", join(row.walls, ",")));
   }

   WorldScripts scripts(world, engine_of(request));
   state.problems = interaction_edits::problems(world.file().data(), scripts.names());
   return state;
}

void change_events(World& world, const json::Object& request)
{
   std::string call = text_of(request, "do");
   std::string map_name = text_of(request, "map");
   std::string root = text_of(request, "root");
   int index = number_of(request, "index");
   Cell cell = {number_of(request, "x"), number_of(request, "y")};
   json::Object fields = child_of(request, "fields");
   Document& map = world.map(map_name);
   EventKind kind = kind_of(text_of(request, "kind"));

   using Change = std::function<void(json::Object&)>;
   const std::map<std::string, Change> map_changes = {
      {"add", [&](json::Object& data) { event_edits::add(data, kind, cell, fields); }},
      {"set", [&](json::Object& data) { event_edits::set(data, kind, index, fields); }},
      {"move", [&](json::Object& data) { event_edits::move(data, kind, index, cell); }},
      {"remove", [&](json::Object&) { event_edits::remove(world, map_name, kind, index); }},
      {"area", [&](json::Object& data)
       {
          event_edits::set_area(data, map_name, request.text("root") != nullptr ? std::optional(root) : std::nullopt);
       }},
      {"unpainted", [&](json::Object& data) { event_edits::set_unpainted(data, index != 0); }},
   };

   if (auto change = map_changes.find(call); change != map_changes.end())
   {
      map.edit("change", [&] { change->second(map.edit_data()); });
   }
   else if (call == "add hook")
   {
      world.file().edit("change", [&] { event_edits::add_hook(world.file().edit_data(), root, index); });
   }
   else if (call == "remove hook")
   {
      world.file().edit("change", [&] { event_edits::remove_hook(world.file().edit_data(), root); });
   }
   else
   {
      refuse_unknown();
   }
}

State events_state(World& world, const json::Object& request)
{
   State state;

   for (const std::string& name : world.map_names())
   {
      for (const event_edits::Row& row : event_edits::rows(world.map(name).data()))
      {
         state.shown.push_back(event_edits::describe(row.kind, row.event));
      }
   }

   WorldScripts scripts(world, engine_of(request));
   EventCheck check(world, scripts);
   state.problems = event_edits::problems(world, check.error(), scripts.names().waiting, world.map_names());
   return state;
}

void change_objects(json::Object& map, const json::Object& request)
{
   namespace edits = object_edits;
   std::string name = text_of(request, "name");
   int index = number_of(request, "index");
   int page = number_of(request, "page");
   edits::Page target = request.get("page").is_null() ? std::nullopt : std::optional(page);
   Cell cell = {number_of(request, "x"), number_of(request, "y")};
   json::Object fields = child_of(request, "fields");
   json::Object when = child_of(request, "when");

   auto flag_of = [&](const char* key)
   {
      const bool* flag = request.get(key).flag();
      return flag != nullptr ? std::optional(*flag) : std::nullopt;
   };

   auto set_route = [&]
   {
      const std::string* text = request.text("text");
      edits::Route route = {object_checks::steps(text != nullptr ? *text : ""), flag_of("repeat"), flag_of("skip")};
      edits::set_route(map, index, target, text != nullptr ? std::optional(route) : std::nullopt);
   };

   auto set_view = [&]
   {
      const json::Array* sides = request.array("value");
      std::vector<int64_t> view;

      for (size_t i = 0; sides != nullptr && i < sides->size(); i++)
      {
         view.push_back((*sides)[i].integer() != nullptr ? *(*sides)[i].integer() : -1);
      }

      edits::set_view(map, sides != nullptr ? std::optional(view) : std::nullopt);
   };

   const std::map<std::string, std::function<void()>> changes = {
      {"add", [&]
       {
          edits::add(map, cell, request.text("name") != nullptr ? std::optional(name) : std::nullopt, fields);
       }},
      {"set", [&] { edits::set(map, index, fields); }},
      {"rename", [&] { edits::rename(map, index, name); }},
      {"move", [&] { edits::move(map, index, cell); }},
      {"remove", [&] { edits::remove(map, index); }},
      {"route", set_route},
      {"option", [&] { edits::set_option(map, index, target, name, flag_of("value")); }},
      {"add page", [&] { edits::add_page(map, index, when, fields); }},
      {"set page", [&]
       {
          edits::set_page(map, index, page, request.child("when") != nullptr ? std::optional(when) : std::nullopt,
                          fields);
       }},
      {"move page", [&] { edits::move_page(map, index, page, cell.x); }},
      {"remove page", [&] { edits::remove_page(map, index, page); }},
      {"view", set_view},
      {"stacked", [&] { edits::set_stacked(map, request.get("value") == json::Value(true)); }},
   };

   auto change = changes.find(text_of(request, "do"));

   if (change == changes.end())
   {
      refuse_unknown();
   }

   change->second();
}

State objects_state(World& world, const json::Object& request)
{
   State state;

   for (const std::string& name : world.map_names())
   {
      for (const object_edits::Row& row : object_edits::rows(world.map(name).data()))
      {
         state.shown.push_back(object_words::describe(row.object));
         json::Array pages = object_edits::pages(row.object);

         for (const json::Object* page : pages.objects())
         {
            state.shown.push_back(object_words::describe_page(*page));
         }

         for (Cell cell : object_edits::sight_cells(row.object))
         {
            state.shown.push_back(message(cell.x, ",", cell.y));
         }
      }
   }

   WorldScripts scripts(world, engine_of(request));
   EventCheck check(world, scripts);
   state.problems = object_words::problems(world, check.error(), object_words::sprites(world), world.map_names());
   return state;
}

} // namespace jasper::probe
