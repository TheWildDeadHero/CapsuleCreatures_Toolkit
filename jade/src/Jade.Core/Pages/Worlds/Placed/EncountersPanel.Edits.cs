using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Text;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <content>What the Encounters tab changes: the world's methods and conditions, tables and entries.</content>
public sealed partial class EncountersPanel
{
   private const double WORLD_LIST_HEIGHT = 110;

   private static readonly string[] triggers =
      ["step (arriving on an encounter cell)", "script (game code: a lure, a search, ...)"];

   private string? picked_method;
   private string? picked_condition;

   // -- the world -------------------------------------------------------------------------------------------------

   private Column world_box(World open)
   {
      return new Column(
         new Label($"Battle data: {battle_text(open)}") { key = "battle" },
         new Button("Battle data...", () => attempt(choose_battle))
         {
            tip = "The battle manifest (capsule.battle/1) whose species encounters name",
         },
         new Label("Methods (how creatures are met)"),
         FormParts.list("methods", Encounters.methods(open).Select(method_entry), picked_method, name =>
         {
            picked_method = name;
            refresh();
         }) with { height = WORLD_LIST_HEIGHT, weight = 0 },
         new Row(new Button("Add", () => attempt(add_method))
                 {
                    key = "add method",
                       tip = "A new method: steps on encounter cells, or game code (a lure, a search, ...)",
                 },
                 new Button("Edit", () => attempt(edit_method)) { key = "edit method",
                                                                 tip = "Trigger and vehicle classes" },
                 new Button("Rename", () => attempt(() => rename(EncounterName.Method, "method", picked_method)))
                 {
                    key = "rename method", tip = "Renames it everywhere",
                 },
                 new Button("Remove", () => remove(EncounterName.Method, "method", picked_method))
                 {
                    key = "remove method", tip = "Only when no table uses it",
                 })
         {
            wraps = true,
         },
         new Label("Conditions (bits game code sets)"),
         FormParts.list("conditions", Encounters.conditions(open).Select(name => new ListEntry(name, name)),
                        picked_condition, name =>
         {
            picked_condition = name;
            refresh();
         }) with { height = WORLD_LIST_HEIGHT, weight = 0 },
         new Row(new Button("Add", () => attempt(add_condition)) { key = "add condition" },
                 new Button("Rename",
                            () => attempt(() => rename(EncounterName.Condition, "condition", picked_condition)))
                 {
                    key = "rename condition",
                 },
                 new Button("Remove", () => remove(EncounterName.Condition, "condition", picked_condition))
                 {
                    key = "remove condition",
                 }));
   }

   private static string battle_text(World open)
   {
      try
      {
         return open.battle_names() is BattleNames names
            ? $"{open.file.data.text("battle")} ({names.species.Count} species, levels up to {names.level_max})"
            : "none yet (species can't be checked)";
      }
      catch (DocumentError e)
      {
         return e.Message;
      }
   }

   private static ListEntry method_entry(JsonObject method)
   {
      string name = method.text(NAME) ?? "";
      string vehicles = method.array("vehicles") is { Count: > 0 } modes
         ? $": {string.Join(", ", modes.Select(Rules.text_of))}" : "";
      return new ListEntry(name, $"{name}  ({method.text("trigger") ?? Encounters.STEP}{vehicles})");
   }

   private async Task choose_battle()
   {
      if (await host.open_file(new FileQuestion("Battle data", ".json")) is string path && world is World open)
      {
         edit_world("Battle data", data => Encounters.set_battle(data, PathText.relative(path, open.file.folder)));
      }
   }

   private async Task<string?> ask(string title, string question, string start = "")
   {
      return (await host.ask_text(title, question, start))?.Trim() is { Length: > 0 } text ? text : null;
   }

   private async Task add_method()
   {
      if (await ask("Add method", "Method name (e.g. walk, swim, lure):") is string name &&
          await host.ask_choice("Add method", "Rolled by:", triggers) is int trigger)
      {
         edit_world("Add method", data => Encounters.add_method(data, name, EncounterCompiler.TRIGGERS[trigger]));
      }
   }

