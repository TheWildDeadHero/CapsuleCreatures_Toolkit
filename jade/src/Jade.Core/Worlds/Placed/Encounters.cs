using System.Globalization;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Worlds;

/// <summary>Encounter tables: which creatures the cells of a map start a battle with. This part finds the files and
/// reads
/// them.</summary>
public static partial class Encounters
{
   /// <summary>The key of a file's tables.</summary>
   public const string TABLES = "tables";

   /// <summary>The key of a table's entries.</summary>
   public const string ENTRIES = "entries";

   /// <summary>The key by which a map's table uses a shared one.</summary>
   public const string SHARED = "table";

   /// <summary>The trigger of a method rolled by steps.</summary>
   public const string STEP = "step";

   private const string METHODS = "encounter_methods";
   private const string CONDITIONS = "encounter_conditions";
   private const string SHARED_TABLES = "encounter_tables";
   private const string MAP_FILE = "encounters";
   private const string FOLDER = "encounters";
   private const string SHARED_FILE = "encounters/shared.json";
   private const string DEFAULT_RATE = "1/10";
   private const int FACTOR_BITS = 8;
   private const double PERCENT = 100;
   private const int SPECIES_SHOWN = 4;

   // -- the world -------------------------------------------------------------------------------------------------

   /// <summary>The world's methods: how creatures are met.</summary>
   public static List<JsonObject> methods(World world)
   {
      return world.file.data.array(METHODS)?.objects().ToList() ?? new_methods().objects().ToList();
   }

   /// <summary>Their names.</summary>
   public static List<string> method_names(World world) => methods(world).Select(m => m.text("name") ?? "").ToList();

   /// <summary>The methods steps roll.</summary>
   public static HashSet<string> step_methods(World world)
   {
      return methods(world).Where(m => m.get("trigger", STEP) is STEP).Select(m => m.text("name") ?? "").ToHashSet();
   }

   /// <summary>The world's conditions: bits the game sets.</summary>
   public static List<string> conditions(World world)
   {
      return world.file.data.array(CONDITIONS)?.OfType<string>().ToList() ?? [];
   }

   private static JsonArray new_methods() => [new JsonObject { ["name"] = STEP, ["trigger"] = STEP }];

   // -- files -----------------------------------------------------------------------------------------------------

   /// <summary>The file of a map's tables, or null when it has none.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_name">The map.</param>
   public static Document? map_file(World world, string map_name)
   {
      return world.map_head(map_name).encounters is string relative
         ? open(world, Path.GetFullPath(Path.Combine(Path.GetDirectoryName(world.map_path(map_name))!, relative)))
         : null;
   }

   /// <summary>The file of a map's tables, which it gets now when it has none.</summary>
   public static Document map_file_or_new(World world, string map_name)
   {
      if (map_file(world, map_name) is Document found)
      {
         return found;
      }

      string path = world.full_path($"{FOLDER}/{map_name}.json");

      for (int n = 1; world.is_taken(path); n++)
      {
         path = world.full_path($"{FOLDER}/{map_name}_{n}.json");
      }

      Document map = world.map(map_name);
      map.edit("Add encounters", () => map.data[MAP_FILE] = PathText.relative(path, map.folder));
      return open(world, path);
   }

   /// <summary>The file of the tables maps share, or null when the world has none.</summary>
   public static Document? shared_file(World world)
   {
      return world.file.data.text(SHARED_TABLES) is string relative ? open(world, world.full_path(relative)) : null;
   }

   /// <summary>The file of the tables maps share, which the world gets now when it has none.</summary>
   public static Document shared_file_or_new(World world)
   {
      if (world.file.data.text(SHARED_TABLES) is null)
      {
         world.file.edit("Add shared encounter tables", () => world.file.data[SHARED_TABLES] = SHARED_FILE);
      }

      return shared_file(world)!;
   }

   /// <summary>Every encounter file with its map; the shared one last, without a map.</summary>
   public static List<(string? map, Document file)> files(World world)
   {
      List<(string?, Document)> found = [];

      foreach (string map in world.map_names)
      {
         if (map_file(world, map) is Document file)
         {
            found.Add((map, file));
         }
      }

      if (shared_file(world) is Document shared)
      {
         found.Add((null, shared));
      }

      return found;
   }

   private static Document open(World world, string path)
   {
      return world.linked(path, EncounterCompiler.SCHEMA, () => new JsonObject
      {
         ["schema"] = EncounterCompiler.SCHEMA, ["id"] = Path.GetFileNameWithoutExtension(path),
         [TABLES] = new JsonArray(),
      });
   }

   // -- tables ----------------------------------------------------------------------------------------------------

   /// <summary>A file's tables.</summary>
   public static List<JsonObject> tables(JsonObject file) => file.array(TABLES)?.objects().ToList() ?? [];

   /// <summary>A shared table, or null.</summary>
   public static JsonObject? find_shared(World world, string? name)
   {
      return shared_file(world) is Document file ? tables(file.data).Find(t => t.text("name") == name) : null;
   }

