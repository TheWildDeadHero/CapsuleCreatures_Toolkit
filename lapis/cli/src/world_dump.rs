//! A compiled world as JSON, to compare it with what the engine's world compiler gives.

use studio_core::compilers::encounter_compiler::{self, WorldEncounters};
use studio_core::compilers::event_compiler::{Event, EventKind, MapEvents};
use studio_core::compilers::location_compiler::{BannerStyle, Location, WorldLocations};
use studio_core::compilers::object_compiler::{MapObject, MapObjects, Motion, ObjectPage};
use studio_core::compilers::world::CompiledWorld;
use studio_core::compilers::world::rules::FadeRule;
use studio_core::compilers::world::tree::Level;
use studio_core::json::Json;

use crate::compiled_dump;

/// The banner style number of a location without one.
const NO_BANNER: usize = 0xFF;

/// A list of values of several kinds.
macro_rules! row {
   ($($value:expr),* $(,)?) => {
      Json::Array(vec![$(Json::from($value)),*])
   };
}

/// Dumps a world.
pub fn of(world: &CompiledWorld) -> Json {
   let maps = world
      .maps
      .iter()
      .map(|(name, map)| (name.clone(), compiled_dump::of(map)));
   let events = &world.events;
   Json::object([
      (
         "vehicles",
         rows(&world.vehicles, |class| {
            row![
               class.name.clone(),
               class.walk,
               class.run,
               class.can_run,
               class.first_animation,
               class.passable.clone().map_or(Json::Null, Json::array),
               class.dismount,
               class.turn_frames,
               class.bumps,
               class.keeps_moving
            ]
         }),
      ),
      (
         "behaviors",
         rows(&world.behaviors, |behavior| {
            row![
               behavior.passable,
               behavior.kind,
               behavior.direction,
               behavior.name.clone(),
               behavior.walls
            ]
         }),
      ),
      (
         "elevations",
         rows(&world.elevations, |level| {
            row![level.meets, level.keeps, level.priority, level.name.clone()]
         }),
      ),
      (
         "darkness",
         rows(&world.darkness, |level| row![level.lit, level.brightness]),
      ),
      ("maps", Json::Object(maps.collect())),
      ("tilesets", Json::array(world.tilesets.keys().cloned())),
      ("start", {
         let start = world.start;
         row![start.map, start.x, start.y, start.facing]
      }),
      (
         "events",
         Json::Object(
            events
               .events
               .iter()
               .map(|(name, events)| (name.clone(), map_events(events)))
               .collect(),
         ),
      ),
      (
         "hooks",
         rows(&events.hooks, |hook| {
            row![hook.name.clone(), hook.period, hook.phase]
         }),
      ),
      (
         "objects",
         Json::Object(
            events
               .objects
               .iter()
               .map(|(name, objects)| (name.clone(), map_objects(objects)))
               .collect(),
         ),
      ),
      ("self_bits", events.self_switches.into()),
      (
         "draw_order",
         world.draw_order.as_ref().map_or(Json::Null, |order| {
            row![
               Json::array(order.base.clone()),
               order.bias,
               order.mask,
               order.row_shift,
               order.rows,
               order.row_step,
               order.add
            ]
         }),
      ),
      (
         "doors",
         Json::Object(
            world
               .doors
               .iter()
               .map(|(name, doors)| {
                  let doors = rows(doors, |door| {
                     row![door.key, door.metatile, door.x, door.y, door.name.clone()]
                  });
                  (name.clone(), doors)
               })
               .collect(),
         ),
      ),
      (
         "interactions",
         rows(&world.interactions, |rule| {
            let flags = i64::from(rule.same_level) | i64::from(rule.after_actions) << 1;
            row![
               rule.script,
               rule.flag,
               rule.behavior,
               rule.facing,
               rule.vehicle,
               flags
            ]
         }),
      ),
      (
         "spotters",
         world.spotters.map_or(Json::Null, |spotters| {
            row![spotters.script, spotters.positions, spotters.order]
         }),
      ),
      (
         "clock",
         world.clock.as_ref().map_or(Json::Null, |clock| {
            row![
               Json::array(clock.periods.clone()),
               clock.start_hour,
               clock.start_weekday,
               clock.cooldown,
               clock.max_wait,
               Json::array(clock.seasons.clone()),
               clock.mode,
               clock.season_days
            ]
         }),
      ),
      ("plots", plots(world)),
      (
         "override_sets",
         rows(&world.override_sets, |set| {
            row![
               set.name.clone(),
               set.map,
               set.persist,
               set.id,
               set.value,
               set.cells.len()
            ]
         }),
      ),
      ("fade_rules", rows(&world.fade_rules, fade)),
      ("tree", tree(world)),
      ("encounters", encounters(&world.encounters)),
      ("locations", locations(&world.locations)),
   ])
}

