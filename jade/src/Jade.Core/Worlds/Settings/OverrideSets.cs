using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Drawing;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <summary>How long an override set lasts once a script applied it.</summary>
/// <param name="kind">"map" (until the map is left), "flag" or "var".</param>
/// <param name="name">The flag or variable, or null.</param>
/// <param name="value">The variable's value while the set is applied, or null.</param>
public sealed record Persistence(string kind, string? name = null, object? value = null);

/// <summary>Something worth telling about a map.</summary>
/// <param name="is_error">Whether the build fails on it.</param>
/// <param name="message">What it is.</param>
/// <param name="map">The map, or null.</param>
/// <param name="cell">The cell, or null.</param>
public sealed record MapNotice(bool is_error, string message, string? map = null, Cell? cell = null)
{
   /// <summary>Whether it is only a remark: nothing is wrong.</summary>
   public bool is_remark { get; init; }

   /// <summary>How bad it is, in a word.</summary>
   public string level => is_error ? "error" : is_remark ? "info" : "warning";

   /// <summary>Notices as lines.</summary>
   /// <param name="notices">Them.</param>
   /// <param name="none">What to say without any.</param>
   public static string lines(IReadOnlyList<MapNotice> notices, string none)
   {
      return notices.Count > 0 ? string.Join('\n', notices.Select(n => $"{n.level}: {n.message}")) : none;
   }
}

/// <summary>Override sets of maps: metatiles a script puts over the map's own.</summary>
public static class OverrideSets
{
   /// <summary>A set that lasts until the map is left.</summary>
   public const string UNTIL_LEFT = "map";

   /// <summary>A set that lasts while a flag is set.</summary>
   public const string FLAG = "flag";

   /// <summary>A set that lasts while a variable has a value.</summary>
   public const string VARIABLE = "var";

   private const string KEY = "override_sets";
   private const string CELLS = "cells";
   private const string PERSIST = "persist";
   private const int NAME_GROUP = 2;

   /// <summary>The first number a copy adds to an imported set's name.</summary>
   private const int FIRST_COPY = 2;

   /// <summary>A map's sets.</summary>
   public static List<JsonObject> sets(JsonObject map) => map.array(KEY)?.objects().ToList() ?? [];

   /// <summary>Their names.</summary>
   public static List<string> names(JsonObject map) => sets(map).Select(s => Rules.text_of(s.get("name"))).ToList();

   /// <summary>Every set of the world with its map.</summary>
   public static OrderedDictionary<string, string> world_names(World world)
   {
      OrderedDictionary<string, string> found = [];

      foreach (string map in world.map_names)
      {
         foreach (string name in world.map_head(map).override_sets)
         {
            found.TryAdd(name, map);
         }
      }

      return found;
   }

   /// <summary>A set.</summary>
   public static JsonObject find(JsonObject map, string name)
   {
      return sets(map).Find(s => s.text("name") == name) ?? throw new DocumentError(
         $"the map has no override set {JsonText.repr(name)} (sets: {names(map).listed("none")})");
   }

   // -- the sets --------------------------------------------------------------------------------------------------

   /// <summary>Adds a set that changes one cell.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   /// <param name="name">The set's name, unique in the world.</param>
   /// <param name="cell">The cell.</param>
   /// <param name="layer">The layer.</param>
   /// <param name="metatile">What it shows there, or null for nothing.</param>
   public static void add(World world, string map_name, string name, Cell cell, int layer, string? metatile)
   {
      JsonObject map = world.map(map_name).data;
      check_name(world, name);

      if (sets(map).Count >= MapCompiler.MAX_OVERRIDE_SETS)
      {
         throw new DocumentError($"a map has at most {MapCompiler.MAX_OVERRIDE_SETS} override sets");
      }

      map.array_or_new(KEY).Add(new JsonObject
      {
         ["name"] = name, [CELLS] = new JsonArray([entry(cell, layer, metatile, null)]),
      });
   }

