using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>A kind of name encounters use.</summary>
public enum EncounterName
{
   /// <summary>How creatures are met.</summary>
   Method,

   /// <summary>A bit the game sets.</summary>
   Condition,

   /// <summary>A table several maps use.</summary>
   Shared,
}

/// <content>Changes of the tables and of the names they use.</content>
public static partial class Encounters
{
   private const int MAX_LEVEL = 255;
   private const string REQUIRES = "requires";
   private const string EXCLUDES = "excludes";
   private const string MODIFIERS = "modifiers";

   private static readonly string[] entry_conditions = [REQUIRES, EXCLUDES];

   /// <summary>Names the battle manifest species come from; null removes it.</summary>
   /// <param name="world">The world file.</param>
   /// <param name="relative">Its path, relative to the world file, or null.</param>
   public static void set_battle(JsonObject world, string? relative)
   {
      if (relative is null)
      {
         world.Remove("battle");
      }
      else
      {
         world["battle"] = relative.Replace('\\', '/');
      }
   }

   // -- methods and conditions ------------------------------------------------------------------------------------

   /// <summary>Adds a method.</summary>
   /// <param name="world">The world file.</param>
   /// <param name="name">Its name.</param>
   /// <param name="trigger">"step", or "script" for game code.</param>
   /// <param name="vehicles">The movement modes it is rolled in, or null for all.</param>
   public static void add_method(JsonObject world, string name, string trigger = STEP,
                                 IReadOnlyList<string>? vehicles = null)
   {
      JsonArray all = own_methods(world);

      if (string.IsNullOrWhiteSpace(name))
      {
         throw new DocumentError("a method needs a name");
      }

      if (all.objects().Any(m => m.text("name") == name))
      {
         throw new DocumentError($"there is a method {JsonText.repr(name)} already");
      }

      if (all.Count >= EncounterCompiler.MAX_METHODS)
      {
         throw new DocumentError($"a world has up to {EncounterCompiler.MAX_METHODS} methods");
      }

      JsonObject method = new() { ["name"] = name };
      all.Add(method);
      set_method(world, method, trigger, vehicles);
   }

   /// <summary>Changes a method's trigger and movement modes.</summary>
   public static void set_method(JsonObject world, string name, string trigger, IReadOnlyList<string>? vehicles)
   {
      set_method(world, own_methods(world).objects().FirstOrDefault(m => m.text("name") == name) ??
                        throw new DocumentError($"no method {JsonText.repr(name)}"), trigger, vehicles);
   }

   private static void set_method(JsonObject world, JsonObject method, string trigger, IReadOnlyList<string>? vehicles)
   {
      if (!EncounterCompiler.TRIGGERS.Contains(trigger))
      {
         throw new DocumentError($"a method's trigger is {string.Join(" or ", EncounterCompiler.TRIGGERS)}");
      }

      method["trigger"] = trigger;
      method.Remove("vehicles");

      if (vehicles is null)
      {
         return;
      }

      if (trigger != STEP)
      {
         throw new DocumentError("vehicles apply to step methods only");
      }

      List<string> modes = MovementModes.names(world);

      if (vehicles.FirstOrDefault(v => !modes.Contains(v)) is string unknown)
      {
         throw new DocumentError($"no vehicle class {JsonText.repr(unknown)} (the world's: " +
                                 $"{string.Join(", ", modes)})");
      }

      method["vehicles"] = new JsonArray(vehicles);
   }

   private static JsonArray own_methods(JsonObject world)
   {
      if (world.array(METHODS) is null)
      {
         world[METHODS] = new_methods();
      }

      return world.array(METHODS)!;
   }

   /// <summary>Adds a condition.</summary>
   public static void add_condition(JsonObject world, string name)
   {
      JsonArray all = world.array_or_new(CONDITIONS);

      if (string.IsNullOrWhiteSpace(name))
      {
         throw new DocumentError("a condition needs a name");
      }

      if (all.Contains(name))
      {
         throw new DocumentError($"there is a condition {JsonText.repr(name)} already");
      }

      if (all.Count >= EncounterCompiler.MAX_CONDITIONS)
      {
         throw new DocumentError($"a world has up to {EncounterCompiler.MAX_CONDITIONS} conditions (one bit each)");
      }

      all.Add(name);
   }

   // -- names -----------------------------------------------------------------------------------------------------

   private static string word(EncounterName kind) => kind.ToString().ToLowerInvariant();

