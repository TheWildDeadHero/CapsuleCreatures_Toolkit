using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>A compiled world as JSON, in the form compare_world.py gives the engine tools' result.</summary>
internal static class WorldDump
{
   /// <summary>Dumps a world.</summary>
   public static JsonObject of(CompiledWorld world)
   {
      return new JsonObject
      {
         ["vehicles"] = list(world.vehicles, vehicle),
         ["behaviors"] = list(world.behaviors, b => row(b.passable, b.kind, b.direction, b.walls, b.name)),
         ["elevations"] = list(world.elevations, e => row(e.meets, e.keeps, e.priority, e.name)),
         ["darkness"] = list(world.darkness, d => row(d.lit, d.brightness)),
         ["tilesets"] = new JsonArray(world.tilesets.Keys),
         ["maps"] = list(world.maps, m => row(m.name, (long)m.key, m.flags, m.darkness, m.tags)),
         ["start"] = row(world.start.map, world.start.cell.x, world.start.cell.y, world.start.facing),
         ["fades"] = list(world.fade_rules, fade),
         ["encounters"] = encounters(world.encounters),
         ["events"] = keyed(world.events, events),
         ["hooks"] = list(world.step_hooks, h => row(h.name, h.period, h.phase)),
         ["objects"] = keyed(world.objects, objects),
         ["locations"] = locations(world.locations),
         ["draw_order"] = world.draw_order is not { } order
            ? null
            : row(numbers(order.elevation_base), order.bias, order.mask, order.row_shift, order.rows, order.row_step,
                  order.add),
         ["doors"] = keyed(world.doors, d => list(d, b => row((long)b.key, b.metatile, b.x, b.y, b.door))),
         ["interactions"] = list(world.interactions, i => row(i.script, i.flag, i.behavior, i.facing, i.vehicle,
                                                              i.flags, i.where)),
         ["spotters"] = world.spotters is not { } spot ? null : row(spot.script, spot.positions, spot.order),
         ["clock"] = world.clock is not { } clock
            ? null
            : row(numbers(clock.periods), clock.start_hour, clock.start_weekday, clock.cooldown, clock.longest_wait,
                  new JsonArray(clock.seasons), clock.mode, clock.season_days),
         ["plots"] = world.plots is not { } plots ? null : plot_data(plots),
         ["override_sets"] = list(world.override_sets, s => row(s.name, s.map, s.persist, s.id, s.value,
                                                                list(s.cells, override_cell))),
         ["tree"] = world.tree is not { } tree ? null : tree_data(tree),
         ["modules"] = list(world.modules, m => (long)m),
         ["flights"] = world.flight_menus is not { } menus ? null : keyed(menus, m => (long)m),
         ["map_fades"] = keyed(world.map_fades, rules => list(rules, fade)),
         ["flags"] = new JsonArray(world.names.flags),
      };
   }

   /// <summary>A list of numbers, truth values and other JSON values.</summary>
   public static JsonArray row(params ReadOnlySpan<object?> values)
   {
      JsonArray cells = [];

      foreach (object? value in values)
      {
         cells.Add(value is int number ? (long)number : value);
      }

      return cells;
   }

   /// <summary>A JSON list.</summary>
   public static JsonArray list<T>(IEnumerable<T> values, Func<T, object?> convert) => new(values.Select(convert));

   /// <summary>A JSON list of numbers.</summary>
   public static JsonArray numbers(IEnumerable<int> values) => new(values.Select(v => (object?)(long)v));

   /// <summary>A JSON object.</summary>
   public static JsonObject keyed<T>(IEnumerable<KeyValuePair<string, T>> values, Func<T, object?> convert)
   {
      JsonObject found = [];

      foreach ((string key, T value) in values)
      {
         found[key] = convert(value);
      }

      return found;
   }

   private static JsonArray vehicle(VehicleClass v)
   {
      return row(v.name, v.walk, v.run, v.can_run, v.first_animation);
   }

   private static JsonArray fade(FadeRule rule)
   {
      return row(rule.from, rule.to, rule.white_out, rule.white_in, rule.text);
   }