   /// <summary>Removes a set; refused while a script names it.</summary>
   public static void remove(World world, string map_name, string name)
   {
      JsonObject map = world.map(map_name).data;
      JsonObject set = find(map, name);
      List<(string file, int line)> used = uses(world, name);

      if (used.Count > 0)
      {
         string where = string.Join(", ", used.Select(u => $"{Path.GetFileName(u.file)}:{u.line}"));
         throw new DocumentError($"scripts name override set {JsonText.repr(name)} ({where}); change them first");
      }

      JsonArray listed = map.array(KEY)!;
      listed.Remove(set);

      if (listed.Count == 0)
      {
         map.Remove(KEY);
      }
   }

   /// <summary>Renames a set, also in the scripts, whose files are written at once.</summary>
   /// <returns>The script files changed.</returns>
   public static List<string> rename(World world, string map_name, string old, string name)
   {
      Document map = world.map(map_name);
      find(map.data, old);
      check_name(world, name, old);

      if (name == old)
      {
         return [];
      }

      map.edit("Rename override set", () => find(map.data, old)["name"] = name);
      Regex pattern = statement(old);
      List<string> changed = [];

      foreach (ScriptSource source in ScriptSource.of(world.scripts_path))
      {
         string text = pattern.Replace(source.text, m => source.text[m.Index..m.Groups[NAME_GROUP].Index] + name);

         if (text != source.text)
         {
            File.WriteAllText(source.path, text);
            changed.Add(source.path);
         }
      }

      return changed;
   }

   /// <summary>Where scripts name a set.</summary>
   public static List<(string file, int line)> uses(World world, string name)
   {
      Regex pattern = statement(name);
      return ScriptSource.of(world.scripts_path)
                         .SelectMany(source => pattern.Matches(source.text)
                                                      .Select(m => (source.path, source.line_of(m.Index))).Distinct())
                         .ToList();
   }

   private static Regex statement(string name)
   {
      return new Regex($@"\boverride\s+(apply|clear)\s+({Regex.Escape(name)})\b", RegexOptions.CultureInvariant);
   }

   private static void check_name(World world, string name, string? own = null)
   {
      if (!Rules.is_identifier(name))
      {
         throw new DocumentError("an override set's name is letters, digits and '_' (not starting with a digit): " +
                                 JsonText.repr(name));
      }

      if (name != own && world_names(world).TryGetValue(name, out string? owner))
      {
         throw new DocumentError($"map {JsonText.repr(owner)} already has an override set {JsonText.repr(name)} " +
                                 "(names are unique in the world)");
      }
   }

   // -- how long they last ----------------------------------------------------------------------------------------

   /// <summary>How long a set lasts.</summary>
   public static Persistence persistence(JsonObject set)
   {
      return set.child(PERSIST) switch
      {
         null => new Persistence(UNTIL_LEFT),
         JsonObject given when given.ContainsKey(FLAG) => new Persistence(FLAG, given.text(FLAG)),
         JsonObject given => new Persistence(VARIABLE, given.text(VARIABLE), given.get("value")),
      };
   }

   /// <summary>Sets how long a set lasts.</summary>
   public static void set_persistence(JsonObject map, string name, Persistence wanted)
   {
      JsonObject set = find(map, name);

      if (!WorldLinks.PERSISTS.Contains(wanted.kind))
      {
         throw new DocumentError($"a set lasts {string.Join(", ", WorldLinks.PERSISTS)}");
      }

      if (wanted.kind == UNTIL_LEFT)
      {
         set.Remove(PERSIST);
         return;
      }

      if (string.IsNullOrEmpty(wanted.name))
      {
         throw new DocumentError($"a set persisting through a {wanted.kind} names it");
      }

      if (wanted.kind == FLAG)
      {
         set[PERSIST] = new JsonObject { [FLAG] = wanted.name };
         return;
      }

      object value = wanted.value ?? 1L;
      set[PERSIST] = value is long and >= short.MinValue and <= short.MaxValue and not 0
         ? new JsonObject { [VARIABLE] = wanted.name, ["value"] = value }
         : throw new DocumentError($"the variable's value is {short.MinValue} to {short.MaxValue}, not 0 (clearing " +
                                   "the set writes 0)");
   }

