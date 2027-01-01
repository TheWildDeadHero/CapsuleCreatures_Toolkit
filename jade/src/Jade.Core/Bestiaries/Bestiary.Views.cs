using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Bestiaries;

/// <summary>An area of an entry's habitat, with names.</summary>
/// <param name="area">The area.</param>
/// <param name="methods">The ways the species is met there; none: the entry adds the area.</param>
/// <param name="conditions">What every one of its places needs.</param>
/// <param name="tiers">The tier of each method; empty without tiers.</param>
/// <param name="shares">The best share by each method.</param>
public sealed record HabitatRow(string area, IReadOnlyList<string> methods, IReadOnlyList<string> conditions,
                                IReadOnlyList<string> tiers,
                                IReadOnlyList<Compilers.Fraction> shares);

/// <summary>An entry's habitat, with names.</summary>
/// <param name="computed">What the encounters give.</param>
/// <param name="areas">The same with the entry's changes.</param>
/// <param name="added">The areas it adds.</param>
/// <param name="removed">Those it takes out.</param>
/// <param name="is_hidden">Whether the game shows it as unknown.</param>
public sealed record HabitatView(IReadOnlyList<HabitatRow> computed, IReadOnlyList<HabitatRow> areas,
                                 IReadOnlyList<string> added, IReadOnlyList<string> removed, bool is_hidden);

/// <summary>A level of the worlds tree as an entry's habitat has it.</summary>
/// <param name="kind">"world", "region" or "subregion".</param>
/// <param name="name">Its name.</param>
/// <param name="is_lived_in">Whether an area of the habitat lies in it.</param>
/// <param name="areas">The areas that lie in it; one that spans subregions lies in their region only.</param>
public sealed record HabitatLevel(string kind, string name, bool is_lived_in, IReadOnlyList<string> areas);

/// <summary>How far an entry is with a research task.</summary>
/// <param name="task">The task.</param>
/// <param name="counter">Its counter.</param>
/// <param name="value">The counter's value.</param>
/// <param name="reached">The steps reached.</param>
/// <param name="steps">The steps there are.</param>
/// <param name="points">The points they give.</param>
public sealed record TaskProgress(string task, string counter, long value, int reached, int steps, long points);

/// <summary>An entry's research.</summary>
/// <param name="tasks">Its tasks.</param>
/// <param name="points">All its points.</param>
/// <param name="level">The level they reach.</param>
/// <param name="levels">The levels there are.</param>
public sealed record ResearchView(IReadOnlyList<TaskProgress> tasks, long points, int level, int levels);

/// <content>What the compiled bestiary says of an entry.</content>
public sealed partial class Bestiary
{
   private const string UNSEEN = "unseen";
   private const string CAUGHT = "caught";

   /// <summary>What a player can know of an entry.</summary>
   public static IReadOnlyList<string> dex_states { get; } = [UNSEEN, "seen", CAUGHT];

   /// <summary>An entry's habitat, or null when there is none or the bestiary doesn't compile.</summary>
   public HabitatView? habitat(string key)
   {
      if (compile().value is not CompiledBestiary { habitat: BestiaryHabitat all } result)
      {
         return null;
      }

      EntryHabitat found = all.entries[result.position(key)];

      List<HabitatRow> named(IReadOnlyList<HabitatPlace> places)
      {
         return places.Select(place => new HabitatRow(
            result.areas[place.area].name, chosen(all.methods, place.methods), chosen(all.conditions, place.conditions),
            place.tiers.Select(tier => all.tiers[tier]).ToList(), place.shares)).ToList();
      }

      List<string> areas(IReadOnlyList<int>? numbers) =>
         numbers?.Select(area => result.areas[area].name).ToList() ?? [];

      return new HabitatView(named(found.computed), named(found.places), areas(found.changes?.added),
                             areas(found.changes?.removed), found.is_hidden);
   }

   /// <summary>
   /// An entry's habitat by the levels of the world's worlds tree, the worlds first, then the regions, then the
   /// subregions; empty without a tree or a habitat.
   /// </summary>
   public List<HabitatLevel> habitat_levels(string key)
   {
      if (habitat(key) is not HabitatView view || compile().value is not { places: BestiaryPlaces places } result)
      {
         return [];
      }

      HashSet<string> lived_in = view.is_hidden ? [] : [.. view.areas.Select(row => row.area)];
      return places.levels.Select(level =>
      {
         List<string> inside = result.areas.Where((_, i) => places.areas[i]?.is_in(level) == true)
                                           .Select(area => area.name).ToList();
         return new HabitatLevel(level.kind, level.name, inside.Any(lived_in.Contains), inside);
      }).ToList();
   }

   /// <summary>What the level of the world's worlds tree each area lies in is called; areas without maps are left out.
   /// </summary>
   public OrderedDictionary<string, string> area_places()
   {
      OrderedDictionary<string, string> found = [];

      if (compile().value is { places: BestiaryPlaces places } result)
      {
         foreach ((int i, BestiaryArea area) in result.areas.Index())
         {
            if (places.areas[i] is AreaPlace place)
            {
               found[area.name] = place.label;
            }
         }
      }

      return found;
   }