   private static JsonArray override_cell(OverrideCell cell)
   {
      return row(cell.cell.x, cell.cell.y, cell.layer, cell.entries is null ? null : numbers(cell.entries),
                 cell.metatile);
   }

   private static JsonObject encounters(CompiledEncounters found)
   {
      return new JsonObject
      {
         ["methods"] = list(found.methods, m => row(m.name, m.trigger, m.vehicles)),
         ["conditions"] = new JsonArray(found.conditions),
         ["tables"] = list(found.tables, t => row(t.above, t.below, list(t.entries, encounter))),
         ["refs"] = keyed(found.refs, refs => list(refs, r => row(r.slot, r.method, r.table))),
         ["species"] = new JsonArray(found.species),
         ["shared"] = new JsonArray(found.shared),
      };
   }

   private static JsonArray encounter(EncounterEntry e)
   {
      return row(e.species, e.lowest, e.highest, e.weight, (long)e.requires, (long)e.excludes,
                 list(e.modifiers, m => row(m.condition, m.factor)));
   }

   private static JsonArray events(MapEvents map)
   {
      return row(map.area,
                 list(map.events, e => row(e.local, e.kind, e.elevation, e.direction, e.target, e.condition, e.value)),
                 list(map.warps, w => row(w.map, w.x, w.y, w.transition, w.number, w.origin.x, w.origin.y)),
                 list(map.ranges.OrderBy(r => r.Key), r => row(r.Key, r.Value.first, r.Value.count)),
                 list(map.doors, d => row(d.cell.x, d.cell.y, (long)d.key, d.door)));
   }

   private static JsonArray objects(MapObjects map)
   {
      return row(list(map.objects, placed), list(map.pages, page),
                 list(map.routes, r => numbers(r.Select(b => (int)b))));
   }

   private static JsonArray placed(CompiledObject o)
   {
      return row(o.name, o.cell.x, o.cell.y, o.sprite, (long)o.sprite_key, o.elevation, o.facing, movement(o.movement),
                 o.motion, o.options, o.trigger, o.script, o.flag, o.kind, o.sight, o.until, o.is_pair, o.first_page,
                 o.page_count);
   }

   private static JsonArray page(CompiledPage p)
   {
      return row(p.fields, p.flag, p.variable, p.value, p.condition, p.self_mask, (long)p.sprite_key, p.script,
                 movement(p.movement), p.facing, p.trigger, p.motion, p.options);
   }

   private static JsonArray movement(ObjectMovement m) => row(m.movement, m.range, m.route, m.argument, m.flags);

   private static JsonObject locations(CompiledLocations found)
   {
      return new JsonObject
      {
         ["styles"] = list(found.styles, s => row(s.name, s.tiles is null ? null : list(
                                                     s.tiles, t => numbers(t.Select(p => (int)p))),
                                                  numbers(s.palette), s.frames, s.slide)),
         ["locations"] = list(found.locations, l => row(l.name, numbers(l.codes), l.banner, l.rule, l.first, l.count)),
         ["previews"] = list(found.previews, p => (long)p.conditions),
         ["map_location"] = keyed(found.map_location, m => (long)m),
         ["transition"] = (long)found.transition,
      };
   }

   private static JsonArray plot_data(CompiledPlots plots)
   {
      return row(plots.in_engine,
                 list(plots.types, t => row(t.stages, t.water, t.ripe_hours, t.regrow, t.replant, (long)t.sprite)),
                 list(plots.crops, c => row(c.item, c.type, c.stage_hours, c.lowest, c.highest, (long)c.sprite)),
                 list(plots.places, p => row(p.map, p.local, p.type, p.start, p.name)),
                 new JsonArray(plots.crop_ids));
   }

   private static JsonArray tree_data(WorldTree tree)
   {
      return row(list(tree.worlds, level), list(tree.regions, level), list(tree.subregions, level),
                 keyed(tree.subregion_of, l => l.name), new JsonArray(tree.modules));
   }

   private static JsonArray level(TreeLevel level)
   {
      return row(level.kind, level.name, level.index, level.parent?.name, new JsonArray(level.maps), level.shown,
                 new JsonArray(level.rules.Keys));
   }
}
