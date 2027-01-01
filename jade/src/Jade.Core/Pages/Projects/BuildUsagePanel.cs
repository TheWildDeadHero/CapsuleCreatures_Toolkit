using Jade.Core.Builds;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Projects;

/// <summary>What the last build used of the engine, and what the game leaves out of the next one.</summary>
internal sealed class BuildUsagePanel : PagePanel
{
   private const int MODULE_EXCLUDED = 4;
   private const int OP_EXCLUDED = 2;
   private const int EFFECT_EXCLUDED = 4;

   private static readonly string[] kind_choices =
      ["All kinds", .. ExclusionManifest.effect_lists.Select(list => list.kind)];
   private static readonly string[] state_choices =
      ["Any state", .. EffectItemFilter.states.Select(one => one.title)];
   private static readonly string[] order_choices =
      ["Engine's order", "By name", "By kind", "Most used first", "Core first", "Excluded first"];

   private readonly ProjectPage page;

   /// <summary>What is ticked: the manifest's list and the name.</summary>
   private readonly HashSet<(string list, string name)> chosen = [];

   private BuildUsage? usage;
   private List<ModuleUsage> modules = [];
   private List<ItemUsage> script_ops = [];
   private List<ItemUsage> effect_items = [];
   private EffectItemFilter filter = new();
   private int order;
   private JsonObject? manifest;
   private string? problem;
   private Document? read_for;

   public BuildUsagePanel(ProjectPage page)
   {
      this.page = page;
      page.build_folder.changed += read;
   }

   public override string id => "build_usage";

   public override string title => "Build usage";

   private static bool can_be_ticked(ModuleUsage module, bool is_excluded)
   {
      return module.is_excludable && (module.is_suggested || is_excluded);
   }

   public override Node view()
   {
      if (read_for != page.project)
      {
         load();
      }

      return new Column(
         page.build_folder.view("The build folder that built the game (the GBA memory tab's choice too)", browse,
                                new Button("Read", read)
                                {
                                   tip = "Read the folder's usage files again (after a build)",
                                }),
         new Column(notes()),
         new Split(true,
                   new Group("Engine modules", module_table()) { weight = 1 },
                   new Group("Script ops", item_table("ops", "Script op", script_ops)) { weight = 1 },
                   new Group("Effect items", effect_list()) { weight = 1 })
         {
            weight = 1,
         },
         new Row(new Button("Exclude all suggested", take_suggestion)
                 {
                    tip = "Tick every module, op and effect item the last build says the game can leave out",
                 },
                 new Button("Clear", () =>
                 {
                    chosen.Clear();
                    refresh();
                 })
                 {
                    tip = "Exclude nothing",
                 },
                 new Button("Save", () => attempt(save))
                 {
                    tip = "Write the game's exclusion manifest; the next build checks it and leaves out its modules",
                 }));
   }

   private List<Label> notes()
   {
      if (usage is null)
      {
         return problem is null ? [] : [new Label(problem, TextStyle.Warning)];
      }

      List<string> lines = [];

      try
      {
         lines.Add(ExclusionManifest.path_of(page.project!) is string path ? $"Manifest: {path}"
                      : $"The project names no manifest: Save creates {ExclusionManifest.DEFAULT_FILE}.");
      }
      catch (DocumentError e)
      {
         lines.Add(e.Message);
      }

      if (usage.suggestion is null)
      {
         lines.Add("The build wrote no suggestion: build the game with an engine that has the exclusion manifest.");
      }

      lines.Add(usage.listing is string listing ? $"GBA bytes from {Path.GetFileName(listing)}."
                   : "No GBA symbol listing in the folder: no bytes.");
      List<Label> shown = [new Label(string.Join('\n', lines))];

      if (usage.findings.Count > 0)
      {
         shown.Add(new Label("The last build's check:", TextStyle.Heading));
         shown.AddRange(usage.findings.Select(finding => new Label(
            $"{finding.level}: {finding.text}", finding.level switch
            {
               "error" => TextStyle.Error,
               "warning" => TextStyle.Warning,
               _ => TextStyle.Muted,
            })));
      }

      return shown;
   }

