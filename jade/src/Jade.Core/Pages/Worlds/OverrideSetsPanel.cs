using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Panels;
using Jade.Core.Worlds;

namespace Jade.Core.Pages;

/// <summary>The Override sets tab: named changes of a map's cells that scripts apply.</summary>
public sealed class OverrideSetsPanel : MapTabPanel
{
   private const string NOTHING = "(nothing)";
   private const long DEFAULT_VALUE = 1;
   private const double LIST_WIDTH = 300;
   private const double PREVIEW_ZOOM = 3;

   private static readonly string[] kinds = [OverrideSets.UNTIL_LEFT, OverrideSets.FLAG, OverrideSets.VARIABLE];

   private static readonly string[] kind_labels =
      ["until the map is left", "through a flag", "through a variable"];

   private static readonly TableColumn[] cell_columns =
      [new("", CellKind.Check), new("Cell"), new("Layer"), new("Shows")];

   private readonly OverrideChoice choice;
   private readonly HashSet<int> picked_cells = [];
   private bool is_applied = true;

   /// <summary>Creates the tab.</summary>
   /// <param name="page">The page it is on.</param>
   /// <param name="additions">Where it adds its map tool, overlay, hover text and check.</param>
   public OverrideSetsPanel(WorldPage page, MapAdditions additions) : base(page)
   {
      choice = new OverrideChoice();
      additions.tools.Add(new OverrideTool(choice));
      additions.overlays.Add(choice.overlay);
      additions.hover_texts.Add(OverrideChoice.hover_text);
      additions.checks.Add(OverrideSets.notices);
   }

   /// <inheritdoc/>
   public override string id => "overrides";

   /// <inheritdoc/>
   public override string title => "Override sets";

   /// <inheritdoc/>
   protected override void map_changed()
   {
      choice.set = null;
      picked_cells.Clear();
   }

   /// <inheritdoc/>
   protected override Node view(World open)
   {
      if (map is not Document document)
      {
         return new Column(map_row(open), new Label("This world has no map to show."));
      }

      List<JsonObject> sets = OverrideSets.sets(document.data);
      List<string> names = OverrideSets.names(document.data);

      if (choice.map != map_name || choice.set is null || !names.Contains(choice.set))
      {
         (choice.map, choice.set) = (map_name, names.FirstOrDefault());
         picked_cells.Clear();
      }

      int layers = document.data.array("layers")?.Count ?? 0;
      choice.layer = Math.Clamp(choice.layer, 0, Math.Max(0, layers - 1));
      JsonObject? set = choice.set is string name ? OverrideSets.find(document.data, name) : null;
      return new Column(map_row(open), new Split(
         true,
         new Column(new Label("Sets (scripts: override apply NAME; / override clear NAME;)"),
                    FormParts.list("sets", sets.Select(entry), choice.set, pick_set),
                    new Row(new Button("Add...", () => attempt(add))
                            {
                               tip = "A new set, with the map's first painted cell (paint its cells with the " +
                                     "Override " +
                                     "sets map tool)",
                            },
                            new Button("Rename...", () => attempt(rename))
                            {
                               tip = "Scripts naming it follow (saved at once)",
                            },
                            new Button("Remove", remove) { tip = "Refused while scripts name it" }))
         {
            width = LIST_WIDTH,
         },
         form(open, document, set, layers), preview(open, set))
      {
         weight = 1,
      });
   }

   private static ListEntry entry(JsonObject set)
   {
      Persistence lasts = OverrideSets.persistence(set);
      string value = lasts.value is null ? "" : $"={Rules.text_of(lasts.value)}";
      string how = lasts.kind == OverrideSets.UNTIL_LEFT ? "" : $" ({lasts.name}{value})";
      string name = Rules.text_of(set.get("name"));
      return new ListEntry(name, $"{name}: {set.array("cells")?.Count ?? 0} cell(s){how}");
   }