   private async Task edit_method()
   {
      if (picked_method is not string name ||
          Encounters.methods(world!).Find(m => m.text(NAME) == name) is not JsonObject method)
      {
         say("Pick a method first");
         return;
      }

      List<string> modes = MovementModes.names(world!.file.data);
      string trigger = method.text("trigger") ?? Encounters.STEP;
      IReadOnlyList<string> vehicles = method.array("vehicles") is { Count: > 0 } own ? own.OfType<string>().ToList()
         : modes;
      FormPanel form = new(self => new Column(
         Choice.of("Rolled by", EncounterCompiler.TRIGGERS, trigger, picked =>
         {
            trigger = picked;
            self.refresh();
         }),
         new Label("Vehicle classes"), FormParts.checks("vehicles", modes, vehicles, ticked =>
         {
            vehicles = ticked;
            self.refresh();
         })));

      if (await host.show_form($"Method {name}", form, "OK"))
      {
         bool takes_all = trigger != Encounters.STEP || vehicles.Count == modes.Count;
         edit_world("Method", data => Encounters.set_method(data, name, trigger, takes_all ? null : vehicles));
      }
   }

   private async Task add_condition()
   {
      if (await ask("Add condition", "Condition name (e.g. night, rain, swarm):") is string name)
      {
         edit_world("Add condition", data => Encounters.add_condition(data, name));
      }
   }

   private async Task rename(EncounterName kind, string what, string? old)
   {
      if (old is null)
      {
         say($"Pick a {what} first");
      }
      else if (await ask($"Rename {what}", $"New name for {old}:", old) is string name && name != old)
      {
         attempt(() =>
         {
            Encounters.rename(world!, kind, old, name);
         });
      }
   }

   private void remove(EncounterName kind, string what, string? name)
   {
      if (name is null)
      {
         say($"Pick a {what} first");
      }
      else
      {
         attempt(() => Encounters.remove(world!, kind, name));
      }
   }

   // -- the tables ------------------------------------------------------------------------------------------------

   private void set_table(int? slot = null, string? method = null, string? label = null)
   {
      if (table is { } chosen)
      {
         JsonObject data = chosen.data;
         edit(chosen.file, "Table", file => Encounters.set_table(
            file, picked_table, slot ?? (int)data.integer("slot", 0), method ?? data.text("method") ?? "",
            label ?? Encounters.label(data)));
      }
   }

   private void set_rate(string text)
   {
      if (table is { } chosen && text.Trim() != rate_text(chosen.data.get("rate")))
      {
         edit(chosen.file, "Rate",
              file => Encounters.set_rate(file, picked_table, text.Trim() is { Length: > 0 } rate ? rate : null));
      }
   }

   private void add_table(World open)
   {
      if (map is not Document shown)
      {
         explain("Add table", "map");
         return;
      }

      string method = table?.data.text("method") ?? Encounters.method_names(open)[0];
      HashSet<long> used = (file() is Document old ? Encounters.tables(old.data) : [])
         .Where(t => t.text("method") == method).Select(t => t.integer("slot", -1)).ToHashSet();
      int? free = Encounters.slot_cells(shown.data).Keys.Concat(Enumerable.Range(0, EncounterCompiler.MAX_SLOTS))
                            .Where(slot => !used.Contains(slot)).Select(slot => (int?)slot).FirstOrDefault();

      if (free is not int slot)
      {
         say($"Every slot has a {method} table");
         return;
      }

      int added = 0;

      if (edit(file_or_new(), "Add table", file => added = Encounters.add_table(file, slot, method)))
      {
         (picked_table, picked_entry) = (added, -1);
         refresh();
      }
   }

   private void remove_table()
   {
      if (table is not { } chosen)
      {
         explain("Remove table", "table");
      }
      else
      {
         edit(chosen.file, "Remove table", file => Encounters.remove_table(file, picked_table));
      }
   }

   private async Task link_shared()
   {
      List<string> names = Encounters.shared_file(world!) is Document shared
         ? Encounters.tables(shared.data).Select(t => t.text(NAME) ?? "").ToList()
         : [];

      if (table is not { } chosen || names.Count == 0)
      {
         say("Pick a table, and add shared tables first (Shared tables in the list)");
         return;
      }

      if (await host.ask_choice("Use shared table", "Shared table:", names) is int picked &&
          (chosen.data.array(Encounters.ENTRIES) is not { Count: > 0 } ||
           await host.confirm("Use shared table", "This table's own entries are replaced (Undo brings them back).",
                              "Use")))
      {
         edit(chosen.file, "Use shared table", file => Encounters.link_shared(file, picked_table, names[picked]));
      }
   }