   private Table module_table()
   {
      return new Table(
         [new("Module"), new("Used by"), new("Game code"), new("GBA bytes"), new("Excluded", CellKind.Check)],
         modules.Select(IReadOnlyList<TableCell> (module) =>
         [
            module.name, string.Join(", ", module.used_by), module.is_called_by_code ? "yes" : "",
            module.gba_bytes?.ToString() ?? "", module_box(module),
         ]).ToList())
      {
         key = "modules", weight = 1, commit = (row, column, text) =>
         {
            if (column == MODULE_EXCLUDED)
            {
               tick(ExclusionManifest.MODULES, modules[row].name, text);
            }
         },
      };
   }

   private TableCell module_box(ModuleUsage module)
   {
      if (!module.is_excludable)
      {
         return new TableCell("") { enabled = false };
      }

      bool is_excluded = is_ticked(ExclusionManifest.MODULES, module.name);
      return new TableCell(is_excluded ? "true" : "false")
      {
         enabled = can_be_ticked(module, is_excluded || is_saved(ExclusionManifest.MODULES, module.name)),
         tip = module.is_suggested ? "the build says the game can leave it out"
            : module.is_called_by_code ? "the game's own code calls it"
            : module.used_by.Count > 0 ? "used: " + string.Join(", ", module.used_by)
            : "the build does not offer it",
      };
   }

   private Column effect_list()
   {
      List<ItemUsage> shown = filter.kept(effect_items, item => is_saved(item.list, item.name));
      int kind = filter.kind is null ? 0 : Array.IndexOf(kind_choices, filter.kind);
      int state = filter.state is null ? 0
         : EffectItemFilter.states.Select(one => one.state).ToList().IndexOf(filter.state) + 1;
      return new Column(
         new TextField(null, filter.text, text => set_filter(filter with { text = text }))
         {
            key = "effect name", placeholder = "Filter by name", live = true,
            tip = "Show the effect items whose name contains this",
         },
         new Row(new Choice(null, kind_choices, kind,
                            i => set_filter(filter with { kind = i <= 0 ? null : kind_choices[i] }))
                 {
                    key = "effect kind", tip = "Show one kind of effect item: ops, reads or hooks",
                 },
                 new Choice(null, state_choices, state, i => set_filter(
                    filter with { state = i <= 0 ? null : EffectItemFilter.states[i - 1].state }))
                 {
                    key = "effect state",
                    tip = "Show the items the logic uses, does not use, the manifest excludes, or the build offers " +
                          "to exclude",
                 },
                 new Choice(null, order_choices, order, i =>
                 {
                    order = Math.Max(i, 0);
                    refresh();
                 })
                 {
                    key = "effect order", tip = "The order of the items",
                 },
                 new Label($"{shown.Count} of {effect_items.Count}") { key = "effect count" }),
         item_table("effects", "Effect item", sorted(shown), true))
      {
         weight = 1,
      };
   }

   private void set_filter(EffectItemFilter changed)
   {
      filter = changed;
      refresh();
   }

   /// <summary>Items in the order chosen; those alike stay in the engine's.</summary>
   private List<ItemUsage> sorted(List<ItemUsage> items)
   {
      return order switch
      {
         1 => items.OrderBy(item => item.name, StringComparer.OrdinalIgnoreCase).ToList(),
         2 => items.OrderBy(ExclusionManifest.kind_of, StringComparer.Ordinal).ToList(),
         3 => items.OrderByDescending(item => item.uses).ToList(),
         4 => items.OrderByDescending(item => item.is_core).ToList(),
         5 => items.OrderByDescending(item => is_ticked(item.list, item.name)).ToList(),
         _ => items,
      };
   }

   private Table item_table(string key, string heading, List<ItemUsage> items, bool has_kinds = false)
   {
      List<TableColumn> columns = has_kinds
         ? [new(heading), new("Kind"), new("Uses"), new("Core"), new("Excluded", CellKind.Check)]
         : [new(heading), new("Emitted"), new("Excluded", CellKind.Check)];
      return new Table(columns, items.Select(IReadOnlyList<TableCell> (item) =>
      {
         string uses = item.uses > 0 || has_kinds ? item.uses.ToString() : "";
         bool is_excluded = is_ticked(item.list, item.name);
         TableCell box = new(is_excluded ? "true" : "false")
         {
            enabled = item.uses == 0 || is_excluded || is_saved(item.list, item.name),
            tip = (has_kinds, item.uses > 0) switch
            {
               (true, true) => "the game's battle logic uses it",
               (true, false) => "no effect program uses it",
               (false, true) => "the game's scripts emit it",
               (false, false) => "no script emits it",
            },
         };
         return has_kinds
            ? [item.name, ExclusionManifest.kind_of(item), uses, core_cell(item), box]
            : [item.name, uses, box];
      }).ToList())
      {
         key = key, weight = 1, commit = (row, column, text) =>
         {
            if (column == (has_kinds ? EFFECT_EXCLUDED : OP_EXCLUDED))
            {
               tick(items[row].list, items[row].name, text);
            }
         },
      };
   }

