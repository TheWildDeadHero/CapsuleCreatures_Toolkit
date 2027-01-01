/// @file
/// The calls about a world's own sections. Requests hold the files they need, by path.
#include <map>
#include <memory>

#include "calls.h"
#include "compilers/encounter_compiler.h"
#include "compilers/location_compiler.h"
#include "compilers/movement_rules.h"
#include "compilers/plots.h"
#include "compilers/world_bindings.h"
#include "compilers/world_clock.h"
#include "compilers/world_places.h"
#include "sequences/sequence_compiler.h"
#include "shapes.h"

namespace jasper::probe
{

namespace
{

constexpr const char* kWorldPath = "/w/data/world.json";

ManifestSources read_sources(const json::Object& request)
{
   ManifestSources sources;

   for (const auto& [path, file] : child(request, "files"))
   {
      sources.documents[path] = file;
   }

   return sources;
}

std::vector<std::string> names_of(const auto& things)
{
   std::vector<std::string> names;

   for (const auto& thing : things)
   {
      names.push_back(thing.name);
   }

   return names;
}

/// The value of something a world may not have.
template <typename Thing, typename Show>
json::Value shown_or_null(const std::optional<Thing>& thing, const Show& show)
{
   return thing ? json::Value(show(*thing)) : json::Value();
}

// -- sections ---------------------------------------------------------------------------------------------------------

json::Value vehicles(const json::Object&, const json::Object& world)
{
   return rows(VehicleClass::read(world), [](const VehicleClass& v)
   {
      json::Value passable = v.passable ? json::Value(json::Array::of(*v.passable)) : json::Value();
      return json::Array{v.name, v.walk, v.run, v.can_run, v.first_animation, passable, v.dismounts, v.turn_frames,
                         v.bumps, v.keeps_moving};
   });
}

json::Value behaviors(const json::Object&, const json::Object& world)
{
   return rows(Behavior::read(world, VehicleClass::read(world)), [](const Behavior& b)
   {
      return json::Array{b.classes, b.kind, b.direction, b.name, b.walls};
   });
}

json::Value elevations(const json::Object&, const json::Object& world)
{
   return rows(Elevation::read(world), [](const Elevation& e)
   {
      return json::Array{e.meets, e.keeps ? 1 : 0, e.priority, e.name};
   });
}

json::Value clock(const json::Object&, const json::Object& world)
{
   return shown_or_null(WorldClock::read(world), [](const WorldClock& c)
   {
      return json::Array{row(c.periods), c.start_hour, c.start_weekday, c.cooldown, c.max_wait,
                         json::Array::of(c.seasons), c.mode, c.length_days};
   });
}

json::Value start(const json::Object& request, const json::Object& world)
{
   WorldStart start = WorldStart::read(world, request.texts("map_names"));
   return json::Array{start.map, start.cell.x, start.cell.y, start.facing};
}

json::Value map_groups(const json::Object& request, const json::Object& world)
{
   check_map_groups(world, request.texts("map_names"));
   return nullptr;
}

json::Value flight_points(const json::Object& request, const json::Object& world)
{
   return rows(FlightPoint::read(world, request.texts("map_names")), [](const FlightPoint& p)
   {
      return json::Array{p.name, p.label, p.map, p.cell.x, p.cell.y, p.facing};
   });
}

json::Value draw_order(const json::Object&, const json::Object& world)
{
   return shown_or_null(DrawOrder::read(world), [](const DrawOrder& order)
   {
      json::Array made = row(order.base);

      for (int number : {order.bias, order.mask, order.row_shift, order.rows, order.row_step, order.add})
      {
         made.add(number);
      }

      return made;
   });
}

json::Value interactions(const json::Object& request, const json::Object& world)
{
   std::vector<VehicleClass> classes = VehicleClass::read(world);
   std::vector<std::string> behaviors = names_of(Behavior::read(world, classes));
   std::vector<Interaction> rules = Interaction::read(world, behaviors, names_of(classes), read_names(request));
   return rows(rules, [](const Interaction& r)
   {
      constexpr int kAfterActions = 2;
      int options = (r.is_same_level ? 1 : 0) | (r.is_after_actions ? kAfterActions : 0);
      return json::Array{r.script, r.flag, r.behavior, r.facing, r.vehicle, options};
   });
}

json::Value spotters(const json::Object& request, const json::Object& world)
{
   return shown_or_null(SpotterRule::read(world, read_names(request)), [](const SpotterRule& rule)
   {
      return json::Array{rule.script, rule.positions, rule.order};
   });
}

json::Value doors(const json::Object& request, const json::Object& world)
{
   std::vector<DoorRule> rules = DoorRule::read(world);
   json::Object made;

   for (const auto& [name, dictionary] : child(request, "maps"))
   {
      made.set(name, rows(DoorBinding::of_map(name, dictionary.array()->texts(), rules), [](const DoorBinding& door)
      {
         return json::Array{int64_t{door.key}, door.metatile.value_or(-1)};
      }));
   }

   return made;
}

json::Value plots(const json::Object& request, const json::Object& world)
{
   Plots::Known known;
   known.maps = request.texts("map_names");

   for (const auto& [name, objects] : child(request, "objects"))
   {
      known.objects[name] = objects.array()->texts();
   }

   known.items = [&]() -> std::optional<std::vector<std::string>>
   {
      return request.get("items").is_null() ? std::nullopt : std::optional(request.texts("items"));
   };

   return shown_or_null(Plots::read(world, known), [](const Plots& made)
   {
      json::Array kinds = rows(made.kinds, [](const Plots::Kind& k)
      {
         return json::Array{k.stages, k.needs_water ? 1 : 0, k.ripe_hours, k.regrow, k.replants ? 1 : 0,
                            int64_t{k.sprite}};
      });
      json::Array crops = rows(made.crops, [](const Plots::Crop& c)
      {
         return json::Array{c.item, c.kind, c.stage_hours, c.least, c.most, int64_t{c.sprite}};
      });
      json::Array places = rows(made.places, [](const Plots::Place& p)
      {
         return json::Array{p.map, p.object, p.kind, p.start};
      });
      json::Array names = rows(made.places, [](const Plots::Place& p) { return p.name; });
      json::Array ids = rows(made.crops, [](const Plots::Crop& c) { return c.id; });
      return json::Array{made.storage == 0, kinds, crops, places, names, ids};
   });
}

} // namespace

json::Value compile_section(const json::Object& request)
{
   using Read = json::Value (*)(const json::Object&, const json::Object&);
   static const std::map<std::string, Read> kSections = {
      {"vehicles", vehicles},   {"behaviors", behaviors},         {"elevations", elevations},
      {"clock", clock},         {"start", start},                 {"map_groups", map_groups},
      {"doors", doors},         {"flight_points", flight_points}, {"draw_order", draw_order},
      {"spotters", spotters},   {"interactions", interactions},   {"plots", plots},
   };
   return kSections.at(request.text_or("section", ""))(request, child(request, "world"));
}

json::Value compile_sequence(const json::Object& request)
{
   CodePage page(child(request, "page"), "page");
   SequenceCompiler made(request.get("sequence"), &page);
   json::Array commands = rows(made.commands(), [](const SequenceCommand& c)
   {
      return json::Array{static_cast<int>(c.operation), c.a, c.b, c.c};
   });
   json::Array stages = rows(made.stages(), [](const SequenceStage& s)
   {
      json::Array shown = {s.first_track, s.track_count, s.flags, s.skip, s.timeout};

      for (int target : s.targets)
      {
         shown.add(target);
      }

      for (int number : {s.first_combo, s.combo_count, s.fast_keys, s.fast_speed, s.fast_condition})
      {
         shown.add(number);
      }

      return shown;
   });
   json::Array combos = rows(made.combos(), [](const SequenceCombo& c)
   {
      return json::Array{c.held, c.pressed, c.target, c.condition};
   });
   return json::Array{commands, row(made.tracks()), stages, combos, made.start(), json::Array::of(made.warnings())};
}

json::Value compile_locations(const json::Object& request)
{
   LocationCompiler::Maps maps;

   for (const auto& [name, map] : child(request, "maps"))
   {
      maps.emplace_back(name, map.object() != nullptr ? *map.object() : json::Object());
   }

   auto page = std::make_shared<const CodePage>(child(request, "page"), "page");
   std::optional<FieldText> field;

   if (const json::Object* widths = request.child("field"))
   {
      field = FieldText{page, text_format::field_placeholders(widths->keys()), {}};

      for (const auto& [name, width] : *widths)
      {
         field->widths[name] = static_cast<int>(*width.integer());
      }
   }

   ManifestSources sources = read_sources(request);
   LocationCompiler made(child(request, "world"), maps, {request.text_or("folder", ""), request.texts("conditions"),
                                                         *page, field ? &*field : nullptr, sources});
   json::Array styles = rows(made.styles(), [](const BannerStyle& style)
   {
      json::Array pixels;

      for (const Tile& tile : style.tiles.value_or(std::vector<Tile>()))
      {
         for (uint8_t pixel : tile.pixels)
         {
            pixels.add(int{pixel});
         }
      }

      return json::Array{style.name, pixels, row(style.palette), style.frames, style.slide};
   });
   json::Array locations = rows(made.locations(), [](const Location& place)
   {
      return json::Array{place.name, row(place.codes), place.banner, place.is_first_visit_only ? 1 : 0,
                         place.first_preview, place.preview_count};
   });
   json::Object location_of;

   for (const auto& [map, location] : made.location_of())
   {
      location_of.set(map, location);
   }

   return json::Array{styles, locations, row(made.previews()), location_of, made.transition()};
}

json::Value compile_encounters(const json::Object& request)
{
   using namespace encounter_compiler;
   std::vector<MapFile> maps;

   for (const auto& [name, path] : child(request, "maps"))
   {
      maps.emplace_back(name, *path.text());
   }

   Encounters found = compile(child(request, "world"), kWorldPath, request.texts("classes"), maps,
                              read_sources(request));
   json::Array methods = rows(found.methods, [](const Method& m)
   {
      return json::Array{m.name, m.trigger, m.vehicles};
   });
   json::Array tables = rows(found.tables, [](const Table& table)
   {
      json::Array entries = rows(table.entries, [](const Entry& e)
      {
         json::Array modifiers = rows(e.modifiers, [](const Modifier& m)
         {
            return json::Array{m.condition, m.factor};
         });
         return json::Array{e.species, e.lowest, e.highest, e.weight, int64_t{e.needs}, int64_t{e.excludes},
                            modifiers};
      });
      return json::Array{table.rate.n, table.rate.m, entries};
   });
   json::Object uses;

   for (const auto& [map, listed] : found.uses)
   {
      uses.set(map, rows(listed, [](const Use& use) { return json::Array{use.slot, use.method, use.table}; }));
   }

   return json::Array{methods, json::Array::of(found.conditions), tables, uses, json::Array::of(found.species),
                      json::Array::of(found.shared)};
}

} // namespace jasper::probe
