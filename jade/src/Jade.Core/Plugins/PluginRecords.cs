using System.Text.RegularExpressions;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;

namespace Jade.Core.Plugins;

/// <summary>A record of the game a plugin's data can go on.</summary>
/// <param name="point">The attach point, such as "species" or "map".</param>
/// <param name="name">Its name; "MAP/BG" for a layer, "MAP@x,y" for a cell.</param>
/// <param name="path">The file it is in.</param>
/// <param name="list">The list of the file it is an entry of, or null for the file itself.</param>
/// <param name="index">Its place in the list.</param>
/// <param name="cell">A cell's x and y, or null.</param>
internal sealed record PluginRecord(string point, string name, string path, string? list = null, int index = 0,
                                    (long x, long y)? cell = null);

/// <summary>Finds the records plugins attach data to, and their data ("ext" of a record, "cell_ext" of a
/// map).</summary>
/// <param name="project">The game's project manifest.</param>
/// <param name="read">Gives what a file holds, with unsaved changes.</param>
internal sealed partial class PluginRecords(Document project, Func<string, JsonObject?> read)
{
   private const string EXTENSION = "ext";
   private const string CELL_EXTENSION = "cell_ext";
   private const string AT = "at";

   /// <summary>The attach points and where their data is.</summary>
   public static IReadOnlyDictionary<string, string> points { get; } = new OrderedDictionary<string, string>
   {
      ["project"] = "reference/project.json: \"ext\"",
      ["world"] = "world.json: \"ext\"",
      ["map"] = "a map file: \"ext\"",
      ["cell"] = "a map file: \"cell_ext\": {plugin: [{\"at\": [x, y], ...}]}",
      ["layer"] = "a map file: an entry of \"layers\": \"ext\"",
      ["battle"] = "battle.json: \"ext\" (the battle data as a whole: game-wide settings)",
      ["species"] = "battle.json: an entry of \"species\": \"ext\"",
      ["move"] = "battle.json: an entry of \"moves\": \"ext\"",
      ["item"] = "battle.json: an entry of \"items\": \"ext\"",
      ["party"] = "battle.json: an entry of \"parties\" (an opponent's battle): \"ext\"",
      ["presenter"] = "battle.json: an entry of \"presenters\": \"ext\"",
      ["asset"] = "assets.json: an entry of \"assets\": \"ext\"",
      ["bestiary"] = "the bestiary (project.json \"bestiary\"): \"ext\" (the bestiary as a whole)",
      ["area"] = "the bestiary: an entry of \"areas\": \"ext\"",
   };

   private static readonly Dictionary<string, string> battle_lists = new()
   {
      ["species"] = "species", ["move"] = "moves", ["item"] = "items", ["party"] = "parties",
      ["presenter"] = "presenters",
   };

   private readonly OrderedDictionary<string, string> files = ProjectManifest.files_of(project);

   /// <summary>The records of an attach point; for "cell" the maps.</summary>
   public List<PluginRecord> all(string point)
   {
      if (!points.ContainsKey(point))
      {
         throw new DocumentError($"there is no attach point {JsonText.repr(point)} (there are " +
                                 $"{string.Join(", ", points.Keys)})");
      }

      switch (point)
      {
         case "project":
            return [new PluginRecord(point, point, project.path)];

         case "world" or "battle" or "bestiary":
            return file(point == "world" ? "maps" : point) is string whole ? [new PluginRecord(point, point, whole)]
               : [];

         case "map" or "cell":
            return maps().Select(map => new PluginRecord(point, map.name, map.path)).ToList();

         case "layer":
            return maps().SelectMany(map => entries(map.path, "layers").Select(
               layer => new PluginRecord(point, $"{map.name}/{text_of(layer.entry.get("bg", (long)layer.index))}",
                                         map.path, "layers", layer.index))).ToList();

         case "asset":
            return named(point, "assets", "assets", "key");

         case "area":
            return named(point, "bestiary", "areas", "name");

         default:
            return named(point, "battle", battle_lists[point], "name");
      }
   }

   /// <summary>A record by its name.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public PluginRecord find(string point, string name)
   {
      if (point == "cell")
      {
         (string map, long x, long y) = parse_cell(name);
         PluginRecord holder = all(point).FirstOrDefault(record => record.name == map) ??
                               throw new DocumentError($"there is no map {JsonText.repr(map)}");
         return holder with { name = name, cell = (x, y) };
      }

      return all(point).FirstOrDefault(record => record.name == name) ?? throw new DocumentError(
         $"there is no {point} {JsonText.repr(name)} (a block goes on a record of the file itself)");
   }

   /// <summary>The names a reference of a kind can have.</summary>
   public List<string> names(string kind) => all(kind).Select(record => record.name).Distinct().ToList();

   /// <summary>Splits the name of a cell.</summary>
   public static (string map, long x, long y) parse_cell(string name)
   {
      return cell_name().Match(name) is { Success: true } match &&
             long.TryParse(match.Groups["x"].Value.Trim(), out long x) &&
             long.TryParse(match.Groups["y"].Value.Trim(), out long y)
         ? (match.Groups["map"].Value, x, y)
         : throw new DocumentError($"a cell is named MAP@x,y, not {JsonText.repr(name)}");
   }