   private Column form(World open, Document document, JsonObject? set, int layers)
   {
      Persistence lasts = set is null ? new Persistence(OverrideSets.UNTIL_LEFT) : OverrideSets.persistence(set);
      ScriptNames? names = open.names().value;
      IReadOnlyList<string> offered = lasts.kind == OverrideSets.FLAG ? names?.flags ?? []
                                                                      : names?.variables.Keys.ToList() ?? [];
      List<string> metatiles = [NOTHING, .. MapDictionary.names(document.data, open.metatile_names)];
      return new Column(
         new Choice("Lasts", kind_labels, Array.IndexOf(kinds, lasts.kind), i => set_kind(lasts, kinds[i], names))
         {
            enabled = set is not null,
         },
         FormParts.named("Flag / variable", lasts.name, offered, text => set_lasting(lasts with { name = text })) with
         {
            enabled = set is not null && lasts.kind != OverrideSets.UNTIL_LEFT,
         },
         new NumberField("Value", lasts.value is long value ? value : DEFAULT_VALUE, short.MinValue, short.MaxValue,
                         n => set_lasting(lasts with { value = (long)n }))
         {
            enabled = lasts.kind == OverrideSets.VARIABLE,
         },
         FormParts.number("Paint on layer", (long)choice.layer, 0, Math.Max(0, layers - 1), n =>
         {
            choice.layer = n;
            refresh();
         }),
         Choice.of("Paint metatile", metatiles, choice.metatile ?? NOTHING, text =>
         {
            choice.metatile = text == NOTHING ? null : text;
            refresh();
         }),
         new Table(cell_columns, (set?.array("cells")?.objects() ?? []).Select(cell_row).ToList())
         {
            key = "cells", weight = 1, commit = (row, _, text) => tick(row, text == "true"),
            select = (row, _) => tick(row, !picked_cells.Contains(row)),
         },
         new Row(new Button("Take out", take_out) { tip = "Take the chosen cells out of the set" },
                 new Button("Repaint", repaint)
                 {
                    tip = "The chosen cells show the paint metatile on the paint layer",
                 }))
      {
         weight = 1,
      };
   }

   private IReadOnlyList<TableCell> cell_row(JsonObject cell, int index)
   {
      string at = Cells.of(cell.get("cell")) is Cell found ? $"{found.x},{found.y}" : "?,?";
      return [picked_cells.Contains(index) ? "true" : "false", at, $"{cell.integer("layer", 0)}", shown(cell, NOTHING)];
   }

   /// <summary>What a cell of a set shows.</summary>
   private static string shown(JsonObject cell, string nothing)
   {
      return cell.get("entries") is object entries ? $"entries {JsonText.repr(entries)}"
                                                   : cell.text("metatile") ?? nothing;
   }

   private Column preview(World open, JsonObject? set)
   {
      PixelImage? picture = set is null ? null : OverrideSets.render(open, map_name!, choice.set!, is_applied);
      List<MapNotice> notices = set is null ? [] : OverrideSets.notices(open, map_name!);
      return new Column(
         new Check("Applied (as after `override apply`)", is_applied, on =>
         {
            is_applied = on;
            refresh();
         }),
         picture is null
            ? null
            : new Scroll(new Canvas(picture.w, picture.h, picture, () => picture)
            {
               key = "preview", zoom = PREVIEW_ZOOM,
            }) { weight = 1 },
         FormParts.problem(string.Join('\n', notices.Select(n => n.message)),
                           notices.Any(n => n.is_error) ? TextStyle.Error : TextStyle.Warning))
      {
         weight = 1,
      };
   }

   // -- the sets --------------------------------------------------------------------------------------------------

   private void pick_set(string name)
   {
      choice.set = name;
      picked_cells.Clear();
      refresh();
   }