fn encounters(encounters: &WorldEncounters) -> Json {
   let entry = |entry: &encounter_compiler::Entry| {
      row![
         entry.species,
         entry.lowest,
         entry.highest,
         entry.weight,
         i64::from(entry.required),
         i64::from(entry.excluded),
         rows(&entry.modifiers, |(condition, multiplier)| row![
            *condition,
            *multiplier
         ])
      ]
   };
   let uses = encounters.uses.iter().map(|(map, uses)| {
      let uses = rows(uses, |used| row![used.slot, used.method, used.table]);
      (map.clone(), uses)
   });
   Json::object([
      (
         "methods",
         rows(&encounters.methods, |method| {
            row![method.name.clone(), method.trigger, method.vehicles]
         }),
      ),
      ("conditions", Json::array(encounters.conditions.clone())),
      (
         "tables",
         rows(&encounters.tables, |table| {
            row![table.rate.0, table.rate.1, rows(&table.entries, entry)]
         }),
      ),
      ("uses", Json::Object(uses.collect())),
      ("species", Json::array(encounters.species.clone())),
      ("shared", Json::array(encounters.shared.clone())),
   ])
}

fn locations(locations: &WorldLocations) -> Json {
   let numbers = |numbers: &[u8]| Json::array(numbers.iter().map(|&number| i64::from(number)));
   let style = |style: &BannerStyle| {
      let tile = |tile: &[[u8; 8]; 8]| rows(tile, |row| numbers(row));
      row![
         style.name.clone(),
         style.tiles.as_ref().map_or(Json::Null, |tiles| rows(tiles, tile)),
         Json::array(style.palette.map(i64::from)),
         style.frames,
         style.slide
      ]
   };
   let location = |location: &Location| {
      row![
         location.key.clone(),
         numbers(&location.codes),
         location.banner.unwrap_or(NO_BANNER),
         location.rule,
         location.first,
         location.count
      ]
   };
   let of_maps = locations.of_maps.iter();
   Json::object([
      ("styles", rows(&locations.styles, style)),
      ("locations", rows(&locations.locations, location)),
      (
         "previews",
         rows(&locations.previews, |preview| {
            row![i64::from(preview.conditions), preview.sequence.to_json()]
         }),
      ),
      (
         "of_maps",
         Json::Object(
            of_maps
               .map(|(map, place)| (map.clone(), Json::from(*place)))
               .collect(),
         ),
      ),
      ("transition", Json::from(locations.transition)),
   ])
}

fn rows<T>(values: &[T], row: impl Fn(&T) -> Json) -> Json {
   Json::Array(values.iter().map(row).collect())
}

fn fade(rule: &FadeRule) -> Json {
   row![
      rule.from,
      rule.to,
      rule.white_out,
      rule.white_in,
      rule.text.clone()
   ]
}