   /// <summary>The areas of an entry's habitat with its most common tier there, or null without one.</summary>
   public OrderedDictionary<string, int?> area_tiers(string key)
   {
      OrderedDictionary<string, int?> tiers = [];

      if (compile().value is CompiledBestiary { habitat: BestiaryHabitat all } result)
      {
         foreach (HabitatPlace place in all.entries[result.position(key)].places)
         {
            tiers[result.areas[place.area].name] = place.tiers.Count > 0 ? place.tiers.Min() : null;
         }
      }

      return tiers;
   }

   /// <summary>The maps of an entry's habitat with its most common tier among the areas each is in.</summary>
   public OrderedDictionary<string, int?> map_tiers(string key)
   {
      OrderedDictionary<string, int?> of_areas = area_tiers(key);
      OrderedDictionary<string, int?> tiers = [];

      foreach (JsonObject area in areas)
      {
         if (of_areas.TryGetValue(area.text("name") ?? "", out int? tier))
         {
            foreach (string map in maps_of(area))
            {
               int? known = tiers.GetValueOrDefault(map);
               tiers[map] = tier is null ? known : known is null ? tier : Math.Min(known.Value, tier.Value);
            }
         }
      }

      return tiers;
   }

   /// <summary>What an entry's species holds without an owner, or null when that isn't known.</summary>
   public IReadOnlyList<EntryItem>? held_items(string key)
   {
      return compile().value is { held_items: BestiaryHeldItems held } result ? held.entries[result.position(key)]
                                                                              : null;
   }

   /// <summary>The outcomes of the held items' draw.</summary>
   public int held_item_outcomes => compile().value?.held_items?.out_of ?? 1;

   /// <summary>Which parameters and functions an entry shows.</summary>
   /// <param name="state">What the player knows, one of <see cref="dex_states"/>.</param>
   /// <param name="counters">The counters by name.</param>
   /// <param name="key">The entry whose research counts, or null for that of any.</param>
   public List<(string name, bool shows)> reveal_preview(string state, IReadOnlyDictionary<string, long> counters,
                                                         string? key = null)
   {
      if (!dex_states.Contains(state))
      {
         throw new DocumentError(
            $"unknown dex state {JsonText.repr(state)} (one of {string.Join(", ", dex_states)})");
      }

      if (compile().value is not CompiledBestiary result)
      {
         return [];
      }

      Dictionary<int, long> values = numbered(result, counters);
      int level = result.research is BestiaryResearch research
         ? research.level(research.points(key is null ? -1 : result.position(key), values))
         : 0;
      EntryProgress progress = new(state != UNSEEN, state == CAUGHT, values, level);
      return result.parameters.Select((parameter, i) => (parameter.name, number: i))
                   .Concat(result.functions.Index().Where(f => f.Item.kind != BestiaryFormat.REVEAL)
                                 .Select(f => (f.Item.name, number: BestiaryFormat.FUNCTION_SUBJECT + f.Index)))
                   .Select(subject => (subject.name, result.reveal?.shows(subject.number, progress) != false))
                   .ToList();
   }

   /// <summary>An entry's research, or null when that isn't known.</summary>
   /// <param name="key">The entry.</param>
   /// <param name="counters">The counters by name.</param>
   public ResearchView? research_preview(string key, IReadOnlyDictionary<string, long> counters)
   {
      if (compile().value is not CompiledBestiary { research: BestiaryResearch research } result)
      {
         return null;
      }

      int entry = result.position(key);
      Dictionary<int, long> values = numbered(result, counters);
      List<TaskProgress> tasks = research.tasks.Where(task => task.is_for(entry)).Select(task =>
      {
         int reached = task.reached(entry, values);
         return new TaskProgress(task.name, task.counter_name, values.GetValueOrDefault(task.counter), reached,
                                 task.steps.Count, task.steps.Take(reached).Sum(step => step.points));
      }).ToList();
      long points = research.points(entry, values);
      return new ResearchView(tasks, points, research.level(points), research.levels.Count);
   }

   private static List<string> chosen(IReadOnlyList<string> names, uint mask)
   {
      return BestiaryFormat.bits_of(mask).Where(bit => bit < names.Count).Select(bit => names[bit]).ToList();
   }

   private static Dictionary<int, long> numbered(CompiledBestiary result, IReadOnlyDictionary<string, long> counters)
   {
      List<string> known = result.parameters.Select(parameter => parameter.name).ToList();
      List<string> unknown = counters.Keys.Except(known).Order(Text.PythonText.order).ToList();
      return unknown.Count == 0
         ? counters.ToDictionary(counter => known.IndexOf(counter.Key), counter => counter.Value)
         : throw new DocumentError($"no parameter {string.Join(", ", unknown.Select(JsonText.repr))}");
   }
}
