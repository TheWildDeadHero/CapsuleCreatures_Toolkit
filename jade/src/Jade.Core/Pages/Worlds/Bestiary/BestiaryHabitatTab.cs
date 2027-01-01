using Jade.Core.Bestiaries;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>Where each entry's species is met, as a table and on the maps, and the rarity tiers.</summary>
internal sealed class BestiaryHabitatTab : BestiaryTab
{
   private const string AREAS = "areas";
   private const string MAP = "map";
   private const string TIERS = "tiers";
   private const string LEVELS = "levels";
   private const int OVERRIDE_COLUMN = 2;
   private const string NO_CHANGE = "-";
   private const string ADD = "add";
   private const string TAKE_OUT = "take out";

   private static readonly TableColumn[] columns =
   [
      new("Area"), new("Computed from the tables"),
      new("Override", CellKind.Choice) { options = [NO_CHANGE, ADD, TAKE_OUT] },
      new("In the habitat"), new("Rarity"),
   ];

   private static readonly TableColumn[] level_columns =
      [new("Level"), new("Name"), new("Lives there"), new("Areas under it")];

   private readonly BestiaryTiers tiers;
   private readonly HabitatMap map;
   private string? chosen;
   private string shown_view = AREAS;

   /// <summary>Creates it.</summary>
   /// <param name="panel">The panel it is on.</param>
   public BestiaryHabitatTab(BestiaryPanel panel) : base(panel, "habitat", "Habitat")
   {
      tiers = new BestiaryTiers(panel);
      map = new HabitatMap(panel);
   }

   /// <inheritdoc/>
   public override void stop() => map.stop();

   /// <inheritdoc/>
   public override Node view(Bestiary bestiary)
   {
      chosen = choice_of(chosen, bestiary.entry_keys);
      HabitatView? habitat = chosen is null ? null : bestiary.habitat(chosen);
      return panes(
         new Column(new Label("Entries"), FormParts.list("habitat entries", entry_list(bestiary), chosen, key =>
         {
            chosen = key;
            panel.refresh();
         })),
         new Column(
            new Tabs([new Tab(AREAS, "Areas"), new Tab(MAP, "Map"), new Tab(TIERS, "Tiers"),
                      new Tab(LEVELS, "By level")], shown_view, show_view,
                     shown_view switch
                     {
                        MAP => map.view(bestiary, chosen, habitat),
                        TIERS => tiers.view(bestiary),
                        LEVELS => by_level(bestiary),
                        _ => areas(bestiary, habitat),
                     })
            {
               key = "habitat views", weight = 1,
            },
            note(bestiary, habitat)));
   }

   /// <summary>The habitat by the levels of the world's worlds tree.</summary>
   private Column by_level(Bestiary bestiary)
   {
      List<HabitatLevel> levels = chosen is null ? [] : bestiary.habitat_levels(chosen);
      return new Column(
         new Table(level_columns, [.. levels.Select(level => new TableCell[]
         {
            level.kind, level.name, level.is_lived_in ? "yes" : "", string.Join(", ", level.areas),
         })])
         {
            key = "habitat levels", weight = 1,
         },
         levels.Count > 0
            ? null
            : new Label("The world has no worlds tree (World page > Regions), or the entry has no habitat to roll up.",
                        TextStyle.Muted) { key = "levels note" })
      {
         weight = 1,
      };
   }

   private void show_view(string id)
   {
      map.stop();
      shown_view = id;
      panel.refresh();
   }

   private Label? note(Bestiary bestiary, HabitatView? habitat)
   {
      return chosen is null || habitat is not null ? null
           : bestiary.function(BestiaryFormat.HABITAT) is null
              ? new Label("The bestiary declares no habitat function (Add habitat function above the tabs).",
                          TextStyle.Muted) { key = "note" }
              : new Label($"Not computed: {bestiary.compile().error}", TextStyle.Error) { key = "note" };
   }

   private Column areas(Bestiary bestiary, HabitatView? habitat)
   {
      List<string> names = habitat is null ? [] : bestiary.area_names;
      HashSet<string> final = [.. habitat?.areas.Select(row => row.area) ?? []];
      return new Column(
         new Label("Areas: the methods and conditions the world's encounter tables give, the entry's override (add: " +
                   "gifts, events, roaming; take out), the result and each method's spawn-rarity tier and share"),
         new Table(columns, [.. names.Select(area => row_of(area, habitat!, final))])
         {
            key = "habitat", weight = 1,
            commit = (row, column, text) =>
            {
               if (column == OVERRIDE_COLUMN && row < names.Count)
               {
                  set_override(names[row], text);
               }
            },
         },
         new Check("Hidden (the game shows the habitat as unknown)", habitat?.is_hidden == true,
                   hide) { key = "hidden" },
         habitat is null ? null : new Label(result(bestiary, habitat, final)) { key = "result" })
      {
         weight = 1,
      };
   }

   private static List<TableCell> row_of(string area, HabitatView habitat, HashSet<string> final)
   {
      HabitatRow? found = habitat.computed.FirstOrDefault(row => row.area == area);
      return
      [
         area, found is null ? "" : string.Join(", ", found.methods) + needs(found),
         habitat.added.Contains(area) ? ADD : habitat.removed.Contains(area) ? TAKE_OUT : NO_CHANGE,
         final.Contains(area) ? "yes" : "", found is null ? "" : rarity(found),
      ];
   }

   private static string needs(HabitatRow row)
   {
      return row.conditions.Count > 0 ? $"; requires {string.Join(", ", row.conditions)}" : "";
   }

   private static string rarity(HabitatRow row)
   {
      return string.Join(", ", row.methods.Zip(row.shares, (method, share) => (method, share)).Select(
         (m, i) => $"{m.method}: {(row.tiers.Count > 0 ? $"{row.tiers[i]} " : "")}{BestiaryTexts.percent(m.share)}"));
   }

   private static string in_words(HabitatRow row)
   {
      string how =
         string.Join(", ", row.methods.Select((m, i) => m + (row.tiers.Count > 0 ? $": {row.tiers[i]}" : "")));
      return $"{row.area} ({(how.Length > 0 ? how : "added")}{needs(row)})";
   }

   private static string result(Bestiary bestiary, HabitatView habitat, HashSet<string> final)
   {
      if (habitat.is_hidden)
      {
         return "Habitat: hidden";
      }

      List<string> maps = bestiary.areas.Where(area => final.Contains(text_of(area, "name")))
                                        .SelectMany(Bestiary.maps_of).Distinct().ToList();
      return $"Habitat: {(habitat.areas.Count > 0 ? string.Join(", ", habitat.areas.Select(in_words)) : "none")}" +
             (maps.Count > 0 ? $"\nMaps: {string.Join(", ", maps)}" : "");
   }

   private void set_override(string area, string change)
   {
      change_chosen("Habitat override", "entry", chosen, (b, key) => b.change_habitat(
         key, change == ADD ? [area] : [], change == TAKE_OUT ? [area] : [], change == NO_CHANGE ? [area] : []));
   }

   private void hide(bool on)
   {
      if (!change_chosen("Hidden habitat", "entry", chosen, (b, key) => b.change_habitat(key, hidden: on)))
      {
         panel.refresh();
      }
   }
}