   // -- cells -----------------------------------------------------------------------------------------------------

   /// <summary>A set's cells.</summary>
   public static List<JsonObject> cells(JsonObject map, string name)
   {
      return find(map, name).array(CELLS)?.objects().ToList() ?? [];
   }

   /// <summary>Changes cells of a layer.</summary>
   /// <param name="map">The map.</param>
   /// <param name="name">The set.</param>
   /// <param name="at">The cells.</param>
   /// <param name="layer">The layer.</param>
   /// <param name="metatile">What they show, or null for nothing.</param>
   /// <param name="entries">Raw map entries they show instead, or null.</param>
   public static void paint(JsonObject map, string name, IEnumerable<Cell> at, int layer, string? metatile,
                            IReadOnlyList<int>? entries = null)
   {
      JsonArray listed = find(map, name).array_or_new(CELLS);

      foreach (Cell cell in at)
      {
         JsonObject made = entry(cell, layer, metatile, entries);
         int index = listed.FindIndex(c => is_at(c, cell, layer));

         if (index >= 0)
         {
            listed[index] = made;
         }
         else
         {
            listed.Add(made);
         }
      }
   }

   /// <summary>Takes cells of a layer out of a set.</summary>
   /// <returns>How many there were.</returns>
   public static int erase(JsonObject map, string name, IReadOnlyCollection<Cell> at, int layer)
   {
      JsonObject set = find(map, name);
      JsonArray before = set.array(CELLS) ?? [];
      JsonArray kept = new(before.Where(c => !at.Any(cell => is_at(c, cell, layer))));

      if (kept.Count == 0 && before.Count > 0)
      {
         throw new DocumentError("a set keeps at least one cell (remove the set instead)");
      }

      set[CELLS] = kept;
      return before.Count - kept.Count;
   }

   private static bool is_at(object? entry, Cell cell, int layer)
   {
      return entry is JsonObject given && Cells.of(given.get("cell")) == cell && given.integer("layer", 0) == layer;
   }

   private static JsonObject entry(Cell cell, int layer, string? metatile, IReadOnlyList<int>? entries)
   {
      const int ENTRIES = 4;
      const int MAX_ENTRY = 0xFFFF;
      JsonObject made = new() { ["cell"] = cell.json(), ["layer"] = (long)layer };

      if (entries is null)
      {
         made["metatile"] = metatile;
         return made;
      }

      made["entries"] = entries.Count == ENTRIES && entries.All(e => e is >= 0 and <= MAX_ENTRY)
         ? new JsonArray(entries.Select(e => (object?)(long)e))
         : throw new DocumentError($"entries are {ENTRIES} map entries 0-{MAX_ENTRY}");
      return made;
   }

   // -- checks ----------------------------------------------------------------------------------------------------

   /// <summary>What is wrong with a map's sets.</summary>
   public static List<MapNotice> notices(World world, string map_name)
   {
      JsonObject map = world.map(map_name).data;
      List<MapNotice> found = [];

      if (sets(map).Count == 0)
      {
         return found;
      }

      if (world.compiled_map(map_name).error is string error && error.Contains("override set"))
      {
         found.Add(new MapNotice(true, error, map_name));
      }

      Compiled<ScriptNames> names = world.names();

      foreach (JsonObject set in sets(map))
      {
         (string kind, string? named, _) = persistence(set);
         string name = JsonText.repr(set.get("name"));
         string? problem = null;

         if (kind != UNTIL_LEFT && names.value is null)
         {
            problem = $"override set {name} persists through {kind} {JsonText.repr(named)}, but {names.error}";
         }
         else if (kind == FLAG && !names.value!.flags.holds(named) ||
                  kind == VARIABLE && !names.value!.variables.ContainsKey(named ?? ""))
         {
            problem = $"override set {name}: the scripts manifest declares no {kind} {JsonText.repr(named)}";
         }

         if (problem is not null)
         {
            found.Add(new MapNotice(false, problem, map_name));
         }
      }

      return found;
   }

