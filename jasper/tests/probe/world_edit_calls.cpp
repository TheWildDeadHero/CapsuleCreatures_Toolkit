/// @file
/// Changes of a world and its maps, for compare_world_edits.py. A call answers with the world's manifest, its maps,
/// what the lists of the changed part show, and the problems found.
#include <functional>
#include <map>

#include "calls.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "text.h"
#include "world_edits/behavior_edits.h"
#include "world_edits/door_edits.h"
#include "world_edits/draw_order_edits.h"
#include "world_edits/field_edits.h"
#include "world_edits/level_edits.h"
#include "world_edits/location_edits.h"
#include "world_edits/mode_edits.h"
#include "worlds/direction.h"
#include "world_parts.h"
#include "worlds/world.h"

namespace jasper::probe
{

namespace
{

// -- levels and movement modes ----------------------------------------------------------------------------------------

void change_rules(json::Object& data, const json::Object& request)
{
   std::string call = text_of(request, "do");
   std::string key = text_of(request, "key");
   std::string text = text_of(request, "new");
   int index = number_of(request, "index");

   if (call == "level")
   {
      level_edits::set(data, index, key, request.get("value"));
   }
   else if (call == "meets")
   {
      level_edits::set(data, index, "meets", level_edits::typed_meets(text));
   }
   else if (call == "rename level")
   {
      level_edits::rename(data, index, text);
   }
   else if (call == "default levels")
   {
      data.remove(level_edits::kKey);
   }
   else if (call == "add mode")
   {
      mode_edits::add(data, text);
   }
   else if (call == "rename mode")
   {
      mode_edits::rename(data, key, text);
   }
   else if (call == "remove mode")
   {
      mode_edits::remove(data, key);
   }
   else if (call == "move mode")
   {
      mode_edits::move(data, key, index);
   }
   else if (call == "mode")
   {
      mode_edits::set(data, key, text, request.get("value"));
   }
   else
   {
      refuse_unknown();
   }
}

State rules_state(const json::Object& data)
{
   State state;

   for (const level_edits::Row& level : level_edits::rows(data))
   {
      Lines met;

      for (int other : level.met)
      {
         met.push_back(std::to_string(other));
      }

      std::string meets = level.meets.text() != nullptr ? *level.meets.text() : json::repr(level.meets);
      state.shown.push_back(message(level.name, " ", meets, " [", join(met, ", "), "] ", level.on_arrive, " ",
                                    level.priority));
   }

   for (const mode_edits::Row& mode : mode_edits::rows(data))
   {
      std::string passable = mode.passable ? to_text(mode.passable->size()) : "every";
      state.shown.push_back(message(mode.name, " ", mode.walk, " ", mode.run, " ", flag_word(mode.can_run), " ",
                                    mode.first_animation, " ", passable, " ", join(mode.enters, ","), " ",
                                    flag_word(mode.dismounts), " ", mode.turn_frames, " ", flag_word(mode.bumps), " ",
                                    flag_word(mode.keeps_moving)));
   }

   if (std::optional<std::string> problem = level_edits::problem(data))
   {
      state.problems.push_back(*problem);
   }

   return state;
}

// -- doors and draw order ---------------------------------------------------------------------------------------------

void change_doors(json::Object& data, const json::Object& request)
{
   std::string call = text_of(request, "do");
   int index = number_of(request, "index");

   if (call == "bind")
   {
      door_edits::add(data, request.texts("names"));
   }
   else if (call == "rebind")
   {
      door_edits::set(data, index, request.texts("names"));
   }
   else if (call == "unbind")
   {
      door_edits::remove(data, index);
   }
   else if (call == "order")
   {
      draw_order_edits::set(data, text_of(request, "key"), request.get("value"));
   }
   else if (call == "base")
   {
      draw_order_edits::set_base(data, index, request.integer("value", 0));
   }
   else
   {
      refuse_unknown();
   }
}

State doors_state(const World& world, const json::Object& request)
{
   std::vector<draw_order_edits::Sprite> sprites;

   for (const json::Object* sprite : request.objects("sprites"))
   {
      sprites.push_back({text_of(*sprite, "name"), number_of(*sprite, "bottom"), number_of(*sprite, "elevation")});
   }

   State state = {door_edits::door_keys(world), {}};

   for (const draw_order_edits::Sprite& sprite : draw_order_edits::order(world.file().data(), std::move(sprites)))
   {
      state.shown.push_back(message(sprite.name, " ", sprite.key()));
   }

   return state;
}

// -- field ------------------------------------------------------------------------------------------------------------

/// Changes a map's own field rules.
void change_map_field(World& world, const json::Object& request)
{
   std::string call = text_of(request, "do");
   const json::Object& data = world.file().data();
   Document& map = world.map(text_of(request, "map"));
   int64_t value = request.integer("value", 0);

   map.edit("change", [&]
   {
      json::Object& level = map.edit_data();

      if (call == "darkness")
      {
         field_edits::set_darkness(level, data, value);
      }
      else if (call == "tags")
      {
         field_edits::set_tags(level, data, request.texts("names"));
      }
      else if (call == "escape")
      {
         field_edits::set_escape_point(level, data, value != 0);
      }
      else
      {
         field_edits::set_kind(level, data, text_of(request, "new"));
      }
   });
}

void change_field(World& world, const json::Object& request)
{
   std::string call = text_of(request, "do");
   std::string key = text_of(request, "key");
   std::string name = text_of(request, "name");
   std::string text = text_of(request, "new");
   int index = number_of(request, "index");
   int value = number_of(request, "value");

   if (call == "darkness" || call == "tags" || call == "escape" || call == "map kind")
   {
      change_map_field(world, request);
      return;
   }

   if (call == "rename")
   {
      field_edits::rename(world, key, name, text);
      return;
   }

   world.file().edit("change", [&]
   {
      json::Object& data = world.file().edit_data();

      if (call == "add name")
      {
         field_edits::add(data, key, name);
      }
      else if (call == "remove name")
      {
         field_edits::remove(world, key, name);
      }
      else if (call == "add level")
      {
         field_edits::add_level(data, {index, value});
      }
      else if (call == "set level")
      {
         field_edits::set_level(data, index, key, value);
      }
      else if (call == "remove level")
      {
         field_edits::remove_level(world);
      }
      else if (call == "add fade")
      {
         field_edits::add_fade(data);
      }
      else if (call == "set fade")
      {
         field_edits::set_fade(data, index, key, text);
      }
      else if (call == "remove fade")
      {
         field_edits::remove_fade(data, index);
      }
      else if (call == "move fade")
      {
         field_edits::move_fade(data, index, value);
      }
      else if (call == "add flight")
      {
         field_edits::add_flight(data, name, text_of(request, "map"), Cell{index, value});
      }
      else if (call == "set flight")
      {
         field_edits::set_flight(data, name, key, request.get("value"));
      }
      else if (call == "remove flight")
      {
         field_edits::remove_flight(data, name);
      }
      else
      {
         refuse_unknown();
      }
   });
}

std::string listed(const Lines& names)
{
   return names.empty() ? "none" : join(names, ", ");
}

/// A map's own field rules, or nothing when it has none.
std::optional<std::string> map_line(World& world, const std::string& name)
{
   const json::Object& map = world.map(name).data();
   int64_t darkness = field_edits::darkness(map);
   Lines tags = field_edits::tags(map);
   std::string kind = field_edits::kind(map);
   bool is_escape = field_edits::is_escape_point(map);

   if (darkness == 0 && tags.empty() && kind.empty() && !is_escape)
   {
      return std::nullopt;
   }

   return message("map ", name, ": darkness ", darkness, ", tags ", listed(tags), is_escape ? ", escape point" : "",
                  kind.empty() ? "" : ", kind " + kind);
}

/// What the Field tab shows once the change was saved, with the field actions that followed.
State field_state(World& world)
{
   Lines followed = world.save_all();
   const json::Object& data = world.file().data();
   Lines levels;

   for (const DarknessLevel& level : field_edits::levels(data))
   {
      levels.push_back(message(levels.size() + 1, ": lit ", level.lit, " brightness ", level.brightness));
   }

   State state = {{message("object kinds: ", listed(field_edits::names(data, field_edits::kObjectKinds))),
                   message("map tags: ", listed(field_edits::names(data, field_edits::kMapTags))),
                   message("darkness levels", data.contains(field_edits::kLevels) ? "" : " (defaults)", ": ",
                           listed(levels)),
                   message("map kinds: ", listed(field_edits::names(data, field_edits::kMapKinds)))}, {}};

   std::vector<const json::Object*> fades = field_edits::fades(data);

   for (size_t i = 0; i < fades.size(); i++)
   {
      auto word = [&](const char* key, const char* missing) { return json::words(fades[i]->get(key, missing)); };
      state.shown.push_back(message("fade rule ", i + 1, ": ", word("from", "any"), " -> ", word("to", "any"), ", out ",
                                    word("out", "black"), ", in ", word("in", "black")));
   }

   for (const FlightPoint& point : field_edits::flights(data))
   {
      state.shown.push_back(message("flight point ", point.name, " (", point.label, "): ", point.map, " ",
                                    point.cell.x, ",", point.cell.y, " facing ",
                                    direction::names().at(static_cast<size_t>(point.facing))));
   }

   for (const std::string& name : world.map_names())
   {
      if (std::optional<std::string> line = map_line(world, name))
      {
         state.shown.push_back(*line);
      }
   }

   state.shown.insert(state.shown.end(), followed.begin(), followed.end());

   if (std::optional<std::string> problem = field_edits::problem(data))
   {
      state.problems.push_back(*problem);
   }

   return state;
}

// -- locations --------------------------------------------------------------------------------------------------------

/// A text that may be missing.
std::optional<std::string> optional_text(const json::Object& request, const char* key)
{
   const std::string* text = request.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

void change_locations(World& world, const json::Object& request)
{
   namespace edits = location_edits;
   std::string call = text_of(request, "do");
   std::string key = text_of(request, "key");
   std::string text = text_of(request, "new");
   std::optional<std::string> choice = optional_text(request, "new");
   int index = number_of(request, "index");
   json::Object fields = request.child("fields") != nullptr ? *request.child("fields") : json::Object();
   Lines when = request.texts("when");

   using Change = std::function<void(json::Object&)>;
   const std::map<std::string, Change> changes = {
      {"transition", [&](json::Object& data) { edits::set_transition(data, choice); }},
      {"add style", [&](json::Object& data) { edits::add_style(data, key, fields); }},
      {"set style", [&](json::Object& data) { edits::set_style(data, key, fields); }},
      {"rename style", [&](json::Object& data) { edits::rename_style(data, key, text); }},
      {"remove style", [&](json::Object& data) { edits::remove_style(data, key); }},
      {"add", [&](json::Object& data) { edits::add(data, key, text_of(request, "name"), choice); }},
      {"set name", [&](json::Object& data) { edits::set_name(data, key, text); }},
      {"set banner", [&](json::Object& data) { edits::set_banner(data, key, choice); }},
      {"preview", [&](json::Object& data) { edits::set_preview(data, key, choice); }},
      {"add sequence", [&](json::Object& data) { edits::add_sequence(data, key, text, when); }},
      {"set sequence", [&](json::Object& data)
       {
          edits::set_sequence(data, key, index, choice, request.contains("when") ? std::optional(when) : std::nullopt);
       }},
      {"remove sequence", [&](json::Object& data) { edits::remove_sequence(data, key, index); }},
   };

   if (auto found = changes.find(call); found != changes.end())
   {
      world.file().edit("change", [&] { found->second(world.file().edit_data()); });
   }
   else if (call == "rename")
   {
      edits::rename(world, key, text);
   }
   else if (call == "remove")
   {
      edits::remove(world, key);
   }
   else if (call == "map")
   {
      Document& map = world.map(text_of(request, "map"));
      map.edit("change", [&] { edits::set_location(map.edit_data(), world.file().data(), choice); });
   }
   else
   {
      refuse_unknown();
   }
}

State locations_state(World& world, const json::Object& request)
{
   const json::Object& data = world.file().data();
   json::Object locations = location_edits::locations(data);
   State state;

   for (const auto& [key, location] : locations)
   {
      state.shown.push_back(location_edits::describe(location));
   }

   for (const auto& [name, style] : location_edits::styles(data))
   {
      state.shown.push_back(location_edits::describe_style(style));
   }

   for (const std::string& key : locations.keys())
   {
      for (const json::Value& entry : location_edits::sequences(data, key))
      {
         state.shown.push_back(location_edits::describe_sequence(entry));
      }
   }

   state.problems = location_edits::problems(world, [&]
   {
      return engine_folder::default_page(text_of(request, "engine"));
   });
   return state;
}

/// Runs a change of the world's manifest as one undo step.
template <typename Work>
void change_world(World& world, const json::Object& request, Work work)
{
   world.file().edit("change", [&] { work(world.file().edit_data(), request); });
}

/// Runs the change and gives what the part shows after it.
State run(World& world, const json::Object& request)
{
   std::string part = text_of(request, "part");

   if (part == "rules")
   {
      change_world(world, request, change_rules);
      return rules_state(world.file().data());
   }

   if (part == "ground")
   {
      change_world(world, request, change_ground);
      return ground_state(world, request);
   }

   if (part == "events")
   {
      change_events(world, request);
      return events_state(world, request);
   }

   if (part == "objects")
   {
      Document& map = world.map(text_of(request, "map"));
      map.edit("change", [&] { change_objects(map.edit_data(), request); });
      return objects_state(world, request);
   }

   if (part == "doors")
   {
      change_world(world, request, change_doors);
      return doors_state(world, request);
   }

   if (part == "field")
   {
      change_field(world, request);
      return field_state(world);
   }

   if (part == "locations")
   {
      change_locations(world, request);
      return locations_state(world, request);
   }

   if (part == "encounters")
   {
      change_encounters(world, request);
      return encounters_state(world);
   }

   if (part == "regions")
   {
      change_regions(world, request);
      return regions_state(world);
   }

   throw DocumentError("unknown part");
}

} // namespace

json::Value edit_world(const json::Object& request)
{
   World world{std::filesystem::path(text_of(request, "path"))};
   State state = run(world, request);
   json::Array maps;

   for (const std::string& name : world.map_names())
   {
      maps.add(world.map(name).data());
   }

   return json::Array{world.file().data(), maps, json::Array::of(state.shown),
                      json::Array::of(state.problems)};
}

} // namespace jasper::probe