   // -- a record's data -------------------------------------------------------------------------------------------

   /// <summary>A plugin's data of a record, or null.</summary>
   /// <param name="file">What the record's file holds.</param>
   /// <param name="record">The record.</param>
   /// <param name="plugin">The plugin's id.</param>
   public static object? get(JsonObject file, PluginRecord record, string plugin)
   {
      JsonObject holder = holder_of(file, record);

      if (record.cell is null)
      {
         return holder.child(EXTENSION)?.get(plugin);
      }

      JsonObject? entry = holder.child(CELL_EXTENSION)?.array(plugin)?.objects().FirstOrDefault(e => is_at(e, record));

      if (entry is null)
      {
         return null;
      }

      JsonObject block = [];

      foreach ((string key, object? value) in entry.Where(part => part.Key != AT))
      {
         block[key] = value;
      }

      return block;
   }

   /// <summary>Gives a record a plugin's data, or takes it away. Works inside a <see cref="Document.edit"/>.</summary>
   /// <param name="file">What the record's file holds.</param>
   /// <param name="record">The record.</param>
   /// <param name="plugin">The plugin's id.</param>
   /// <param name="block">The data, or null.</param>
   public static void set(JsonObject file, PluginRecord record, string plugin, JsonObject? block)
   {
      JsonObject holder = holder_of(file, record);
      string key = record.cell is null ? EXTENSION : CELL_EXTENSION;
      JsonObject blocks = holder.child_or_new(key);
      object? value = record.cell is null ? block : cells_with(blocks.array(plugin), record, block);

      if (value is null)
      {
         blocks.Remove(plugin);
      }
      else
      {
         blocks[plugin] = value;
      }

      if (blocks.Count == 0)
      {
         holder.Remove(key);
      }
   }

   /// <summary>The cells of a map that have a plugin's data.</summary>
   public static List<(long x, long y)> cells(JsonObject map, string plugin)
   {
      return map.child(CELL_EXTENSION)?.array(plugin)?.objects().Select(entry => entry.get(AT)).OfType<JsonArray>()
                .Where(at => at is [long, long]).Select(at => ((long)at[0]!, (long)at[1]!)).ToList() ?? [];
   }

   private static JsonArray? cells_with(JsonArray? old, PluginRecord record, JsonObject? block)
   {
      List<object?> kept = old?.Where(entry => entry is not JsonObject cell || !is_at(cell, record)).ToList() ?? [];

      if (block is not null)
      {
         JsonObject made = new() { [AT] = new JsonArray { record.cell!.Value.x, record.cell.Value.y } };

         foreach ((string key, object? value) in block)
         {
            made[key] = value;
         }

         kept.Add(made);
         kept = kept.OrderBy(position_of).ToList();
      }

      return kept.Count == 0 ? null : new JsonArray(kept);
   }

   private static (long x, long y) position_of(object? entry)
   {
      return entry is JsonObject cell && cell.array(AT) is [long x, long y] ? (x, y) : (long.MinValue, long.MinValue);
   }

   private static bool is_at(JsonObject entry, PluginRecord record)
   {
      return entry.array(AT) is [long x, long y] && (x, y) == record.cell;
   }

   private static JsonObject holder_of(JsonObject file, PluginRecord record)
   {
      return record.list is null ? file
         : file.array(record.list) is JsonArray list && record.index < list.Count &&
           list[record.index] is JsonObject entry ? entry
         : throw new DocumentError($"{record.path}: {record.point} {JsonText.repr(record.name)} has moved; read the " +
                                   "file again");
   }

   // -- the game's files ------------------------------------------------------------------------------------------

   private string? file(string key) => files.GetValueOrDefault(key);

   private List<(string name, string path)> maps()
   {
      return file("maps") is not string world ? []
         : read(world)?.child("maps")?.Where(map => map.Value is string).Select(
              map => (map.Key, PathText.real(Path.Combine(Path.GetDirectoryName(world)!, (string)map.Value!))))
           .ToList() ?? [];
   }

   private List<PluginRecord> named(string point, string key, string list, string name)
   {
      return file(key) is not string path ? []
         : entries(path, list).Where(found => found.entry.text(name) is not null)
           .Select(found => new PluginRecord(point, found.entry.text(name)!, path, list, found.index)).ToList();
   }

   private IEnumerable<(JsonObject entry, int index)> entries(string path, string list)
   {
      return (read(path)?.array(list) ?? []).Select((entry, i) => (entry as JsonObject, i))
                                            .Where(found => found.Item1 is not null)
                                            .Select(found => (found.Item1!, found.i));
   }

   private static string text_of(object? value) => value as string ?? JsonText.repr(value);

   [GeneratedRegex(@"\A(?<map>[^@]+)@(?<x>\s*[+-]?[0-9]+\s*),(?<y>\s*[+-]?[0-9]+\s*)\z")]
   private static partial Regex cell_name();
}
