using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>
/// The Regions tab: the world's worlds tree and the rules its levels give their maps. A chosen level shows its own
/// rules and those it inherits; a chosen map shows every value it resolves to and where that comes from.
/// </summary>
/// <param name="page">The page it is on.</param>
public sealed partial class RegionsPanel(WorldPage page) : WorldPanel(page)
{
   private const double TREE_WIDTH = 300;
   private const double RULES_HEIGHT = 380;
   private const double MAP_RULES_HEIGHT = 150;

   /// <summary>The kind of the tree's entries that are maps.</summary>
   private const string MAP = "map";

   private static readonly TableColumn[] columns = [new("Group"), new("Rule"), new("Value"), new("From")];
   private static readonly TableColumn[] map_columns = [new("Rule"), new("Value"), new("From")];

   private readonly RegionsCheck check = new();
   private (string kind, string name)? chosen;
   private string? rule;
   private string? map_rule;
   private string? target;

   /// <summary>What is typed but not set yet; null: the field shows what is stored.</summary>
   private string? typed_value;
   private string? typed_label;
   private string? typed_map_value;

   /// <summary>Why the last change was taken back, with the state of the world it says that of, or null.</summary>
   private (string reason, string state)? refused;

   /// <summary>Whether a change is being checked that may be taken back.</summary>
   private bool is_trying;

   /// <summary>The document changed last here, which Undo works on.</summary>
   private Document? edited;

   /// <inheritdoc/>
   public override string id => "regions";

   /// <inheritdoc/>
   public override string title => "Regions";

   /// <inheritdoc/>
   public override Document? undo_document => edited is not null && world?.open_documents.Contains(edited) == true
      ? edited
      : world?.file;

   private bool is_map_chosen => chosen is { kind: MAP };

   private bool is_level_chosen => chosen is not null && !is_map_chosen;

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      JsonObject data = open.file.data;

      if (chosen is (string kind, string name) && !is_there(open, kind, name))
      {
         choose(null);
      }