   // -- pictures --------------------------------------------------------------------------------------------------

   /// <summary>What the cells of a set show, or null when the map does not compile.</summary>
   public static CellPictures? shown(World world, string map_name, string name)
   {
      if (world.compiled_map(map_name).value is not CompiledMap map ||
          map.override_sets.FirstOrDefault(s => s.name == name) is not OverrideSet set)
      {
         return null;
      }

      CellPictures pictures = [];

      foreach (OverrideCell cell in set.cells)
      {
         pictures[(cell.cell, cell.layer)] = cell.entries?.ToArray() ??
                                             (cell.metatile < map.metatiles.Count ? map.metatiles[cell.metatile] : []);
      }

      return pictures;
   }

   /// <summary>The cells a set changes, with some around, or null for an empty set.</summary>
   public static CellArea? bounds(JsonObject map, string name, int margin = 0)
   {
      List<Cell> at = cells(map, name).Select(c => Cells.of(c.get("cell"))).OfType<Cell>().ToList();

      if (at.Count == 0)
      {
         return null;
      }

      (int left, int top) = (at.Min(c => c.x) - margin, at.Min(c => c.y) - margin);
      return new CellArea(left, top, at.Max(c => c.x) + margin - left + 1, at.Max(c => c.y) + margin - top + 1);
   }

   /// <summary>A picture of the map around a set, or null when it can't be drawn.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   /// <param name="name">The set.</param>
   /// <param name="is_applied">Whether the set's cells show.</param>
   /// <param name="margin">Cells around it.</param>
   public static PixelImage? render(World world, string map_name, string name, bool is_applied, int margin = 1)
   {
      return world.compiled_map(map_name).value is CompiledMap map &&
             bounds(world.map(map_name).data, name, margin) is CellArea area
         ? MapPicture.render(map, area, is_applied ? shown(world, map_name, name) : null)
         : null;
   }

   // -- importing -------------------------------------------------------------------------------------------------

   /// <summary>
   /// Fits the sets of a map from another world: those that last through a flag or variable the world has not are left
   /// out, and names taken get a number.
   /// </summary>
   /// <param name="map">The map's copy.</param>
   /// <param name="known">The scripts' names here, or null.</param>
   /// <param name="taken">Names of the world's sets; the map's join them.</param>
   /// <returns>How many are left out, and a line per renamed one.</returns>
   public static (int left_out, List<string> renamed) import(JsonObject map, ScriptNames? known, HashSet<string> taken)
   {
      if (map.array(KEY) is not JsonArray raw)
      {
         return (0, []);
      }

      JsonArray kept = [];
      List<string> renamed = [];

      foreach (JsonObject source in raw.objects())
      {
         (string kind, string? named, _) = persistence(source);

         if (kind == FLAG && known?.flags.holds(named) != true ||
             kind == VARIABLE && known?.variables.ContainsKey(named ?? "") != true)
         {
            continue;
         }

         JsonObject set = JsonValues.copy_object(source);
         string name = Rules.text_of(set.get("name"));
         string free = name;

         for (int number = FIRST_COPY; taken.Contains(free); number++)
         {
            free = $"{name}_{number}";
         }

         if (free != name)
         {
            set["name"] = free;
            renamed.Add($"override set {name} is {free} here (another map has {name}); its scripts are not imported");
         }

         taken.Add(free);
         kept.Add(set);
      }

      if (kept.Count > 0)
      {
         map[KEY] = kept;
      }
      else
      {
         map.Remove(KEY);
      }

      return (raw.objects().Count() - kept.Count, renamed);
   }
}