   private static List<string?> names(World world, EncounterName kind)
   {
      return kind switch
      {
         EncounterName.Method => [.. method_names(world)],
         EncounterName.Condition => [.. conditions(world)],
         _ => shared_file(world) is Document file ? tables(file.data).Select(t => t.text("name")).ToList() : [],
      };
   }

   /// <summary>The files whose tables use a name.</summary>
   private static List<(string? map, Document file)> users(World world, EncounterName kind, string name)
   {
      bool uses(JsonObject table) => kind switch
      {
         EncounterName.Method => table.text("method") == name,
         EncounterName.Shared => table.text(SHARED) == name,
         _ => (table.array(ENTRIES)?.objects() ?? []).Any(
            e => entry_conditions.Any(key => e.array(key)?.Contains(name) == true) ||
                 (e.array(MODIFIERS)?.objects() ?? []).Any(m => m.text("when") == name)),
      };
      return files(world).Where(f => tables(f.file.data).Any(uses)).ToList();
   }

   /// <summary>Renames a method, condition or shared table wherever it is used, as one undo step.</summary>
   /// <returns>How many files changed.</returns>
   public static int rename(World world, EncounterName kind, string old, string name)
   {
      if (string.IsNullOrWhiteSpace(name))
      {
         throw new DocumentError("names cannot be empty");
      }

      if (old == name)
      {
         return 0;
      }

      List<string?> known = names(world, kind);

      if (!known.Contains(old))
      {
         throw new DocumentError($"no {word(kind)} {JsonText.repr(old)}");
      }

      if (known.Contains(name))
      {
         throw new DocumentError($"there is a {word(kind)} {JsonText.repr(name)} already");
      }

      List<(string? map, Document file)> found = users(world, kind, old);
      string label = kind == EncounterName.Shared ? "Rename shared table" : $"Rename {word(kind)}";
      EditGroup.run(label, () =>
      {
         Document owner = kind == EncounterName.Shared ? shared_file(world)! : world.file;
         owner.edit(label, () => rename_owned(owner.data, kind, old, name));

         foreach ((_, Document file) in found)
         {
            file.edit(label, () => tables(file.data).ForEach(table => rename_used(table, kind, old, name)));
         }
      });
      return 1 + found.Count;
   }

   private static void rename_owned(JsonObject owner, EncounterName kind, string old, string name)
   {
      if (kind == EncounterName.Condition)
      {
         JsonArray all = owner.array(CONDITIONS)!;
         all[all.IndexOf(old)] = name;
      }
      else
      {
         List<JsonObject> all = kind == EncounterName.Method ? own_methods(owner).objects().ToList() : tables(owner);
         all.First(entry => entry.text("name") == old)["name"] = name;
      }
   }

   private static void rename_used(JsonObject table, EncounterName kind, string old, string name)
   {
      if (kind != EncounterName.Condition)
      {
         string key = kind == EncounterName.Method ? "method" : SHARED;

         if (table.text(key) == old)
         {
            table[key] = name;
         }

         return;
      }

      foreach (JsonObject entry in table.array(ENTRIES)?.objects() ?? [])
      {
         foreach (string key in entry_conditions.Where(key => entry.array(key)?.Contains(old) == true))
         {
            entry[key] = new JsonArray(entry.array(key)!.Select(c => Equals(c, old) ? name : c));
         }

         foreach (JsonObject modifier in entry.array(MODIFIERS)?.objects().Where(m => m.text("when") == old) ?? [])
         {
            modifier["when"] = name;
         }
      }
   }

   /// <summary>Removes a method, condition or shared table that nothing uses.</summary>
   public static void remove(World world, EncounterName kind, string name)
   {
      List<(string? map, Document file)> found = users(world, kind, name);

      if (found.Count > 0)
      {
         throw new DocumentError($"the {word(kind)} {JsonText.repr(name)} is used by " + string.Join(
            ", ", found.Select(f => f.map is null ? "shared tables" : $"map {f.map}")));
      }

      if (!names(world, kind).Contains(name))
      {
         throw new DocumentError($"no {(kind == EncounterName.Shared ? "shared table" : word(kind))} " +
                                 JsonText.repr(name));
      }

      if (kind == EncounterName.Method && methods(world).Count == 1)
      {
         throw new DocumentError("a world keeps at least one method");
      }

      Document owner = kind == EncounterName.Shared ? shared_file(world)! : world.file;
      owner.edit(kind == EncounterName.Shared ? "Remove shared table" : $"Remove {word(kind)}", () =>
      {
         JsonArray all = kind switch
         {
            EncounterName.Method => own_methods(owner.data),
            EncounterName.Condition => owner.data.array(CONDITIONS)!,
            _ => owner.data.array(TABLES)!,
         };
         all.RemoveAll(entry => ((entry as JsonObject)?.text("name") ?? entry as string) == name);
      });
   }

