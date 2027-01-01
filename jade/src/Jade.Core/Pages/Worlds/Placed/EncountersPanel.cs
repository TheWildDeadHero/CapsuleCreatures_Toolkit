using System.Globalization;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Text;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Encounters tab: the tables of creatures of each map, and those maps share.</summary>
public sealed partial class EncountersPanel : MapTabPanel
{
   private const string SHARED_ID = "*shared";
   private const string NAME = "name";
   private const int PERCENT = 100;
   private const int NEW_LEVEL = 5;
   private const int NEW_WEIGHT = 10;
   private const int MOST_PROBLEMS = 8;
   private const double FILES_WEIGHT = 2;
   private const double TABLES_WEIGHT = 4;
   private const double ENTRIES_WEIGHT = 5;

   private static readonly TableColumn[] table_columns =
      [new("Slot"), new("Method"), new("Label"), new("Rate"), new("Entries"), new("Cells")];

   private static readonly TableColumn[] shared_columns = [new("Label"), new("Rate"), new("Entries")];

   /// <summary>The columns of the entries and the field each edits; the share has none.</summary>
   private static readonly (string title, string? key)[] entry_columns =
   [
      ("Species", "species"), ("Levels", "levels"), ("Weight", "weight"), ("Requires", "requires"),
      ("Excludes", "excludes"), ("Modifiers", "modifiers"), ("Share", null),
   ];

   private readonly HashSet<string> active = [];
   private bool is_shared;
   private int picked_table;
   private int picked_entry = -1;
   private Document? edited;

   /// <summary>Creates the tab.</summary>
   /// <param name="page">The page it is on.</param>
   /// <param name="additions">Where it adds its map tool, overlay, hover text and check.</param>
   public EncountersPanel(WorldPage page, MapAdditions additions) : base(page)
   {
      additions.tools.Add(new EncounterBrush());
      additions.overlays.Add(EncounterBrush.overlay);
      additions.hover_texts.Add(EncounterBrush.hover_text);
      additions.checks.Add(Encounters.notices);
   }

   /// <inheritdoc/>
   public override string id => "encounters";

   /// <inheritdoc/>
   public override string title => "Encounters";

   /// <inheritdoc/>
   public override Document? undo_document =>
      edited is not null && world?.open_documents.Contains(edited) == true ? edited : world is null ? null : file();

   /// <inheritdoc/>
   protected override void map_changed() => (picked_table, picked_entry, edited) = (0, -1, null);

   private Document? file()
   {
      return is_shared ? Encounters.shared_file(world!)
           : map_name is string name ? Encounters.map_file(world!, name) : null;
   }

   private Document? file_or_new()
   {
      return is_shared ? Encounters.shared_file_or_new(world!)
           : map_name is string name ? Encounters.map_file_or_new(world!, name) : null;
   }

   private (Document file, JsonObject data)? table
   {
      get
      {
         Document? open = world is null ? null : file();
         List<JsonObject> tables = open is null ? [] : Encounters.tables(open.data);
         return picked_table >= 0 && picked_table < tables.Count ? (open!, tables[picked_table]) : null;
      }
   }

   private bool edit(Document? target, string label, Action<JsonObject> change)
   {
      edited = target;
      return target is not null && attempt(() => target.edit(label, () => change(target.data)));
   }

