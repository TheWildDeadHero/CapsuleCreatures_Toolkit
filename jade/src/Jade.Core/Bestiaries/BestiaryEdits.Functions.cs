using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Bestiaries;

/// <content>Edits of functions, the habitats' changes and the tiers.</content>
public static partial class BestiaryEdits
{
   private const string FUNCTIONS = "functions";
   private const string TIERS = "tiers";
   private const string LEAST = "min";
   private const string ADD = "add";
   private const string REMOVE = "remove";
   private const string HIDDEN = "hidden";

   /// <summary>The lists a new function of a kind starts with.</summary>
   private static readonly Dictionary<string, string[]> function_lists =
      new() { [REVEAL] = [RULES], [RESEARCH] = [TASKS, LEVELS] };

   /// <summary>Adds a function.</summary>
   public static void add_function(this Bestiary bestiary, string? function, string kind)
   {
      string name = clean(function, "function");
      JsonObject made = new() { [NAME] = name, ["kind"] = kind };

      foreach (string list in function_lists.GetValueOrDefault(kind) ?? [])
      {
         made[list] = new JsonArray();
      }

      bestiary.change($"Add function {name}", data => data.array_or_new(FUNCTIONS).Add(made));
   }

   /// <summary>Removes a function with every entry's value of it.</summary>
   /// <returns>How many values went.</returns>
   public static int remove_function(this Bestiary bestiary, string name)
   {
      function_named(bestiary, name);
      int count = 0;
      bestiary.change($"Remove function {name}", data =>
      {
         remove(data.array(FUNCTIONS), NAME, name);
         drop_subject(data, name);
         count = drop_values(data, name);
      });
      return count;
   }

   /// <summary>Renames a function; values and rules follow.</summary>
   /// <returns>How many values followed.</returns>
   public static int rename_function(this Bestiary bestiary, string old, string? new_name)
   {
      string name = clean(new_name, "function");
      function_named(bestiary, old);
      int count = 0;
      bestiary.change($"Rename function {old}", data =>
      {
         function_named(bestiary, old)[NAME] = name;
         rename_subject(data, old, name);
         count = rename_values(data, old, name);
      });
      return count;
   }

   private static JsonObject function_named(Bestiary bestiary, string name)
   {
      return bestiary.functions.Find(function => function.text(NAME) == name) ??
             throw new DocumentError($"no function {JsonText.repr(name)}");
   }

   // -- the habitat -----------------------------------------------------------------------------------------------

   /// <summary>What an entry changes of its habitat.</summary>
   public static (List<string> added, List<string> removed, bool is_hidden) habitat_changes(this Bestiary bestiary,
                                                                                            string key)
   {
      JsonObject? changes = bestiary.value(key, habitat_name(bestiary)) as JsonObject;
      return (changes?.array(ADD)?.OfType<string>().ToList() ?? [],
              changes?.array(REMOVE)?.OfType<string>().ToList() ?? [], Rules.is_set(changes?.get(HIDDEN)));
   }

   /// <summary>Changes what an entry changes of its habitat.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="key">The entry.</param>
   /// <param name="add">Areas it adds.</param>
   /// <param name="remove">Areas it takes out.</param>
   /// <param name="clear">Areas it leaves as computed.</param>
   /// <param name="hidden">Whether the habitat is hidden, or null to keep that.</param>
   public static void change_habitat(this Bestiary bestiary, string key, IReadOnlyList<string>? add = null,
                                     IReadOnlyList<string>? remove = null, IReadOnlyList<string>? clear = null,
                                     bool? hidden = null)
   {
      string habitat = habitat_name(bestiary);
      bestiary.entry(key);
      (List<string> added, List<string> removed, bool is_hidden) = bestiary.habitat_changes(key);
      List<string> all = [.. add ?? [], .. remove ?? [], .. clear ?? []];
      all.ForEach(area => bestiary.area(area));

      foreach (string area in add ?? [])
      {
         removed.RemoveAll(a => a == area);
         add_once(added, area);
      }

      foreach (string area in remove ?? [])
      {
         added.RemoveAll(a => a == area);
         add_once(removed, area);
      }

      added.RemoveAll(area => clear?.Contains(area) == true);
      removed.RemoveAll(area => clear?.Contains(area) == true);
      bestiary.change($"{key} habitat", data =>
      {
         values(data).child_or_new(key)[habitat] = new JsonObject
         {
            [ADD] = new JsonArray(added), [REMOVE] = new JsonArray(removed), [HIDDEN] = hidden ?? is_hidden,
         };
         tidy_override(data, key, habitat);
      });
   }