   // -- tables ----------------------------------------------------------------------------------------------------

   private static JsonObject table(JsonObject file, int index)
   {
      List<JsonObject> all = tables(file);
      return index >= 0 && index < all.Count ? all[index] : throw new DocumentError($"no table {index}");
   }

   private static object checked_rate(object? value)
   {
      try
      {
         EncounterCompiler.rate(value, "rate");
         return JsonValues.copy(value)!;
      }
      catch (ManifestError e)
      {
         throw new DocumentError(e.Message.Replace("rate: ", ""));
      }
   }

   /// <summary>Adds a table to a map's file.</summary>
   /// <param name="file">The file.</param>
   /// <param name="slot">Its slot.</param>
   /// <param name="method">Its method.</param>
   /// <returns>Its number.</returns>
   public static int add_table(JsonObject file, int slot, string method)
   {
      check_slot(file, null, slot, method);
      JsonArray all = file.array_or_new(TABLES);
      all.Add(new JsonObject
      {
         ["slot"] = (long)slot, ["method"] = method, ["rate"] = DEFAULT_RATE, [ENTRIES] = new JsonArray(),
      });
      return all.Count - 1;
   }

   /// <summary>Adds a table maps can share.</summary>
   /// <returns>Its number.</returns>
   public static int add_shared(JsonObject file, string name)
   {
      if (string.IsNullOrWhiteSpace(name))
      {
         throw new DocumentError("a shared table needs a name");
      }

      if (tables(file).Any(t => t.text("name") == name))
      {
         throw new DocumentError($"there is a shared table {JsonText.repr(name)} already");
      }

      JsonArray all = file.array_or_new(TABLES);
      all.Add(new JsonObject { ["name"] = name, ["rate"] = DEFAULT_RATE, [ENTRIES] = new JsonArray() });
      return all.Count - 1;
   }

   /// <summary>Removes a table.</summary>
   public static void remove_table(JsonObject file, int index)
   {
      table(file, index);
      file.array(TABLES)!.RemoveAt(index);
   }

   /// <summary>Changes a table's slot, method and label.</summary>
   public static void set_table(JsonObject file, int index, int slot, string method, string label)
   {
      JsonObject changed = table(file, index);
      check_slot(file, changed, slot, method);
      (changed["slot"], changed["method"]) = ((long)slot, method);

      if (label.Length > 0)
      {
         changed.child_or_new("editor")["label"] = label;
      }
      else if (changed.child("editor") is JsonObject editor)
      {
         editor.Remove("label");

         if (editor.Count == 0)
         {
            changed.Remove("editor");
         }
      }
   }

   /// <summary>Changes a table's rate; null leaves it to the shared table it uses.</summary>
   public static void set_rate(JsonObject file, int index, object? rate)
   {
      JsonObject changed = table(file, index);

      if (rate is not null)
      {
         changed["rate"] = checked_rate(rate);
      }
      else if (changed.ContainsKey(SHARED))
      {
         changed.Remove("rate");
      }
      else
      {
         throw new DocumentError("a table with its own entries needs a rate");
      }
   }

   private static void check_slot(JsonObject file, JsonObject? itself, int slot, string method)
   {
      if (slot is < 0 or >= EncounterCompiler.MAX_SLOTS)
      {
         throw new DocumentError($"slots are 0-{EncounterCompiler.MAX_SLOTS - 1}");
      }

      if (tables(file).Any(t => !ReferenceEquals(t, itself) && t.get("slot") is long s && s == slot &&
                                t.text("method") == method))
      {
         throw new DocumentError($"slot {slot} has a {JsonText.repr(method)} table already");
      }
   }

   /// <summary>Makes a table roll a shared table's entries.</summary>
   public static void link_shared(JsonObject file, int index, string name)
   {
      JsonObject changed = table(file, index);
      changed.Remove(ENTRIES);
      changed.Remove("rate");
      changed[SHARED] = name;
   }

   /// <summary>Copies the entries of the shared table a table uses into it.</summary>
   public static void unlink_shared(World world, JsonObject file, int index)
   {
      JsonObject changed = table(file, index);
      JsonObject source = find_shared(world, changed.text(SHARED)) ??
                          throw new DocumentError($"no shared table {JsonText.repr(changed.get(SHARED))}");
      changed.Remove(SHARED);
      changed.TryAdd("rate", JsonValues.copy(source.get("rate", DEFAULT_RATE)));
      changed[ENTRIES] = JsonValues.copy(source.array(ENTRIES) ?? []);
   }

