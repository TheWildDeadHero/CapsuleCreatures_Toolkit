using Jade.Core.Compilers.Effects;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Battles;

/// <summary>The names of a battle's lists, by number.</summary>
internal sealed class BattleNames
{
   private readonly JsonObject lists = [];

   /// <summary>The names of the messages; null is a message the battle doesn't have.</summary>
   public required IReadOnlyList<string?> messages { get; init; }

   /// <summary>The names of a list; none for a list that isn't there.</summary>
   public IReadOnlyList<string> this[string key]
   {
      get => (lists.array(key) ?? []).Cast<string>().ToList();
      set => lists[key] = new JsonArray(value);
   }

   /// <summary>Whether there is a list.</summary>
   public bool has(string key) => lists.ContainsKey(key);

   /// <summary>Sets a list of names with the numbers of what they take; null is an ambiguous name.</summary>
   public void set_slots(string key, IEnumerable<KeyValuePair<string, int?>> slots)
   {
      lists[key] = new JsonArray(slots.Select(
         one => new JsonObject { ["name"] = one.Key, ["input"] = one.Value is int input ? (long)input : null }));
   }

   /// <summary>The names point handlers of manifests can use.</summary>
   /// <param name="stages">The names of the stages.</param>
   public EffectCatalog point_catalog(IReadOnlyList<string> stages)
   {
      return new EffectCatalog(chosen([
         "types", "categories", "statuses", "weathers", "moves", "items", "passives", "species", "stats", "move_flags",
         "volatiles", "side_conditions", "field_conditions", "tags", "species_fields",
      ], stages));
   }

   /// <summary>Some lists for a catalog, with the stages.</summary>
   public JsonObject chosen(IEnumerable<string> keys, IReadOnlyList<string> stages)
   {
      JsonObject found = [];

      foreach (string key in keys)
      {
         found[key] = lists.array(key) ?? [];
      }

      found["stages"] = new JsonArray(stages);
      return found;
   }
}