   private async Task add()
   {
      if (map is not Document document)
      {
         explain("Add override set", "map");
         return;
      }

      if ((await host.ask_text("Add override set", "Name (unique in the world):"))?.Trim() is not { Length: > 0 } name)
      {
         return;
      }

      Cell first = Cells.of(document.data.array("chunks")?.objects().FirstOrDefault()?.get("at")) ?? new Cell(0, 0);
      Cell cell = new(first.x * MapFormat.CHUNK, first.y * MapFormat.CHUNK);

      if (edit_map("Add override set",
                   _ => OverrideSets.add(world!, map_name!, name, cell, choice.layer, choice.metatile)))
      {
         pick_set(name);
      }
   }

   private async Task rename()
   {
      if (choice.set is not string old)
      {
         explain("Rename override set", "override set");
         return;
      }

      if ((await host.ask_text("Rename override set", "New name:", old))?.Trim() is not { Length: > 0 } name)
      {
         return;
      }

      List<string> files = [];

      if (edit_map("Rename override set", _ => files = OverrideSets.rename(world!, map_name!, old, name)))
      {
         pick_set(name);
         say($"Override set {old} is {name}" + (files.Count > 0 ? $"; {files.Count} script file(s) rewritten" : ""));
      }
   }

   private void remove()
   {
      if (choice.set is not string name)
      {
         explain("Remove override set", "override set");
      }
      else if (edit_map("Remove override set", _ => OverrideSets.remove(world!, map_name!, name)))
      {
         map_changed();
         refresh();
      }
   }

   private void set_kind(Persistence lasts, string kind, ScriptNames? names)
   {
      // A flag's name is no variable's: the first one there is stands in until one is picked.
      string? name = kind == lasts.kind ? lasts.name
                   : kind == OverrideSets.FLAG ? names?.flags.FirstOrDefault()
                   : kind == OverrideSets.VARIABLE ? names?.variables.Keys.FirstOrDefault() : null;

      if (kind != OverrideSets.UNTIL_LEFT && name is null)
      {
         say($"Override set persistence: the scripts have no {(kind == OverrideSets.FLAG ? "flag" : "variable")}");
         refresh();
         return;
      }

      set_lasting(new Persistence(kind, name, kind == OverrideSets.VARIABLE ? lasts.value ?? DEFAULT_VALUE : null));
   }

   private void set_lasting(Persistence lasts)
   {
      if (choice.set is string name && !(lasts.kind != OverrideSets.UNTIL_LEFT && string.IsNullOrEmpty(lasts.name)))
      {
         edit_map("Override set persistence", data => OverrideSets.set_persistence(data, name, lasts));
      }
      else
      {
         refresh();
      }
   }

   // -- their cells ----------------------------------------------------------------------------------------------

   private void tick(int row, bool on)
   {
      if (row >= 0 && (on ? picked_cells.Add(row) : picked_cells.Remove(row)))
      {
         refresh();
      }
   }

   private List<(Cell cell, int layer)> chosen_cells(string action)
   {
      List<JsonObject> cells = map is Document document && choice.set is string name
         ? OverrideSets.cells(document.data, name)
         : [];
      List<(Cell, int)> chosen = picked_cells.Order().Where(i => i < cells.Count)
         .Select(i => (Cells.of(cells[i].get("cell")) ?? default, (int)cells[i].integer("layer", 0))).ToList();

      if (chosen.Count == 0)
      {
         explain(action, "cell");
      }

      picked_cells.Clear();
      return chosen;
   }

   private void take_out()
   {
      if (chosen_cells("Take out") is { Count: > 0 } chosen)
      {
         edit_map("Erase override cells", data =>
         {
            foreach ((Cell cell, int layer) in chosen)
            {
               OverrideSets.erase(data, choice.set!, [cell], layer);
            }
         });
      }
   }

   private void repaint()
   {
      if (chosen_cells("Repaint") is { Count: > 0 } chosen)
      {
         edit_map("Paint override cells", data =>
         {
            foreach ((Cell cell, int layer) in chosen)
            {
               OverrideSets.paint(data, choice.set!, [cell], choice.layer, choice.metatile);

               if (layer != choice.layer)
               {
                  OverrideSets.erase(data, choice.set!, [cell], layer);
               }
            }
         });
      }
   }
}