      return new Split(true, new Column(tree_part(open)) { width = TREE_WIDTH },
                       new Scroll(rules_part(open, data)) { weight = 1 });
   }

   private static bool is_there(World open, string kind, string name)
   {
      return WorldRegions.has_tree(open.file.data) &&
             (kind == MAP ? open.map_names.Contains(name) : WorldRegions.find(open.file.data, kind, name) is not null);
   }

   private void choose((string kind, string name)? node)
   {
      if (node != chosen)
      {
         (chosen, typed_value, typed_label, typed_map_value, refused) = (node, null, null, null, null);
      }
   }

   // -- the tree --------------------------------------------------------------------------------------------------

   private Node[] tree_part(World open)
   {
      JsonObject data = open.file.data;
      List<ListEntry> entries = WorldRegions.has_tree(data)
         ? WorldRegions.map_list(data, open.map_names).Select(entry_of).ToList()
         : [];
      List<string> subregions = WorldRegions.levels(data, WorldRegions.SUBREGION)
                                            .Select(found => found.level.text("name")).OfType<string>().ToList();
      target = target is not null && subregions.Contains(target) ? target : subregions.FirstOrDefault();
      return
      [
         new Label("Every map is in one subregion; a subregion's rules apply to its maps unless a map sets its own, " +
                   "then the region's, then the world's."),
         new Label("Worlds, regions, subregions and maps", TextStyle.Muted),
         FormParts.list("tree", entries, chosen is (string kind, string name) ? id_of(kind, name) : null, id =>
         {
            choose(node_of(id));
            refresh();
         }),
         new Row(new Button("Add world", () => attempt(() => add_level(WorldRegions.WORLD)))
                 {
                    tip = "Add a world to the tree",
                 },
                 new Button("Add region", () => attempt(() => add_level(WorldRegions.REGION)))
                 {
                    tip = "Add a region to the chosen world (or the chosen level's world)",
                 },
                 new Button("Add subregion", () => attempt(() => add_level(WorldRegions.SUBREGION)))
                 {
                    tip = "Add a subregion to the chosen region (or the chosen level's region)",
                 })
         {
            wraps = true,
         },
         new Row(new Button("Rename...", () => attempt(rename_level)) { tip = "Rename the chosen level" },
                 new Button("Remove", remove_level) { tip = "Remove the chosen level (it must hold no map)" },
                 new Button("From map groups", build_from_groups)
                 {
                    tip = "Build the tree from the world's map groups (one world; a region per top-level group)",
                 })
         {
            wraps = true,
         },
         new Row(Choice.of("Move map to", subregions, target, name =>
                 {
                    target = name;
                    refresh();
                 }) with
                 {
                    weight = 1, tip = "The subregion the chosen map moves to",
                 },
                 new Button("Move", move_map) { tip = "Put the chosen map into that subregion" }),
      ];
   }

   private static string id_of(string kind, string name) => $"{kind}/{name}";

   private static (string kind, string name) node_of(string id)
   {
      int slash = id.IndexOf('/');
      return (id[..slash], id[(slash + 1)..]);
   }

   private static ListEntry entry_of(MapNode node)
   {
      return node.level is string kind
         ? new ListEntry(id_of(kind, node.name), $"{kind} {node.name}")
         {
            entries = [.. node.children.Select(entry_of)],
         }
         : new ListEntry(id_of(MAP, node.name), node.name);
   }

   // -- the rules -------------------------------------------------------------------------------------------------

   private Column rules_part(World open, JsonObject data)
   {
      (List<RegionRow> rows, string? problem) = rows_of(open);
      List<RegionRow> advanced = is_map_chosen ? rows.FindAll(row => is_advanced(row.key)) : [];
      rows = is_map_chosen ? rows.FindAll(row => !is_advanced(row.key)) : rows;
      string? found = chosen is null || is_trying ? null : check.problem(open, host, refresh) ?? problem;
      string? reason = refused is { } last && last.state == open.state() ? last.reason : null;
      return new Column(
         new Label(heading(data)) { key = "heading" },
         table("rules", columns, rows, rows.FindIndex(row => row.key == rule), row => [row.group, row.key], data, i =>
         {
            (rule, typed_value) = (rows[i].key, null);
            refresh();
         }) with
         {
            height = RULES_HEIGHT,
         },
         value_row(data, rows), label_row(data), advanced_part(open, data, advanced),
         FormParts.problem(reason ?? found));
   }

   private static bool is_advanced(string key) => RegionRules.advanced_map_rules.Contains(key);

   private (List<RegionRow> rows, string? problem) rows_of(World open)
   {
      if (chosen is not (string kind, string name))
      {
         return ([], null);
      }

      try
      {
         return (kind == MAP ? RegionRules.map_rows(open, name) : RegionRules.level_rows(open.file.data, kind, name),
                 null);
      }
      catch (Exception e) when (e is ManifestError or DocumentError or IOException or System.Text.Json.JsonException)
      {
         return ([], e.Message);
      }
   }

   private string heading(JsonObject data)
   {
      if (!WorldRegions.has_tree(data))
      {
         return "This world has no worlds tree. Add a world, or build the tree from the map groups.";
      }

      if (chosen is not (string kind, string name))
      {
         return "Choose a level to see and set its rules, or a map to see what it resolves to.";
      }

      if (kind != MAP)
      {
         return $"{char.ToUpperInvariant(kind[0])}{kind[1..]} {name}: its rules (\"here\") and those it inherits.";
      }

      (string? top, string? region, string? subregion) = WorldRegions.place_of(data, name);
      return $"Map {name} ({top ?? "none"} / {region ?? "none"} / {subregion ?? "none"}): every value it resolves to " +
             "and where it comes from (set a map's own values on its Field tab; its own flight menu, transition and " +
             "fade rules under Advanced configuration).";
   }

   private static Table table(string key, TableColumn[] columns, List<RegionRow> rows, int selected,
                              Func<RegionRow, TableCell[]> names, JsonObject data, Action<int> pick)
   {
      return new Table(columns, [.. rows.Select(
         row => (IReadOnlyList<TableCell>)[.. names(row), RegionRules.shown(data, row), row.source])])
      {
         key = key, selected_row = selected, select = (row, _) => pick(row),
      };
   }

   private Row value_row(JsonObject data, List<RegionRow> rows)
   {
      object? own = is_level_chosen && rule is not null
         ? RegionRules.rule_of(WorldRegions.find(data, chosen!.Value.kind, chosen.Value.name)!, rule)
         : null;
      return new Row(
         new TextField("Value here", typed_value ?? text_of(own), text => typed_value = text)
         {
            weight = 1, enabled = is_level_chosen && rows.Any(row => row.key == rule),
            tip = "JSON: true, 2, \"cave\", [\"dark\"], {\"replace\": []}; a bare word is a name",
         },
         new Button("Set", () => set_rule(true))
         {
            key = "set rule", tip = "Give the chosen level this value of the rule",
         },
         new Button("Clear", () => set_rule(false))
         {
            key = "clear rule", tip = "The chosen level gives no value of the rule",
         });
   }

   private static string text_of(object? value) => value is null ? "" : JsonText.format_flat(value);

   private Row label_row(JsonObject data)
   {
      string? label = is_level_chosen
         ? RegionRules.label_of(WorldRegions.find(data, chosen!.Value.kind, chosen.Value.name)!)
         : null;
      return new Row(
         new TextField("Shown name", typed_label ?? label ?? "", text => typed_label = text)
         {
            weight = 1, enabled = is_level_chosen,
            tip = "The name a player sees (empty: none); a repeat within a kind needs the advanced setting below",
         },
         new Button("Set name", () => attempt(set_label)) { tip = "Give the chosen level this shown name" });
   }

   // -- advanced configuration ------------------------------------------------------------------------------------

   /// <summary>Settings most games never need, folded away.</summary>
   private Group advanced_part(World open, JsonObject data, List<RegionRow> rows)
   {
      object? own = is_map_chosen && map_rule is not null && open.map_problem(chosen!.Value.name) is null
         ? open.map(chosen.Value.name).data.get(map_rule)
         : null;
      return new Group("Advanced configuration", new Column(
         new Check("Shown names may repeat (two locations, or two levels of a kind)",
                   RegionRules.duplicates_allowed(data), on => attempt(() => set_duplicates(on)))
         {
            tip = "Internal names always stay unique; this lets the names a player sees repeat",
         },
         new Label(is_map_chosen
                      ? $"Map {chosen!.Value.name}: the rules it may give itself as advanced configuration (its own " +
                        "value wins over its levels')."
                      : "Choose a map to give it its own flight menu scope, warp transition or fade rules.")
         {
            key = "map heading",
         },
         table("map rules", map_columns, rows, rows.FindIndex(row => row.key == map_rule), row => [row.key], data, i =>
         {
            (map_rule, typed_map_value) = (rows[i].key, null);
            refresh();
         }) with
         {
            height = MAP_RULES_HEIGHT, enabled = is_map_chosen,
         },
         new Row(
            new TextField("Map's own value", typed_map_value ?? text_of(own), text => typed_map_value = text)
            {
               weight = 1, enabled = is_map_chosen && rows.Any(row => row.key == map_rule),
               tip = "JSON: \"region\", \"white\", [{\"to\": \"cave\", \"out\": \"white\"}]; a bare word is a name",
            },
            new Button("Set", () => attempt(() => set_map_rule(true)))
            {
               key = "set map rule", tip = "Give the chosen map its own value",
            },
            new Button("Clear", () => attempt(() => set_map_rule(false)))
            {
               key = "clear map rule", tip = "The chosen map takes the value of its levels",
            })))
      {
         folds = true, starts_open = false,
      };
   }
}