   private void unlink_shared()
   {
      if (table is not { } chosen || !chosen.data.ContainsKey(Encounters.SHARED))
      {
         say("Pick a table that uses a shared table");
      }
      else
      {
         edit(chosen.file, "Copy shared table", file => Encounters.unlink_shared(world!, file, picked_table));
      }
   }

   private async Task add_shared()
   {
      if (await ask("Add shared table", "Name (maps refer to it by name):") is string name)
      {
         int added = 0;

         if (edit(file_or_new(), "Add shared table", file => added = Encounters.add_shared(file, name)))
         {
            (picked_table, picked_entry) = (added, -1);
            refresh();
         }
      }
   }

   private async Task rename_shared()
   {
      if (table?.data.text(NAME) is not string old)
      {
         explain("Rename shared table", "shared table");
      }
      else
      {
         await rename(EncounterName.Shared, "shared table", old);
      }
   }

   private void remove_shared()
   {
      if (table?.data.text(NAME) is not string name)
      {
         explain("Remove shared table", "shared table");
      }
      else
      {
         remove(EncounterName.Shared, "shared table", name);
      }
   }

   // -- the entries -----------------------------------------------------------------------------------------------

   private bool has_entry(string action)
   {
      bool has = table is { } chosen && !chosen.data.ContainsKey(Encounters.SHARED) && picked_entry >= 0 &&
                 picked_entry < (chosen.data.array(Encounters.ENTRIES)?.Count ?? 0);

      if (!has)
      {
         explain(action, "entry");
      }

      return has;
   }

   private void add_entry(World open)
   {
      if (table is not { } chosen)
      {
         say("Pick or add a table first");
      }
      else if (chosen.data.get(Encounters.SHARED) is object shared)
      {
         say($"This table rolls the shared table {Rules.text_of(shared)}: edit that one (Shared tables), or Copy " +
             $"shared here");
      }
      else if (species_names(open) is not [string first, ..])
      {
         say("Name the world's battle data first (Battle data...): entries name its species");
      }
      else
      {
         edit(chosen.file, "Add entry",
              file => picked_entry = Encounters.add_entry(file, picked_table, first, NEW_LEVEL, NEW_WEIGHT));
      }
   }

   private void remove_entry()
   {
      if (has_entry("Remove entry"))
      {
         edit(table!.Value.file, "Remove entry", file => Encounters.remove_entry(file, picked_table, picked_entry));
      }
   }

   private void move_entry(int by)
   {
      if (has_entry("Move entry"))
      {
         edit(table!.Value.file, "Move entry",
              file => picked_entry = Encounters.move_entry(file, picked_table, picked_entry, by));
      }
   }

   private void set_entry(int row, int column, string text)
   {
      if (table is { } chosen && entry_columns[column] is (string title, string key))
      {
         edit(chosen.file, title,
              file => Encounters.set_entry(file, picked_table, row, key, entry_value(key, text.Trim())));
      }
   }

   private static object entry_value(string key, string text)
   {
      switch (key)
      {
         case "levels":
            string[] bounds = text.Replace(" ", "").Split('-', 2);
            List<object?> levels =
               bounds.Select(b => PythonText.parse_integer(b) is { } n ? (object?)(long)n : null).ToList();
            return levels.Contains(null)
               ? throw new DocumentError($"levels look like 5 or 3-5, got {JsonText.repr(text)}")
                 : levels.Count == 1 ? levels[0]! : new JsonArray(levels);

         case "weight":
            return PythonText.parse_integer(text) is { } weight
               ? (long)weight
               : throw new DocumentError($"{JsonText.repr(text)} is not a number");

         case "requires" or "excludes":
            return new JsonArray(text.Split(',',
                                            StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries));

         case "modifiers":
            return Encounters.parse_modifiers(text);

         default:
            return text;
      }
   }
}