fn map_events(map: &MapEvents) -> Json {
   let event = |event: &Event| {
      let kind = match event.kind {
         EventKind::Warp => 0,
         EventKind::Trigger => 1,
         EventKind::Sign => 2,
      };
      row![
         event.local,
         kind,
         event.elevation,
         event.direction,
         event.target,
         event.condition,
         event.value
      ]
   };
   let warp = |warp: &studio_core::compilers::event_compiler::Warp| {
      let (map, x, y) = warp.to;
      row![map, x, y, warp.transition, warp.number, warp.at.x, warp.at.y]
   };
   Json::object([
      ("area", map.area.into()),
      ("events", rows(&map.events, event)),
      ("warps", rows(&map.warps, warp)),
      (
         "ranges",
         rows(&map.ranges, |(chunk, first, count)| row![*chunk, *first, *count]),
      ),
      (
         "doors",
         rows(&map.doors, |door| {
            row![door.at.x, door.at.y, door.key, door.name.clone()]
         }),
      ),
   ])
}

fn motion(motion: &Motion) -> Json {
   row![
      motion.movement,
      motion.range,
      motion.route,
      motion.argument,
      motion.flags
   ]
}

fn map_objects(map: &MapObjects) -> Json {
   let object = |object: &MapObject| {
      row![
         object.name.clone(),
         object.sprite.clone(),
         object.sprite_key,
         object.at.x,
         object.at.y,
         object.elevation,
         object.script,
         object.flag,
         object.until,
         object.sight,
         object.pair,
         object.kind,
         object.first_page,
         object.page_count,
         object.self_base,
         object.facing,
         motion(&object.motion),
         object.trigger,
         object.pace,
         object.options
      ]
   };
   let page = |page: &ObjectPage| {
      row![
         page.fields,
         page.flag,
         page.variable,
         page.value,
         page.condition,
         page.self_mask,
         page.sprite_key,
         page.script,
         motion(&page.motion),
         page.facing,
         page.trigger,
         page.pace,
         page.options
      ]
   };
   Json::object([
      ("objects", rows(&map.objects, object)),
      ("pages", rows(&map.pages, page)),
      (
         "routes",
         rows(&map.routes, |code| {
            Json::array(code.iter().map(|&byte| i64::from(byte)))
         }),
      ),
   ])
}

fn plots(world: &CompiledWorld) -> Json {
   let Some(plots) = &world.plots else {
      return Json::Null;
   };
   row![
      plots.in_engine,
      rows(&plots.types, |plot| {
         row![
            plot.stages,
            plot.water,
            plot.ripe_hours,
            plot.regrow,
            plot.replant,
            plot.sprite
         ]
      }),
      rows(&plots.crops, |crop| {
         row![
            crop.item,
            crop.plot_type,
            crop.stage_hours,
            crop.least,
            crop.most,
            crop.sprite
         ]
      }),
      rows(&plots.places, |place| {
         row![place.map, place.object, place.plot_type, place.start]
      }),
      Json::array(plots.place_names.clone()),
      Json::array(plots.crop_ids.clone())
   ]
}

fn tree(world: &CompiledWorld) -> Json {
   let Some(tree) = &world.tree else {
      return Json::Null;
   };
   let level = |level: &Level| {
      row![
         level.name.clone(),
         level.parent,
         Json::array(level.maps.clone()),
         level.shown.clone(),
         Json::array(level.rules.keys().copied())
      ]
   };
   let modules = world.tree_modules.iter();
   let fades = world.tree_fades.iter();
   row![
      rows(&tree.worlds, level),
      rows(&tree.regions, level),
      rows(&tree.subregions, level),
      Json::array(tree.modules.clone()),
      Json::Object(
         modules
            .map(|(name, mask)| (name.clone(), (*mask as i64).into()))
            .collect()
      ),
      world.tree_flights.as_ref().map_or(Json::Null, |flights| {
         let flights = flights.iter().map(|(name, menu)| (name.clone(), (*menu).into()));
         Json::Object(flights.collect())
      }),
      Json::Object(
         fades
            .map(|(name, rules)| (name.clone(), rows(rules, fade)))
            .collect()
      )
   ]
}