   private static void add_once(List<string> names, string name)
   {
      if (!names.Contains(name))
      {
         names.Add(name);
      }
   }

   private static string habitat_name(Bestiary bestiary)
   {
      return bestiary.function(HABITAT)?.text(NAME) ?? throw new DocumentError(
         "the bestiary declares no habitat function (`bestiary PROJECT function add habitat`)");
   }

   /// <summary>Drops what an entry's changes of its habitat no longer say.</summary>
   private static void tidy_override(JsonObject data, string key, string habitat)
   {
      if (values(data).child(key) is not JsonObject given || given.child(habitat) is not JsonObject changes)
      {
         return;
      }

      foreach (string list in new[] { ADD, REMOVE }.Where(list => !Rules.is_set(changes.get(list))))
      {
         changes.Remove(list);
      }

      if (changes.get(HIDDEN) is false)
      {
         changes.Remove(HIDDEN);
      }

      if (changes.Count == 0)
      {
         given.Remove(habitat);
      }

      tidy(data, key);
   }

   // -- tiers -----------------------------------------------------------------------------------------------------

   /// <summary>Adds a tier.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="tier">Its name.</param>
   /// <param name="least">Its least share.</param>
   /// <param name="index">Its place, or null for the end.</param>
   public static void add_tier(this Bestiary bestiary, string? tier, object least, int? index = null)
   {
      habitat_name(bestiary);
      string name = clean(tier, "tier");
      refuse_taken(Bestiary.names(bestiary.tiers), name, "a tier");
      bestiary.change($"Add tier {name}", _ => insert(
         list_of(bestiary, HABITAT, TIERS), new JsonObject { [NAME] = name, [LEAST] = least }, index));
   }

   /// <summary>Removes a tier.</summary>
   public static void remove_tier(this Bestiary bestiary, string name)
   {
      int at = tier_index(bestiary, name);
      bestiary.change($"Remove tier {name}", _ =>
      {
         JsonArray tiers = list_of(bestiary, HABITAT, TIERS);
         tiers.RemoveAt(at);

         if (tiers.Count == 0)
         {
            bestiary.function(HABITAT)!.Remove(TIERS);
         }
      });
   }

   /// <summary>Changes a tier.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="name">The tier.</param>
   /// <param name="new_name">Its new name, or null to keep it.</param>
   /// <param name="least">Its new least share, or null to keep it.</param>
   public static void set_tier(this Bestiary bestiary, string name, string? new_name = null, object? least = null)
   {
      int at = tier_index(bestiary, name);
      string wanted = new_name is null ? name : clean(new_name, "tier");

      if (wanted != name)
      {
         refuse_taken(Bestiary.names(bestiary.tiers), wanted, "a tier");
      }

      bestiary.change($"Tier {name}", _ =>
      {
         JsonObject tier = bestiary.tiers[at];
         tier[NAME] = wanted;
         tier[LEAST] = least ?? tier.get(LEAST);
      });
   }

   /// <summary>Moves a tier up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_tier(this Bestiary bestiary, string name, int by)
   {
      return shift(bestiary, $"Move tier {name}", HABITAT, TIERS, tier_index(bestiary, name), by);
   }

   /// <summary>Removes every tier.</summary>
   /// <returns>How many there were.</returns>
   public static int clear_tiers(this Bestiary bestiary)
   {
      habitat_name(bestiary);
      int count = bestiary.tiers.Count;

      if (count > 0)
      {
         bestiary.change("Clear tiers", _ => bestiary.function(HABITAT)!.Remove(TIERS));
      }

      return count;
   }

   private static int tier_index(Bestiary bestiary, string name)
   {
      habitat_name(bestiary);
      List<string> names = Bestiary.names(bestiary.tiers);
      int at = names.IndexOf(name);
      return at >= 0 ? at : throw new DocumentError($"no tier {JsonText.repr(name)} (tiers: {names.listed("none")})");
   }

   /// <summary>A list of a function, made when it has none.</summary>
   private static JsonArray list_of(Bestiary bestiary, string kind, string list)
   {
      return bestiary.function(kind)!.array_or_new(list);
   }

   /// <summary>Moves a part of a function's list, as far as the list goes.</summary>
   private static int shift(Bestiary bestiary, string label, string kind, string list, int from, int by)
   {
      int to = Math.Clamp(from + by, 0, list_of(bestiary, kind, list).Count - 1);

      if (to != from)
      {
         bestiary.change(label, _ =>
         {
            JsonArray parts = list_of(bestiary, kind, list);
            object? part = parts[from];
            parts.RemoveAt(from);
            parts.Insert(to, part);
         });
      }

      return to;
   }
}