   // -- entries ---------------------------------------------------------------------------------------------------

   /// <summary>The entries of a table that has its own.</summary>
   private static JsonArray entries(JsonObject file, int index)
   {
      JsonObject owner = table(file, index);
      return owner.ContainsKey(SHARED)
         ? throw new DocumentError($"this table uses the shared table {JsonText.repr(owner.get(SHARED))}: edit that " +
                                   $"one, " +
                                   "or copy it here first")
         : owner.array_or_new(ENTRIES);
   }

   private static JsonObject entry(JsonObject file, int index, int number)
   {
      JsonArray all = entries(file, index);
      return number >= 0 && number < all.Count && all[number] is JsonObject found
         ? found
         : throw new DocumentError($"no entry {number}");
   }

   /// <summary>Adds an entry.</summary>
   /// <returns>Its number.</returns>
   public static int add_entry(JsonObject file, int index, string species, int level, int weight)
   {
      JsonArray all = entries(file, index);

      if (all.Count >= EncounterCompiler.MAX_ENTRIES)
      {
         throw new DocumentError($"a table has up to {EncounterCompiler.MAX_ENTRIES} entries");
      }

      all.Add(new JsonObject { ["species"] = species, ["levels"] = cleaned_levels((long)level), ["weight"] = 1L });
      set_entry(file, index, all.Count - 1, "weight", (long)weight);
      return all.Count - 1;
   }

   /// <summary>Changes a field of an entry.</summary>
   /// <param name="file">The file.</param>
   /// <param name="index">The table.</param>
   /// <param name="number">The entry.</param>
   /// <param name="key">"species", "levels", "weight", "requires", "excludes" or "modifiers".</param>
   /// <param name="value">Its value; an empty list goes.</param>
   public static void set_entry(JsonObject file, int index, int number, string key, object value)
   {
      JsonObject changed = entry(file, index, number);

      switch (key)
      {
         case "species" when value is not string species || string.IsNullOrWhiteSpace(species):
            throw new DocumentError("an entry needs a species");

         case "levels":
            value = cleaned_levels(value);
            break;

         case "weight" when value is not (long and >= 1 and <= EncounterCompiler.MAX_WEIGHT):
            throw new DocumentError($"weights are 1-{EncounterCompiler.MAX_WEIGHT}");

         case MODIFIERS:
            check_modifiers((JsonArray)value);
            break;

         case REQUIRES or EXCLUDES:
            JsonArray other = changed.array(key == REQUIRES ? EXCLUDES : REQUIRES) ?? [];

            if (other.Intersect((JsonArray)value).Any())
            {
               throw new DocumentError("a condition cannot be both required and excluded");
            }

            break;
      }

      if (value is JsonArray { Count: 0 })
      {
         changed.Remove(key);
      }
      else
      {
         changed[key] = JsonValues.copy(value);
      }
   }

   private static void check_modifiers(JsonArray modifiers)
   {
      if (modifiers.Count > EncounterCompiler.MAX_MODIFIERS)
      {
         throw new DocumentError($"an entry has up to {EncounterCompiler.MAX_MODIFIERS} modifiers");
      }

      foreach (JsonObject modifier in modifiers.objects())
      {
         Edits.refuse(() => EncounterCompiler.factor(modifier.get("multiply"),
                                                     $"multiplier for {Rules.text_of(modifier.get("when"))}"));
      }
   }

   private static object cleaned_levels(object levels)
   {
      (object? lowest, object? highest) = levels is JsonArray { Count: 2 } range ? (range[0], range[1])
         : (levels, levels);
      return lowest is long low && highest is long high && low >= 1 && low <= high && high <= MAX_LEVEL
         ? low == high ? low : new JsonArray([low, high])
         : throw new DocumentError($"levels are 1-{MAX_LEVEL}, lowest first");
   }

   /// <summary>Removes an entry.</summary>
   public static void remove_entry(JsonObject file, int index, int number)
   {
      entry(file, index, number);
      entries(file, index).RemoveAt(number);
   }

   /// <summary>Moves an entry up or down; one at the end stays.</summary>
   /// <returns>Where it is now.</returns>
   public static int move_entry(JsonObject file, int index, int number, int by)
   {
      JsonArray all = entries(file, index);
      int to = number + by;

      if (number < 0 || number >= all.Count || to < 0 || to >= all.Count)
      {
         return number;
      }

      (all[number], all[to]) = (all[to], all[number]);
      return to;
   }
}
