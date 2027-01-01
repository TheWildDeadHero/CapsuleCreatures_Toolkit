using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Bestiaries;

/// <summary>
/// Edits of a bestiary: its entries and dexes. Each is one undo step, and refused when the bestiary compiled before
/// and doesn't after it.
/// </summary>
public static partial class BestiaryEdits
{
   private const string NAME = "name";
   private const string KEY = "key";
   private const string ENTRIES = "entries";
   private const string DEXES = "dexes";
   private const string DEFAULT_DEX = "national";

   // -- entries ---------------------------------------------------------------------------------------------------

   /// <summary>Adds an entry.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="key">Its key.</param>
   /// <param name="species">Its species, or null.</param>
   /// <param name="index">Its place, or null for the end.</param>
   /// <returns>Its place.</returns>
   public static int add_entry(this Bestiary bestiary, string? key, string? species = null, int? index = null)
   {
      string name = clean(key, "entry");
      refuse_taken(bestiary.entry_keys, name, "an entry");
      JsonObject entry = new() { [KEY] = name };

      if (!string.IsNullOrEmpty(species))
      {
         entry["species"] = species;
      }

      int at = 0;
      bestiary.change($"Add entry {name}", data => at = insert(data.array_or_new(ENTRIES), entry, index));
      return at;
   }

   /// <summary>Removes an entry with its values and its places in dexes and research tasks.</summary>
   public static void remove_entry(this Bestiary bestiary, string key)
   {
      bestiary.entry(key);
      bestiary.change($"Remove entry {key}", data =>
      {
         remove(data.array(ENTRIES), KEY, key);

         foreach (JsonObject lister in listers(data))
         {
            lister[ENTRIES] = new JsonArray(lister.array(ENTRIES)!.Where(k => !key.Equals(k)));
         }

         values(data).Remove(key);
      });
   }

   /// <summary>Moves an entry up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_entry(this Bestiary bestiary, string key, int by)
   {
      bestiary.entry(key);
      return swap(bestiary, $"Move entry {key}", ENTRIES, bestiary.entry_keys.IndexOf(key), by);
   }

   /// <summary>Changes an entry's key, which dexes, tasks and values follow, and its species.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="key">The entry.</param>
   /// <param name="new_key">Its new key, or null to keep it.</param>
   /// <param name="species">Its new species, or null to keep it.</param>
   /// <param name="clears_species">Whether it has no species from now on.</param>
   public static void set_entry(this Bestiary bestiary, string key, string? new_key = null, string? species = null,
                                bool clears_species = false)
   {
      bestiary.entry(key);
      string name = new_key is null ? key : clean(new_key, "entry");

      if (name != key)
      {
         refuse_taken(bestiary.entry_keys, name, "an entry");
      }

      bestiary.change($"Entry {key}", data =>
      {
         JsonObject entry = bestiary.entry(key);

         if (clears_species)
         {
            entry.Remove("species");
         }
         else if (species is not null)
         {
            entry["species"] = species;
         }

         if (name == key)
         {
            return;
         }

         entry[KEY] = name;

         foreach (JsonObject lister in listers(data))
         {
            lister[ENTRIES] = renamed(lister.array(ENTRIES)!, key, name);
         }

         rename_key(values(data), key, name);
      });
   }

   /// <summary>Adds an entry for every species that no entry has.</summary>
   /// <returns>The keys of the new entries.</returns>
   public static List<string> fill_entries(this Bestiary bestiary)
   {
      List<string> used = Bestiary.names(bestiary.entries, "species");
      List<string> missing = bestiary.species_names().Except(used).ToList();
      List<string> added = [];

      if (missing.Count > 0)
      {
         bestiary.change("Fill entries from the species", data =>
         {
            List<string> taken = bestiary.entry_keys;

            foreach (string species in missing)
            {
               added.Add(BestiaryFile.key_for(species, [.. taken, .. added]));
               data.array_or_new(ENTRIES).Add(new JsonObject { [KEY] = added[^1], ["species"] = species });
            }
         });
      }

      return added;
   }

   // -- dexes -----------------------------------------------------------------------------------------------------

   /// <summary>Adds a dex.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="dex">Its name.</param>
   /// <param name="keys">Its entries, or null for every entry.</param>
   public static void add_dex(this Bestiary bestiary, string? dex, IReadOnlyList<string>? keys = null)
   {
      string name = clean(dex, "dex");
      bestiary.change($"Add dex {name}", data =>
      {
         if (!data.ContainsKey(DEXES))
         {
            data[DEXES] = new JsonArray([new JsonObject { [NAME] = DEFAULT_DEX, [ENTRIES] = BestiaryFormat.ALL }]);
         }

         refuse_taken(Bestiary.names(bestiary.dexes), name, "a dex");
         data.array(DEXES)!.Add(new JsonObject { [NAME] = name, [ENTRIES] = listed(keys) });
      });
   }

   /// <summary>Removes a dex.</summary>
   public static void remove_dex(this Bestiary bestiary, string name)
   {
      bestiary.dex(name);
      bestiary.change($"Remove dex {name}", data => remove(data.array(DEXES), NAME, name));
   }