   /// <inheritdoc/>
   protected override bool edit_world(string label, Action<JsonObject> change)
   {
      edited = world?.file;
      return base.edit_world(label, change);
   }

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      Document? shown = file();
      List<JsonObject> tables = shown is null ? [] : Encounters.tables(shown.data);
      picked_table = tables.Count == 0 ? 0 : Math.Clamp(picked_table, 0, tables.Count - 1);
      JsonObject? chosen = tables.Count == 0 ? null : tables[picked_table];
      return new Split(
         true,
         new Column(new Label("Encounter files"), files(open), follow_check(), new Group("World", world_box(open)))
         {
            weight = FILES_WEIGHT,
         },
         new Column(heading(shown), table_list(open, tables), is_shared ? shared_buttons() : map_buttons(open),
                    form(open, chosen))
         {
            weight = TABLES_WEIGHT,
         },
         new Column(new Label("Entries"), entry_list(open, chosen), entry_buttons(open),
                    new Row(new Label("Preview with:"),
                            FormParts.checks("preview", Encounters.conditions(open), active, names =>
                            {
                               active.Clear();
                               active.UnionWith(names);
                               refresh();
                            }) with { weight = 1 }),
                    problems(open))
         {
            weight = ENTRIES_WEIGHT,
         });
   }

   private EntryList files(World open)
   {
      Document? shared = Encounters.shared_file(open);
      List<ListEntry> entries =
      [
         new(SHARED_ID, shared is null ? "Shared tables (none yet)"
                                       : $"Shared tables ({Encounters.tables(shared.data).Count})"),
         .. open.map_names.Select(name => new ListEntry(name, Encounters.map_file(open, name) is Document one
            ? $"{name}  ({Encounters.tables(one.data).Count} tables)"
            : $"{name}  (no encounters)")),
      ];
      return FormParts.list("files", entries, is_shared ? SHARED_ID : map_name, picked =>
      {
         is_shared = picked == SHARED_ID;

         if (is_shared || picked == map_name)
         {
            map_changed();
            refresh();
         }
         else
         {
            map_name = picked;
         }
      });
   }

   private Label heading(Document? shown)
   {
      string text = is_shared
         ? shown is null ? "Shared tables: none yet (Add shared table creates encounters/shared.json)"
                         : $"Shared tables: {WorldPanel.shown(shown)}"
         : shown is null ? $"Map {map_name}: no encounter file yet (Add table creates one)"
                         : $"Map {map_name}: {WorldPanel.shown(shown)}";
      return new Label(text) { key = "heading" };
   }

   private Table table_list(World open, List<JsonObject> tables)
   {
      SortedDictionary<int, List<Cell>> cells = is_shared || map is null ? [] : Encounters.slot_cells(map.data);

      IReadOnlyList<TableCell> row(JsonObject data)
      {
         (object? rate, List<JsonObject> entries) = Encounters.resolved(open, data);

         if (is_shared)
         {
            return [data.text(NAME) ?? "", Encounters.format_rate(rate), $"{entries.Count}"];
         }

         string source = data.get(Encounters.SHARED) is object name ? $" (shared {Rules.text_of(name)})" : "";
         return
         [
            Rules.text_of(data.get("slot")), Rules.text_of(data.get("method")), Encounters.label(data),
            Encounters.format_rate(rate), $"{entries.Count}{source}",
            $"{cells.GetValueOrDefault((int)data.integer("slot", -1))?.Count ?? 0}",
         ];
      }

      return new Table(is_shared ? shared_columns : table_columns, tables.Select(row).ToList())
      {
         key = "tables", weight = 1, selected_row = tables.Count == 0 ? -1 : picked_table, select = (index, _) =>
         {
            (picked_table, picked_entry) = (index, -1);
            refresh();
         },
      };
   }

   private Row map_buttons(World open)
   {
      return new Row(new Button("Add table", () => add_table(open)) { tip = "A table for a slot and method" },
                     new Button("Remove", remove_table) { key = "remove table" },
                     new Button("Use shared...",
                                () => attempt(link_shared)) { tip = "Roll a shared table's entries instead" },
                     new Button("Copy shared here", unlink_shared)
                     {
                        tip = "Copy the shared table's entries into this table to edit them here",
                     },
                     new Button("Show on map", () => page.show_map(map_name)) { tip = "Open this map in the Map tab" })
      {
         wraps = true,
      };
   }

   private Row shared_buttons()
   {
      return new Row(new Button("Add shared table", () => attempt(add_shared)),
                     new Button("Rename", () => attempt(rename_shared))
                     {
                        key = "rename shared", tip = "Renames it in every map using it",
                     },
                     new Button("Remove", remove_shared) { key = "remove shared", tip = "Only when no map uses it" });
   }

   private Column form(World open, JsonObject? chosen)
   {
      bool is_open = chosen is not null && !is_shared;
      string rate = chosen is null ? "" : rate_text(chosen.get("rate"));
      string source = chosen is null ? ""
                    : chosen.get(Encounters.SHARED) is object name ? $"shared table {Rules.text_of(name)}"
                    : chosen.get(NAME) is object own ? $"{Rules.text_of(own)} (shared)" : "this table";
      return new Column(
         FormParts.number("Slot", chosen?.get("slot") ?? 0L, 0, EncounterCompiler.MAX_SLOTS - 1,
                          slot => set_table(slot: slot)) with
         {
            enabled = is_open,
               tip = "Encounter cells of this slot use this table (paint them with the Encounters brush)",
         },
         Choice.of("Method", Encounters.method_names(open), chosen?.text("method"),
                   method => set_table(method: method)) with
         {
            enabled = is_open,
         },
         new TextField("Label", chosen is null ? "" : Encounters.label(chosen), text => set_table(label: text.Trim()))
         {
            enabled = is_open, placeholder = "label (editor only)",
         },
         new Row(new TextField("Rate", rate, set_rate)
                 {
                    weight = 1, enabled = chosen is not null,
                    tip = "Odds that a step (or a script roll) starts an encounter: \"1/10\", \"12.5%\", 1 = always. " +
                          "Empty " +
                          "on a shared reference: the shared table's",
                 },
                 new Label(chosen is null ? "" : Encounters.format_rate(Encounters.resolved(open, chosen).rate),
                           TextStyle.Muted)),
         new Label($"Entries from: {source}"));
   }

   private static string rate_text(object? rate)
   {
      const int PARTS = 2;
      return rate switch
      {
         null => "",
         JsonArray { Count: PARTS } parts => $"{Rules.text_of(parts[0])}/{Rules.text_of(parts[1])}",
         _ => Rules.text_of(rate),
      };
   }

   private Label problems(World open)
   {
      List<MapNotice> found = is_shared || map_name is not string name
         ? Encounters.notices(open).Where(n => n.map is null).ToList()
         : Encounters.notices(open, name);
      IEnumerable<string> lines = found.Take(MOST_PROBLEMS).Select(
         n => $"{char.ToUpperInvariant(n.level[0])}{n.level[1..]}: {n.message}" +
            (n.cell is Cell at ? $" ({at.x}, {at.y})" : ""));
      return new Label(found.Count == 0 ? "No problems." : string.Join('\n', lines),
                       found.Any(n => n.is_error) ? TextStyle.Error : found.Count > 0 ? TextStyle.Warning
                          : TextStyle.Normal)
      {
         key = "problems",
      };
   }

   // -- the entries ------------------------------------------------------------------------------------------------

   private Table entry_list(World open, JsonObject? chosen)
   {
      List<string> species = species_names(open);
      bool is_open = chosen is not null && !chosen.ContainsKey(Encounters.SHARED);
      var shares = chosen is null ? [] : Encounters.shares(open, chosen, active);
      List<string> offered = [.. species, .. shares.Select(s => Rules.text_of(s.entry.get("species"))).Distinct()
                                                   .Where(name => !species.Contains(name))];

      TableColumn column(string name, string? key)
      {
         return key is null || !is_open ? new TableColumn(name)
              : key == "species" && species.Count > 0 ? new TableColumn(name, CellKind.Choice) { options = offered }
              : new TableColumn(name, CellKind.Text);
      }

      return new Table(entry_columns.Select(c => column(c.title, c.key)).ToList(),
                       shares.Select(s => entry_row(s.entry, s.share)).ToList())
      {
         key = "entries", weight = 1, selected_row = picked_entry, commit = set_entry, select = (row, _) =>
         {
            picked_entry = row;
            refresh();
         },
         tip = "Levels: 5 or 3-5. Requires / Excludes: condition names (a, b). Modifiers: 'rain x0, night x2'. " +
               "Share: how " +
               "often the entry comes up under the preview conditions below",
      };
   }

   private static IReadOnlyList<TableCell> entry_row(JsonObject entry, double share)
   {
      const int BOUNDS = 2;
      string levels = entry.array("levels") is { Count: BOUNDS } range
         ? $"{Rules.text_of(range[0])}-{Rules.text_of(range[1])}"
         : Rules.text_of(entry.get("levels"));
      return
      [
         entry.text("species") ?? "", levels, Rules.text_of(entry.get("weight", "")), names_text(entry, "requires"),
         names_text(entry, "excludes"), Encounters.format_modifiers(entry.array("modifiers")),
         PythonText.one_decimal(share * PERCENT) + "%",
      ];
   }

   private static string names_text(JsonObject entry, string key)
   {
      return string.Join(", ", entry.array(key)?.Select(Rules.text_of) ?? []);
   }

   private Row entry_buttons(World open)
   {
      return new Row(new Button("Add entry", () => add_entry(open)),
                     new Button("Remove", remove_entry) { key = "remove entry" },
                     new Button("Up", () => move_entry(-1)), new Button("Down", () => move_entry(1)));
   }

   private static List<string> species_names(World open)
   {
      try
      {
         return open.battle_names()?.species.ToList() ?? [];
      }
      catch (DocumentError)
      {
         return [];
      }
   }
}