   /// <summary>A table's rate and entries, those of the shared one it uses included.</summary>
   public static (object? rate, List<JsonObject> entries) resolved(World world, JsonObject table)
   {
      JsonObject source = table.ContainsKey(SHARED) ? find_shared(world, table.text(SHARED)) ?? [] : table;
      return (table.get("rate", source.get("rate")), source.array(ENTRIES)?.objects().ToList() ?? []);
   }

   /// <summary>The label the editor shows for a table.</summary>
   public static string label(JsonObject table) => table.child("editor")?.text("label") ?? "";

   /// <summary>A rate as a fraction with its percentage.</summary>
   public static string format_rate(object? value)
   {
      if (value is null)
      {
         return "-";
      }

      try
      {
         (int above, int below) = EncounterCompiler.rate(value, "rate");
         return string.Create(CultureInfo.InvariantCulture, $"{above}/{below} ({PERCENT * above / below:G3}%)");
      }
      catch (ManifestError)
      {
         return $"{JsonText.repr(value)} (invalid)";
      }
   }

   /// <summary>Reads modifiers such as "rain x0, night x2".</summary>
   public static JsonArray parse_modifiers(string text)
   {
      JsonArray found = [];

      foreach (string part in text.Split(',', StringSplitOptions.TrimEntries | StringSplitOptions.RemoveEmptyEntries))
      {
         string clean = part.Replace("*", " x");
         int at = clean.LastIndexOf(" x", StringComparison.Ordinal);

         if (at < 0)
         {
            throw new DocumentError($"modifiers look like 'rain x0, night x2', got {JsonText.repr(part)}");
         }

         string factor = clean[(at + 2)..].Trim();
         object value = PythonText.parse_integer(factor) is { } whole ? (long)whole
            : double.TryParse(factor, NumberStyles.Float, CultureInfo.InvariantCulture, out double number) ? number
            : factor;
         found.Add(new JsonObject { ["when"] = clean[..at].Trim(), ["multiply"] = value });
      }

      return found;
   }

   /// <summary>Modifiers as <see cref="parse_modifiers"/> reads them.</summary>
   public static string format_modifiers(JsonArray? modifiers)
   {
      return string.Join(", ", (modifiers ?? []).objects().Select(
         m => $"{Rules.text_of(m.get("when"))} x{Rules.text_of(m.get("multiply"))}"));
   }

   /// <summary>How often each entry of a table comes up while some conditions hold.</summary>
   public static List<(JsonObject entry, long weight, double share)> shares(World world, JsonObject table,
                                                                            IReadOnlyCollection<string> active)
   {
      List<(JsonObject entry, long weight)> weights = resolved(world, table).entries
         .Select(entry => (entry, weight_under(entry, active))).ToList();
      long total = weights.Sum(w => w.weight);
      return weights.Select(w => (w.entry, w.weight, total == 0 ? 0 : (double)w.weight / total)).ToList();
   }

   private static long weight_under(JsonObject entry, IReadOnlyCollection<string> active)
   {
      if ((entry.array("requires") ?? []).Any(c => !active.holds(c)) ||
          (entry.array("excludes") ?? []).Any(active.holds) || entry.get("weight") is not long weight)
      {
         return 0;
      }

      foreach (JsonObject modifier in entry.array("modifiers")?.objects().Where(m => active.holds(m.get("when"))) ?? [])
      {
         try
         {
            weight = weight * EncounterCompiler.factor(modifier.get("multiply"), "multiply") >> FACTOR_BITS;
         }
         catch (ManifestError)
         {
            return 0;
         }
      }

      return weight;
   }

   // -- the map ---------------------------------------------------------------------------------------------------

   /// <summary>A map's cells with encounters, by slot.</summary>
   public static SortedDictionary<int, List<Cell>> slot_cells(JsonObject map)
   {
      SortedDictionary<int, List<Cell>> found = [];

      foreach (JsonObject chunk in MapCells.chunks(map))
      {
         Cell corner = MapCells.position(chunk);

         foreach ((int y, object? row) in (chunk.array("cells") ?? []).Index())
         {
            foreach ((int x, object? value) in (row as JsonArray ?? []).Index())
            {
               if (value is long cell && slot_of(cell) is int slot)
               {
                  found.TryAdd(slot, []);
                  found[slot].Add(new Cell(corner.x * MapFormat.CHUNK + x, corner.y * MapFormat.CHUNK + y));
               }
            }
         }
      }

      return found;
   }

   /// <summary>The slot of a cell with encounters; null for one without.</summary>
   public static int? slot_of(long cell)
   {
      return AttributeCell.get(cell, AttributeField.Encounter) != 0 ? (int)AttributeCell.get(cell, AttributeField.Slot)
                                                                    : null;
   }

