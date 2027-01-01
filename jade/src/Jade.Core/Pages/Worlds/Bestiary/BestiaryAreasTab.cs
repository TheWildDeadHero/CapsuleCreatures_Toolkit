using Jade.Core.Bestiaries;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The areas: groups of the world's maps.</summary>
/// <param name="panel">The panel it is on.</param>
internal sealed class BestiaryAreasTab(BestiaryPanel panel) : BestiaryTab(panel, "areas", "Areas")
{
   private string? chosen;

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      chosen = choice_of(chosen, bestiary.area_names);
      return panes(
         new Column(
            new Label("Areas (groups of the world's maps)"),
            FormParts.list("areas", bestiary.area_names.Select(name => new ListEntry(name, name)), chosen, name =>
            {
               chosen = name;
               panel.refresh();
            }),
            new Row(
            [
               new Button("Add", () => panel.start(add)) { key = "add area", tip = "A new area without maps" },
               new Button("Rename", () => panel.start(rename)) { key = "rename area",
                                                                tip = "Values and overrides follow" },
               new Button("Remove",
                          () => change_chosen("Remove area", "area", chosen, (b, name) => b.remove_area(name)))
               {
                  key = "remove area", tip = "Overrides drop it",
               },
               .. movers("area", by => change_chosen("Move area", "area", chosen, (b, name) => b.move_area(name, by))),
            ])
            {
               wraps = true,
            }),
         maps_of(bestiary));
   }

   private Column maps_of(Bestiary bestiary)
   {
      HashSet<string> ours = chosen is null ? [] : [.. Bestiary.maps_of(bestiary.area(chosen))];
      ILookup<string, string> areas = bestiary.areas_of_maps();
      List<string> unplaced = bestiary.unplaced_maps();

      ListEntry entry(string map)
      {
         bool is_unplaced = unplaced.Contains(map);
         List<string> others = areas[map].Where(area => area != chosen).ToList();
         return new ListEntry(map, map + (is_unplaced ? "  ! encounter tables, in no area" : ""))
         {
            ticked = ours.Contains(map), style = is_unplaced ? TextStyle.Warning : TextStyle.Normal,
            tip = others.Count > 0 ? $"also in {string.Join(", ", others)}" : null,
         };
      }

      return new Column(
         new Label("The chosen area's maps"),
         FormParts.list("area maps", bestiary.map_names.Select(entry), null, _ => { }) with
         {
            tick = set_map,
            tip = "Tick the maps of the chosen area. A map marked with ! has encounter tables but is in no area: its " +
                  "species are left out of every habitat",
         },
         unplaced.Count == 0
            ? null
            : new Label($"Maps with encounter tables in no area: {string.Join(", ", unplaced)}", TextStyle.Warning)
            {
               key = "unplaced",
            });
   }

   private void set_map(string map, bool on)
   {
      if (chosen is not string name)
      {
         panel.explain_missing("Area maps", "area");
         panel.refresh();
         return;
      }

      panel.change($"Area {name} maps", b => b.set_area_map(name, map, on));
   }

   private async Task add()
   {
      if (await ask("Add area", "Name of the new area:") is string name &&
          panel.change("Add area", b => b.add_area(name)))
      {
         chosen = name;
      }
   }

   private async Task rename()
   {
      if (chosen is not string old)
      {
         panel.explain_missing("Rename area", "area");
      }
      else if (await ask("Rename area", "New name:", old) is string name &&
               panel.change("Rename area", b => b.rename_area(old, name)))
      {
         chosen = name;
      }
   }
}