   /// <summary>Renames a dex.</summary>
   public static void rename_dex(this Bestiary bestiary, string old, string? new_name)
   {
      string name = clean(new_name, "dex");
      bestiary.dex(old);

      if (name != old)
      {
         refuse_taken(Bestiary.names(bestiary.dexes), name, "a dex");
      }

      bestiary.change($"Rename dex {old}", _ => bestiary.dex(old)[NAME] = name);
   }

   /// <summary>Moves a dex up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_dex(this Bestiary bestiary, string name, int by)
   {
      bestiary.dex(name);
      return swap(bestiary, $"Move dex {name}", DEXES, Bestiary.names(bestiary.dexes).IndexOf(name), by);
   }

   /// <summary>Sets a dex's entries; null: every entry.</summary>
   public static void set_dex(this Bestiary bestiary, string name, IReadOnlyList<string>? keys)
   {
      bestiary.dex(name);
      bestiary.change($"Dex {name}", _ => bestiary.dex(name)[ENTRIES] = listed(keys));
   }

   /// <summary>Numbers an entry in a dex.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="name">The dex.</param>
   /// <param name="key">The entry.</param>
   /// <param name="index">Its place, or null for the end.</param>
   public static void add_to_dex(this Bestiary bestiary, string name, string key, int? index = null)
   {
      bestiary.entry(key);
      List<string> keys = bestiary.dex_entries(name);

      if (!bestiary.has_all_entries(name) && keys.Contains(key))
      {
         throw new DocumentError($"dex {name} numbers {key} already");
      }

      keys.RemoveAll(k => k == key);
      keys.Insert(Math.Clamp(index ?? keys.Count, 0, keys.Count), key);
      bestiary.set_dex(name, keys);
   }

   /// <summary>Takes an entry out of a dex.</summary>
   public static void remove_from_dex(this Bestiary bestiary, string name, string key)
   {
      List<string> keys = numbered(bestiary, name, key);
      keys.RemoveAll(k => k == key);
      bestiary.set_dex(name, keys);
   }

   /// <summary>Moves an entry of a dex up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_in_dex(this Bestiary bestiary, string name, string key, int by)
   {
      List<string> keys = numbered(bestiary, name, key);
      int from = keys.IndexOf(key);
      int to = from + by;

      if (to < 0 || to >= keys.Count)
      {
         return from;
      }

      (keys[from], keys[to]) = (keys[to], keys[from]);
      bestiary.set_dex(name, keys);
      return to;
   }

   private static List<string> numbered(Bestiary bestiary, string name, string key)
   {
      List<string> keys = bestiary.dex_entries(name);
      return keys.Contains(key) ? keys : throw new DocumentError($"dex {name} does not number {key}");
   }

   private static object listed(IReadOnlyList<string>? keys) => keys is null ? BestiaryFormat.ALL : new JsonArray(keys);

   // -- parts -----------------------------------------------------------------------------------------------------

   /// <summary>A name without spaces around it.</summary>
   /// <exception cref="DocumentError">Nothing is left.</exception>
   private static string clean(string? name, string what)
   {
      return name?.Trim() is { Length: > 0 } trimmed ? trimmed : throw new DocumentError($"a {what} needs a name");
   }

   private static void refuse_taken(IEnumerable<string> names, string name, string what)
   {
      if (names.Contains(name))
      {
         throw new DocumentError($"there is {what} {JsonText.repr(name)} already");
      }
   }

   private static int insert(JsonArray list, JsonObject part, int? index)
   {
      int at = Math.Clamp(index ?? list.Count, 0, list.Count);
      list.Insert(at, part);
      return at;
   }

   private static void remove(JsonArray? list, string key, string name)
   {
      list?.RemoveAll(part => (part as JsonObject)?.text(key) == name);
   }

   /// <summary>Swaps a part of a list with the one so many places away; one at the end stays.</summary>
   private static int swap(Bestiary bestiary, string label, string list, int from, int by)
   {
      int to = from + by;

      if (to < 0 || to >= bestiary.data.array(list)?.Count)
      {
         return from;
      }

      bestiary.change(label, data =>
      {
         JsonArray parts = data.array(list)!;
         (parts[from], parts[to]) = (parts[to], parts[from]);
      });
      return to;
   }

   private static JsonArray renamed(JsonArray names, string old, string name)
   {
      return new JsonArray(names.Select(n => old.Equals(n) ? name : n));
   }

   /// <summary>Gives a key another name in its place.</summary>
   private static bool rename_key(JsonObject from, string old, string name)
   {
      int at = from.IndexOf(old);

      if (at < 0)
      {
         return false;
      }

      object? value = from[old];
      from.RemoveAt(at);

      if (from.ContainsKey(name))
      {
         from[name] = value;
      }
      else
      {
         from.Insert(at, name, value);
      }

      return true;
   }

   private static JsonObject values(JsonObject data) => data.child_or_new("values");

   /// <summary>Drops an entry's values when none is left.</summary>
   private static void tidy(JsonObject data, string key)
   {
      if (values(data).child(key)?.Count == 0)
      {
         values(data).Remove(key);
      }
   }

   /// <summary>What lists entries by key: dexes and research tasks.</summary>
   private static List<JsonObject> listers(JsonObject data)
   {
      return (data.array(DEXES)?.objects() ?? []).Concat(BestiaryUses.tasks(data))
                                                 .Where(lister => lister.array(ENTRIES) is not null).ToList();
   }
}