   /// <summary>A map's tables of a slot, with their methods.</summary>
   public static List<JsonObject> tables_of(World world, string map_name, int? slot = null)
   {
      List<JsonObject> all = map_file(world, map_name) is Document file ? tables(file.data) : [];
      return slot is int wanted ? all.Where(t => t.get("slot") is long s && s == wanted).ToList() : all;
   }

   /// <summary>What a slot of a map starts, in a line.</summary>
   public static string describe_slot(World world, string map_name, int slot)
   {
      List<string> parts = [];

      foreach (JsonObject table in tables_of(world, map_name, slot))
      {
         (object? rate, List<JsonObject> entries) = resolved(world, table);
         List<string> species = entries.Select(e => Rules.text_of(e.get("species"))).Distinct().ToList();
         string shown = string.Join(", ", species.Take(SPECIES_SHOWN)) + (species.Count > SPECIES_SHOWN ? ", ..." : "");
         string title = label(table) is { Length: > 0 } own ? own
                      : table.ContainsKey(SHARED) ? $"shared {Rules.text_of(table.get(SHARED))}" : "";
         parts.Add(Rules.text_of(table.get("method")) + (title.Length > 0 ? $" {JsonText.repr(title)}" : "") +
                   $" {format_rate(rate).Split(' ')[0]}: {(shown.Length > 0 ? shown : "no entries")}");
      }

      return parts.Count > 0 ? $"slot {slot}: {string.Join("; ", parts)}" : $"slot {slot}: no encounter table";
   }

   /// <summary>What is wrong with a map's tables.</summary>
   public static List<MapNotice> notices(World world, string map_name)
   {
      List<MapNotice> found = [];

      if (map_error(world, map_name) is MapNotice error)
      {
         found.Add(error);
      }

      found.AddRange(map_notices(world, map_name));
      return found;
   }

   /// <summary>What is wrong with the tables of every map and the shared ones.</summary>
   public static List<MapNotice> notices(World world)
   {
      List<MapNotice> found = world.map_names.SelectMany(map => map_notices(world, map)).ToList();
      HashSet<string?> used = world.map_names.SelectMany(map => tables_of(world, map)).Select(t => t.text(SHARED))
                                   .ToHashSet();

      foreach (JsonObject table in shared_file(world) is Document shared ? tables(shared.data) : [])
      {
         if (!used.Contains(table.text("name")))
         {
            found.Add(new MapNotice(false, $"shared table {JsonText.repr(table.get("name"))} is used by no map")
            {
               is_remark = true,
            });
         }
      }

      if (map_error(world, null) is MapNotice error)
      {
         found.Insert(0, error);
      }

      return found;
   }

   private static MapNotice? map_error(World world, string? map_name)
   {
      return world.check_encounters(map_name) is string error &&
             (error.Contains("encounter") || error.Contains("species") || error.Contains("battle"))
         ? new MapNotice(true, error, map_name)
         : null;
   }

   private static List<MapNotice> map_notices(World world, string map_name)
   {
      List<MapNotice> found = [];
      HashSet<string> steps = step_methods(world);
      SortedDictionary<int, List<Cell>> cells = slot_cells(world.map(map_name).data);
      List<JsonObject> tables = tables_of(world, map_name);

      foreach ((int slot, List<Cell> at) in cells)
      {
         if (!tables.Any(t => t.get("slot") is long s && s == slot && steps.Contains(t.text("method") ?? "")))
         {
            found.Add(new MapNotice(false,
                                    $"map {map_name}: {at.Count} encounter cell(s) in slot {slot}, which has no " +
                                           "step table (nothing rolls there)", map_name, at[0]));
         }
      }

      foreach (JsonObject table in tables.OrderBy(t => t.get("slot") is null).ThenBy(t => t.integer("slot", 0)))
      {
         string method = Rules.text_of(table.get("method"));
         string slot = Rules.text_of(table.get("slot"));
         void remark(string text)
         {
            found.Add(new MapNotice(false, $"map {map_name}: {text}", map_name) { is_remark = true });
         }

         if (steps.Contains(method) && !cells.ContainsKey((int)table.integer("slot", -1)))
         {
            remark($"the {method} table of slot {slot} has no encounter cells");
         }

         List<JsonObject> entries = resolved(world, table).entries;

         if (table.ContainsKey(SHARED) && find_shared(world, table.text(SHARED)) is null)
         {
            found.Add(new MapNotice(true, $"map {map_name}: slot {slot} uses shared table " +
                                          $"{JsonText.repr(table.get(SHARED))}, which does not exist", map_name));
         }
         else if (entries.Count == 0)
         {
            found.Add(new MapNotice(false,
                                    $"map {map_name}: the {method} table of slot {slot} has no entries (it never " +
                                           "starts an encounter)", map_name));
         }
         else if (entries.All(e => Rules.is_set(e.get("requires"))))
         {
            remark($"every entry of the {method} table of slot {slot} needs a condition (no encounter without one)");
         }
      }

      return found;
   }
}
