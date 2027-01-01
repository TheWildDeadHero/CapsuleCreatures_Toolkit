/// @file
/// The calls about events, objects and the worlds tree.
#include "calls.h"
#include "compilers/display_names.h"
#include "compilers/world_events.h"
#include "compilers/world_rules.h"
#include "compilers/world_tree.h"
#include "shapes.h"

namespace jasper::probe
{

namespace
{

WorldNames::Numbers read_numbers(const json::Object& given)
{
   WorldNames::Numbers numbers;

   for (const auto& [name, id] : given)
   {
      numbers[name] = static_cast<int>(*id.integer());
   }

   return numbers;
}

NamedMaps read_maps(const json::Object& request)
{
   NamedMaps maps;

   for (const auto& [name, map] : child(request, "maps"))
   {
      maps.emplace_back(name, map.object() != nullptr ? *map.object() : json::Object());
   }

   return maps;
}

json::Value shown(const EventRecord& event)
{
   return json::Array{event.local, static_cast<int>(event.kind), event.elevation, event.direction, event.target,
                      event.condition, event.value};
}

json::Value shown(const WarpTarget& warp)
{
   return json::Array{warp.map, warp.cell.x, warp.cell.y, warp.transition, warp.number, warp.origin.x, warp.origin.y};
}

void add_movement(json::Array& to, const ObjectMovement& movement)
{
   for (int number : {movement.movement, movement.range, movement.route, movement.argument, movement.flags})
   {
      to.add(number);
   }
}

json::Value shown(const ObjectRecord& object)
{
   json::Array made = {int64_t{object.sprite}, object.cell.x, object.cell.y, object.elevation, object.facing};
   add_movement(made, object.movement);

   for (int number : {object.motion, object.options, object.trigger, object.script, object.flag, object.kind,
                      object.sight, object.until, object.is_pair ? 1 : 0, object.self_base, object.first_page,
                      object.page_count})
   {
      made.add(number);
   }

   return made;
}

json::Value shown(const ObjectPage& page)
{
   json::Array made = {page.flag, page.variable, page.value, page.needs_equal ? 1 : 0, page.self_mask, page.fields,
                       int64_t{page.sprite}, page.script};
   add_movement(made, page.movement);

   for (int number : {page.facing, page.trigger, page.motion, page.options})
   {
      made.add(number);
   }

   return made;
}

/// A rule's value and what gave it. Fade rules are shown as the engine reads them.
json::Value shown(const RuleValue& found, const json::Object& world)
{
   if (found.rule->combine != RuleCombine::Fades)
   {
      return json::Array{found.value, found.source};
   }

   json::Array fades = rows(world_rules::read_fades(found.value, world_rules::map_kinds(world), "rule"),
                            [](const FadeRule& rule)
   {
      return json::Array{rule.from, rule.to, rule.is_white_out, rule.is_white_in, rule.text};
   });
   return json::Array{fades, found.source};
}

} // namespace

WorldNames read_names(const json::Object& request)
{
   WorldNames names;
   const json::Object* given = request.child("names");

   if (given == nullptr)
   {
      return names;
   }

   names.scripts = read_numbers(child(*given, "scripts"));
   names.flags = read_numbers(child(*given, "flags"));
   names.source = given->text_or("source", "");

   for (const std::string& script : given->texts("self_scripts"))
   {
      names.self_scripts.insert(script);
   }

   for (const std::string& script : given->texts("waiting"))
   {
      names.waiting.insert(script);
   }

   for (const auto& [name, value] : child(*given, "variables"))
   {
      constexpr size_t kHighest = 2;
      const json::Array& numbers = *value.array();
      names.variables[name] = {static_cast<int>(*numbers[0].integer()), *numbers[1].integer(),
                               *numbers[kHighest].integer()};
   }

   return names;
}

json::Value compile_events(const json::Object& request)
{
   NamedMaps maps = read_maps(request);
   WorldEvents compiled = WorldEvents::compile(child(request, "world"), maps, read_names(request));
   auto show = [](const auto& record) { return shown(record); };
   json::Object answer;

   for (const auto& [name, map] : maps)
   {
      const MapEvents& events = compiled.events.at(name);
      const MapObjects& objects = compiled.objects.maps.at(name);
      auto range = [](const auto& entry) { return json::Array{entry.first, entry.second.first, entry.second.count}; };
      answer.set(name, json::Array{events.area, rows(events.events, show), rows(events.warps, show),
                                   rows(events.ranges, range), rows(objects.objects, show), rows(objects.pages, show),
                                   rows(objects.routes, [](const auto& route) { return row(route); })});
   }

   json::Array hooks = rows(compiled.hooks, [](const StepHook& hook)
   {
      return json::Array{hook.name, hook.period, hook.phase};
   });
   return json::Array{answer, hooks, compiled.objects.self_bits};
}

json::Value read_tree(const json::Object& request)
{
   const json::Object& world = child(request, "world");
   NamedMaps maps = read_maps(request);
   display_names::duplicates_allowed(world);
   std::shared_ptr<const WorldTree> tree = WorldTree::read(world, child(request, "maps").keys());

   if (!tree)
   {
      return nullptr;
   }

   json::Object resolved;
   json::Object sources;

   for (const auto& [name, map] : maps)
   {
      resolved.set(name, tree->resolved_map(name, map, "/w/maps/" + name, "/w/data/world.json"));
   }

   for (const auto& [name, map] : maps)
   {
      json::Object rules;

      for (const RuleValue& found : tree->rules_of(name, map))
      {
         if (!found.source.empty())
         {
            rules.set(found.rule->key, shown(found, world));
         }
      }

      sources.set(name, rules);
   }

   return json::Array{resolved, sources};
}

} // namespace jasper::probe