   private static TableCell core_cell(ItemUsage item)
   {
      return new TableCell(item.is_core ? "core" : "")
      {
         tip = item.is_core
            ? "nearly every effect program needs it: only a game without effect logic leaves it out" : null,
      };
   }

   private bool is_ticked(string list, string name) => chosen.Contains((list, name));

   private bool is_saved(string list, string name) => ExclusionManifest.names(manifest, list).Contains(name);

   private void tick(string list, string name, string text)
   {
      if (text == "true")
      {
         chosen.Add((list, name));
      }
      else
      {
         chosen.Remove((list, name));
      }

      refresh();
   }

   private void read()
   {
      load();
      refresh();
   }

   private void load()
   {
      read_for = page.project;
      usage = null;
      manifest = null;
      problem = null;
      modules = [];
      script_ops = [];
      effect_items = [];
      chosen.Clear();

      try
      {
         Document project = page.project ?? throw new DocumentError("open a project to see its build usage");
         manifest = ExclusionManifest.of(project);
         BuildFolder folder = page.build_folder.folder ??
                              throw new DocumentError("choose the build folder that built the game");
         BuildUsage found = BuildUsage.read(folder.path, project);
         modules = found.modules();
         script_ops = found.script_ops();
         effect_items = found.effect_items();
         usage = found;
         choose(manifest);
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException or
                                     System.Text.Json.JsonException)
      {
         problem = e.Message;
      }
   }

   /// <summary>Ticks what a manifest leaves out, of the things that can be.</summary>
   private void choose(JsonObject? from)
   {
      chosen.Clear();
      choose_in(ExclusionManifest.MODULES, modules.Where(module => module.is_excludable).Select(module => module.name));
      choose_in(ExclusionManifest.SCRIPT_OPS, script_ops.Select(op => op.name));

      foreach (EffectList list in ExclusionManifest.effect_lists)
      {
         choose_in(list.key, list.names());
      }

      void choose_in(string list, IEnumerable<string> names)
      {
         chosen.UnionWith(names.Intersect(ExclusionManifest.names(from, list)).Select(name => (list, name)));
      }
   }

   private void take_suggestion()
   {
      if (usage?.suggestion is JsonObject suggestion)
      {
         choose(suggestion);
         refresh();
      }
      else
      {
         say("Exclude all suggested: the build folder has no suggestion for this game");
      }
   }

   private void save()
   {
      if (usage is null)
      {
         throw new DocumentError("Save: read a build folder that built the game first");
      }

      Dictionary<string, IReadOnlyList<string>> picked = new()
      {
         [ExclusionManifest.MODULES] = modules.Select(module => module.name)
                                              .Where(name => is_ticked(ExclusionManifest.MODULES, name)).ToList(),
         [ExclusionManifest.SCRIPT_OPS] = script_ops.Select(op => op.name)
                                       .Where(name => is_ticked(ExclusionManifest.SCRIPT_OPS, name)).ToList(),
      };

      foreach (EffectList list in ExclusionManifest.effect_lists)
      {
         picked[list.key] = list.names().Where(name => is_ticked(list.key, name)).ToList();
      }

      JsonObject made = usage.manifest(picked, manifest);
      (string path, bool is_added) = ExclusionManifest.save(page.project!, made);
      manifest = made;
      say($"Wrote {Path.GetFileName(path)}: {picked[ExclusionManifest.MODULES].Count} modules, " +
          $"{picked[ExclusionManifest.SCRIPT_OPS].Count} script ops, " +
          $"{ExclusionManifest.effect_lists.Sum(list => picked[list.key].Count)} effect items excluded" +
          (is_added ? "; the project now names it (save the project)" : "") + " - the next build checks it");
   }

   private async Task browse()
   {
      if (await host.open_folder("Build folder") is string path)
      {
         page.build_folder.use(path);
      }
   }
}
