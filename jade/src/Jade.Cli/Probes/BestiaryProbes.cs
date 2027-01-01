using Jade.Core.Bestiaries;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Worlds;

namespace Jade.Cli.Probes;

/// <summary>A game's bestiary (the engine's bestiary_compiler and the Python editor's core module bestiary).</summary>
internal static class BestiaryProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("bestiary.compile", request => dump(BestiaryCompiler.compile(request.text("path")!, new BestiaryOptions
      {
         world = request.text("world"), battle = request.text("battle"), dex_entries = request.get("dex"),
         open = opened(request),
      })));
      table.add("bestiary.names", request => names(BestiaryNames.load(request.text("path")!, opened(request))));
      table.add("bestiary.edits", edits);
      table.add("bestiary.create", request =>
      {
         World world = World.open(request.text("path")!);
         JsonArray outcome =
            EditRunner.run(world.file, new JsonArray([new JsonArray(["create"]), new JsonArray(["create"])]),
                                            (_, _) => shown(BestiaryFile.create(world.file.path, world)));
         world.save_all();
         return outcome;
      });
      table.add("bestiary.uses", request =>
      {
         JsonObject data = request.child("data")!;
         string name = request.text("name")!;
         string? new_name = request.text("new");
         return WorldDump.row(new JsonArray(BestiaryUses.of_species(data, "b", name, new_name)),
                              new JsonArray(BestiaryUses.of_move(data, "b", name, new_name)), data);
      });
      table.add("bestiary.texts",
                request => new JsonArray(request.array("texts")!.OfType<string>().Select(text => new JsonArray(
      [
         told(() => BestiaryTexts.parse_value(request.child("declaration")!, text)),
         told(() => BestiaryTexts.parse_share(text)), told(() => BestiaryTexts.parse_when(text)),
         told(() => BestiaryTexts.parse_points(text)),
         BestiaryTexts.format_value(request.child("declaration")!,
                                    told(() => BestiaryTexts.parse_value(request.child("declaration")!, text))),
      ]))));
      table.add("bestiary.percent", request => BestiaryTexts.percent(
         Fraction.of(request.integer("above", 0), request.integer("below", 1))));
   }

   private static Dictionary<string, JsonObject>? opened(JsonObject request)
   {
      return request.child("data") is JsonObject data ? new() { [PathText.real(request.text("path")!)] = data } : null;
   }

   private static object? told(Func<object?> read)
   {
      try
      {
         return read();
      }
      catch (DocumentError e)
      {
         return new JsonObject { ["refused"] = e.Message };
      }
   }

   // -- compiled --------------------------------------------------------------------------------------------------

   private static JsonObject dump(CompiledBestiary found)
   {
      return new JsonObject
      {
         ["entries"] = WorldDump.list(found.entries, e => WorldDump.row(e.key, e.species)),
         ["dexes"] = WorldDump.list(found.dexes, d => WorldDump.row(
            d.name, d.entries is null ? null : WorldDump.numbers(d.entries),
            d.scope is var (kind, name) ? new JsonArray([kind, name]) : null)),
         ["params"] = WorldDump.list(found.parameters, p => WorldDump.row(
            p.name, p.is_saved, p.is_list, p.kind, p.bytes, p.is_signed, p.lowest, p.highest, new JsonArray(p.choices),
            new JsonArray(p.flags), p.most_items, p.most_characters, (long)p.save_key)),
         ["areas"] = WorldDump.list(found.areas, a => WorldDump.row(a.name, new JsonArray(a.maps))),
         ["functions"] = WorldDump.list(found.functions, f => WorldDump.row(
            f.name, f.kind, WorldDump.list(f.tiers, t => WorldDump.row(t.name, fraction(t.least))))),
         ["species"] = WorldDump.numbers(found.species),
         ["values"] = WorldDump.list(found.values, of => WorldDump.list(of, value)),
         ["habitat"] = found.habitat is BestiaryHabitat habitat ? habitats(habitat) : null,
         ["reveal"] = found.reveal is BestiaryReveal reveal
            ? WorldDump.list(reveal.rules, r => WorldDump.row(
               WorldDump.numbers(r.subjects),
                  WorldDump.list(r.tests, t => WorldDump.row(t.kind, t.parameter, t.least))))
            : null,
         ["held"] = found.held_items is BestiaryHeldItems held
            ? WorldDump.row(held.out_of, WorldDump.list(held.entries, items => WorldDump.list(
               items, i => WorldDump.row(i.item, i.number, i.share, i.chance_text))))
            : null,
         ["research"] = found.research is BestiaryResearch research
            ? WorldDump.row(WorldDump.list(research.tasks, task), WorldDump.list(research.levels, level => level))
            : null,
         ["places"] = found.places is BestiaryPlaces places
            ? WorldDump.row(WorldDump.list(places.areas, a => a is null ? null : WorldDump.row(
                                              a.subregion, a.region, a.world, a.label)),
                            WorldDump.list(places.dexes, d => d is var (level, at) ? WorldDump.row(level, at) : null))
            : null,
         ["names"] = new JsonArray(found.species_names), ["warnings"] = new JsonArray(found.warnings),
         ["save"] = found.save_bytes,
      };
   }

   private static object? value(object given)
   {
      return given switch
      {
         List<int> codes => WorldDump.numbers(codes),
         List<long> numbers => WorldDump.list(numbers, number => number),
         _ => given,
      };
   }

   private static JsonArray fraction(Fraction value) => WorldDump.row((long)value.numerator, (long)value.denominator);

   private static JsonArray habitats(BestiaryHabitat found)
   {
      JsonArray places(IReadOnlyList<HabitatPlace> given)
      {
         return WorldDump.list(given, p => WorldDump.row(p.area, (long)p.methods, (long)p.conditions,
                                                         WorldDump.list(p.shares, fraction),
                                                            WorldDump.numbers(p.tiers)));
      }

      return WorldDump.row(
         WorldDump.list(found.entries, e => WorldDump.row(
            places(e.computed), places(e.places), e.is_hidden, e.changes is HabitatOverride changes
               ? WorldDump.row(WorldDump.numbers(changes.added), WorldDump.numbers(changes.removed)) : null)),
         new JsonArray(found.methods), new JsonArray(found.conditions), new JsonArray(found.tiers));
   }

   private static JsonArray task(ResearchTask given)
   {
      return WorldDump.row(given.name, given.event_name, given.move, given.counter,
                           WorldDump.list(given.steps, s => WorldDump.row(s.least, s.points)),
                           given.entries is null ? null : WorldDump.numbers(given.entries));
   }

   private static JsonObject names(BestiaryNames found)
   {
      JsonObject numbered(IReadOnlyDictionary<string, int> of) => WorldDump.keyed(of, number => (long)number);

      return new JsonObject
      {
         ["entries"] = numbered(found.entries), ["params"] = numbered(found.parameters),
         ["save_params"] = new JsonArray(found.saved), ["functions"] = numbered(found.functions),
         ["areas"] = numbered(found.areas), ["dexes"] = numbered(found.dexes), ["tiers"] = numbered(found.tiers),
         ["tasks"] = numbered(found.tasks), ["ids"] = numbered(found.constants),
      };
   }

   // -- edits ------------------------------------------------------------------------------------------------------

   private static JsonArray edits(JsonObject request)
   {
      World world = World.open(request.text("path")!);
      Bestiary bestiary = Bestiary.for_world(world)!;
      JsonArray outcome = EditRunner.run(bestiary.document, request.array("edits")!,
                                         (name, given) => edit(bestiary, name, given));
      Dictionary<string, long> counters = request.child("counters")!.ToDictionary(c => c.Key, c => (long)c.Value!);
      outcome.Add(shown(bestiary));
      outcome.Add(WorldDump.list(bestiary.entry_keys.Take(4), key => of_entry(bestiary, key, counters)));
      world.save_all();
      return outcome;
   }

   private static JsonArray shown(Bestiary bestiary)
   {
      ILookup<string, string> areas = bestiary.areas_of_maps();
      return WorldDump.row(
         bestiary.compile().error, WorldDump.list(bestiary.notices(), n => WorldDump.row(n.is_error, n.message)),
         new JsonArray(bestiary.unplaced_maps()), new JsonArray(bestiary.subjects), new JsonArray(bestiary.counters),
         new JsonArray(bestiary.map_names.Select(map => new JsonArray(areas[map]))),
         new JsonArray(bestiary.reveal_rules.Select(rule => BestiaryTexts.format_when(rule.get("when")))),
         new JsonArray(bestiary.tiers.Select(tier => BestiaryTexts.format_share(tier.get("min")))),
         WorldDump.list(bestiary.entry_keys, key => new JsonArray(parameter_names(bestiary).Select(
            parameter => bestiary.shown_value(key, parameter)))));
   }

   private static IEnumerable<string> parameter_names(Bestiary bestiary)
   {
      return bestiary.parameters.Select(p => p.text("name")).OfType<string>();
   }

   private static JsonArray of_entry(Bestiary bestiary, string key, Dictionary<string, long> counters)
   {
      return WorldDump.row(
         told(() => bestiary.habitat(key) is HabitatView view ? habitat(view) : null),
         told(() => WorldDump.keyed(bestiary.map_tiers(key), tier => (long?)tier)),
         told(() => bestiary.held_items(key) is { } items
            ? WorldDump.list(items, i => WorldDump.row(i.item, i.chance_text, i.share, bestiary.held_item_outcomes))
               : null),
         told(() => WorldDump.list(Bestiary.dex_states, state => WorldDump.list(
            bestiary.reveal_preview(state, counters, key), s => WorldDump.row(s.name, s.shows)))),
         told(() => bestiary.research_preview(key, counters) is ResearchView view
            ? WorldDump.row(WorldDump.list(view.tasks, t =>
                                           WorldDump.row(t.task, t.counter, t.value, t.reached, t.steps, t.points)),
                            view.points, view.level, view.levels) : null),
         told(() => WorldDump.list(bestiary.habitat_levels(key), level =>
                                   WorldDump.row(level.kind, level.name, level.is_lived_in,
                                                 new JsonArray(level.areas)))),
         told(() => WorldDump.keyed(bestiary.area_places(), label => label)));
   }

   private static JsonArray habitat(HabitatView view)
   {
      JsonArray rows(IReadOnlyList<HabitatRow> given)
      {
         return WorldDump.list(given, r => WorldDump.row(
            r.area, new JsonArray(r.methods), new JsonArray(r.conditions), new JsonArray(r.tiers),
            new JsonArray(r.shares.Select(BestiaryTexts.percent))));
      }

      return WorldDump.row(rows(view.computed), rows(view.areas), new JsonArray(view.added),
                           new JsonArray(view.removed), view.is_hidden);
   }

   private static object? edit(Bestiary b, string name, EditArguments given)
   {
      return edit_entries(b, name, given) ?? edit_parameters(b, name, given) ?? edit_functions(b, name, given) ??
             edit_rules(b, name, given);
   }

   private static object? done(Action edit)
   {
      edit();
      return null;
   }

   private static object? edit_entries(Bestiary b, string name, EditArguments given)
   {
      return name switch
      {
         "add_entry" => (long)b.add_entry(given.name(0), given.name(1), given.index(2)),
         "remove_entry" => done(() => b.remove_entry(given.text(0))),
         "move_entry" => (long)b.move_entry(given.text(0), given.number(1)),
         "set_entry" => done(() => b.set_entry(given.text(0), given.name(1), given.name(2), (bool)given[3]!)),
         "fill_entries" => new JsonArray(b.fill_entries()),
         "add_dex" => done(() => b.add_dex(given.name(0), given.texts(1))),
         "remove_dex" => done(() => b.remove_dex(given.text(0))),
         "rename_dex" => done(() => b.rename_dex(given.text(0), given.name(1))),
         "move_dex" => (long)b.move_dex(given.text(0), given.number(1)),
         "set_dex" => done(() => b.set_dex(given.text(0), given.texts(1))),
         "dex_add_entry" => done(() => b.add_to_dex(given.text(0), given.text(1), given.index(2))),
         "dex_remove_entry" => done(() => b.remove_from_dex(given.text(0), given.text(1))),
         "dex_move_entry" => (long)b.move_in_dex(given.text(0), given.text(1), given.number(2)),
         _ => null,
      };
   }

   private static object? edit_parameters(Bestiary b, string name, EditArguments given)
   {
      return name switch
      {
         "add_param" => done(() => b.add_parameter(given.name(0), given.text(1), given.fields(2), given.index(3))),
         "remove_param" => (long)b.remove_parameter(given.text(0)),
         "rename_param" => (long)b.rename_parameter(given.text(0), given.name(1)),
         "move_param" => (long)b.move_parameter(given.text(0), given.number(1)),
         "set_param" => (long)b.set_parameter(given.text(0), given.name(1), given.fields(2), (bool)given[3]!),
         "set_value" => done(() => b.set_value(given.text(0), given.text(1), given[2])),
         "add_area" => done(() => b.add_area(given.name(0), given.texts(1))),
         "remove_area" => done(() => b.remove_area(given.text(0))),
         "rename_area" => (long)b.rename_area(given.text(0), given.name(1)),
         "move_area" => (long)b.move_area(given.text(0), given.number(1)),
         "set_area_map" => done(() => b.set_area_map(given.text(0), given.text(1), (bool)given[2]!)),
         _ => null,
      };
   }

   private static object? edit_functions(Bestiary b, string name, EditArguments given)
   {
      return name switch
      {
         "add_function" => done(() => b.add_function(given.name(0), given.text(1))),
         "remove_function" => (long)b.remove_function(given.text(0)),
         "rename_function" => (long)b.rename_function(given.text(0), given.name(1)),
         "set_override" => done(() => b.change_habitat(given.text(0), given.texts(1), given.texts(2), given.texts(3),
                                                       given[4] as bool?)),
         "add_tier" => done(() => b.add_tier(given.name(0), BestiaryTexts.parse_share(given.text(1)), given.index(2))),
         "remove_tier" => done(() => b.remove_tier(given.text(0))),
         "set_tier" => done(() => b.set_tier(given.text(0), given.name(1), given.name(2) is string least
                                                ? BestiaryTexts.parse_share(least) : null)),
         "move_tier" => (long)b.move_tier(given.text(0), given.number(1)),
         "clear_tiers" => (long)b.clear_tiers(),
         _ => null,
      };
   }

   private static object? edit_rules(Bestiary b, string name, EditArguments given)
   {
      TaskSettings settings(int first) => new(given.name(first), given.name(first + 1), given[first + 2] as JsonArray,
                                              given[first + 3], given.name(first + 4), given.texts(first + 5));

      return name switch
      {
         "add_rule" => (long)b.add_rule(given.texts(0)!, BestiaryTexts.parse_when(given.text(1)), given.index(2)),
         "remove_rule" => done(() => b.remove_rule(given.number(0))),
         "set_rule" => done(() => b.set_rule(given.number(0), given.texts(1), given.name(2) is string when
                                                ? BestiaryTexts.parse_when(when) : null)),
         "move_rule" => (long)b.move_rule(given.number(0), given.number(1)),
         "add_task" => (long)b.add_task(given.name(0), settings(1), given.index(7)),
         "remove_task" => done(() => b.remove_task(given.text(0))),
         "set_task" => done(() => b.set_task(given.text(0), given.name(1), settings(2))),
         "move_task" => (long)b.move_task(given.text(0), given.number(1)),
         "set_levels" => done(() => b.set_levels((JsonArray)given[0]!)),
         _ => null,
      };
   }
}
