using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Effects.EffectLimits;

namespace Jade.Core.Compilers.Effects;

/// <summary>The names effect logic can use, with their numbers.</summary>
internal sealed class EffectCatalog
{
   /// <summary>The lists of names, by their keys.</summary>
   public static readonly IReadOnlyList<string> LISTS = EffectRefs.words(
      """
      types categories statuses volatiles weathers side_conditions field_conditions moves items passives species stats
      stages move_flags tags texts messages cues roles species_fields move_fields points resources delayed_hits forms
      field_effects step_effects combine_methods combine_slots combine_items encounter_methods map_kinds battle_kinds
      times_of_day
      """);

   private readonly Dictionary<string, Dictionary<string, int>> ids = [];
   private readonly Dictionary<string, JsonArray> entries = [];
   private readonly Dictionary<(string kind, string name), JsonObject> texts = [];
   private readonly Dictionary<(string list, string name), long> turns = [];

   /// <summary>Numbers the names of some lists; one that is missing or null has none.</summary>
   /// <param name="structure">The lists by key: names, or objects with a "name".</param>
   public EffectCatalog(JsonObject? structure = null)
   {
      foreach (string key in LISTS)
      {
         if (structure?.get(key) is not object value)
         {
            continue;
         }

         JsonArray items = value as JsonArray ?? throw new EffectError($"structure: {key} must be a list");
         List<string> names = items.Select(item => item as string ?? (item as JsonObject)?.text("name") ??
            throw new EffectError($"structure: every {key} entry is a name or an object with \"name\"")).ToList();
         entries[key] = items;
         ids[key] = [];

         foreach ((int i, string name) in names.Index())
         {
            ids[key][name] = i;
         }
      }

      number_slots();
      EffectHooks.CONDITION_KINDS.ToList().ForEach(read_conditions);
      points = ids.ContainsKey("points") ? read_points() : EffectHooks.POINTS;

      foreach ((int i, object? role) in all("roles").Index())
      {
         string name = role as string ?? ((JsonObject)role!).text("name")!;
         roles[name] = (int)((role as JsonObject)?.integer("id", i) ?? i);

         if ((role as JsonObject)?.get("stored") is false)
         {
            unstored_roles.Add(name);
         }
      }
   }

   /// <summary>The numbers of the conditions' counters.</summary>
   public OrderedDictionary<string, int> counters { get; } = [];

   /// <summary>The numbers of the conditions' words.</summary>
   public OrderedDictionary<string, int> words { get; } = [];

   /// <summary>The points with their values.</summary>
   public OrderedDictionary<string, Bounds> points { get; }

   /// <summary>The numbers of the roles.</summary>
   public OrderedDictionary<string, int> roles { get; } = [];

   /// <summary>The roles that are computed on read.</summary>
   public HashSet<string> unstored_roles { get; } = [];

   /// <summary>Whether a list is stated.</summary>
   public bool has_list(string key) => ids.ContainsKey(key);

   /// <summary>A name's number, or null.</summary>
   public int? find(string key, string name)
   {
      return ids.TryGetValue(key, out Dictionary<string, int>? names)
         && names.TryGetValue(name, out int id) ? id : null;
   }

   /// <summary>The names of a list, by number.</summary>
   public IReadOnlyCollection<string> names_of(string key) =>
      ids.GetValueOrDefault(key)?.Keys ?? (IReadOnlyCollection<string>)[];

   /// <summary>The slots of combinations with the numbers of what they take; null: it is ambiguous.</summary>
   public OrderedDictionary<string, int?> slots_of(string key)
   {
      OrderedDictionary<string, int?> slots = [];

      foreach (JsonObject entry in all(key).objects())
      {
         slots[entry.text("name")!] = (int?)(entry.get("input") as long?);
      }

      return slots;
   }

   /// <summary>The number of a condition's own text, or null.</summary>
   public int? own_text(string kind, string owner, string name)
   {
      return texts.TryGetValue((kind, owner), out JsonObject? own) && own.get(name) is long id ? (int)id : null;
   }

   /// <summary>How long a condition lasts by itself; 0 when it doesn't say.</summary>
   public long turns_of(string list, string name) => turns.GetValueOrDefault((list, name));

   private JsonArray all(string key) => entries.GetValueOrDefault(key) ?? [];

   private void number_slots()
   {
      foreach (JsonObject one in all("volatiles").objects())
      {
         string name = one.text("name")!;

         if (Battles.Checks.is_true(one.get("counter")))
         {
            counters[name] = counters.Count;
         }

         if (Battles.Checks.is_true(one.get("word")))
         {
            words[name] = words.Count;
         }
      }

      if (counters.Count > MAX_COUNTERS || words.Count > MAX_WORDS)
      {
         throw new EffectError($"structure: at most {MAX_COUNTERS} volatile counters and {MAX_WORDS} words");
      }
   }

   private void read_conditions(string kind)
   {
      string key = EffectHooks.OWNER_KINDS[kind]!;

      foreach (JsonObject entry in all(key).objects())
      {
         string name = entry.text("name")!;
         string place = $"structure: {key} {JsonText.repr(name)}";

         if (entry.get("texts", new JsonObject()) is not JsonObject own ||
             own.Values.Any(id => id is not (long and >= 0 and <= MAX_ID16)))
         {
            throw new EffectError($"{place}: texts must map names to text ids");
         }

         texts[(kind, name)] = own;

         if (entry.ContainsKey("turns"))
         {
            turns[(key, name)] = entry["turns"] is long and >= 0 and <= MAX_ID8 and long given
               ? given
               : throw new EffectError($"{place}: turns must be 0-{MAX_ID8}");
         }
      }
   }

   private OrderedDictionary<string, Bounds> read_points()
   {
      OrderedDictionary<string, Bounds> found = [];

      foreach (object? entry in all("points"))
      {
         found[entry as string ?? ((JsonObject)entry!).text("name")!] =
            (entry as JsonObject)?.array("range") is [long low, long high]
               ? new Bounds(low, high)
               : new Bounds(0, U16_MAX);
      }

      return found;
   }
}
