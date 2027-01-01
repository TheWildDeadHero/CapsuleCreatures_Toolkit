using System.Collections.Frozen;
using Jade.Core.Json;

namespace Jade.Core.Compilers.Overworld;

/// <summary>A kind of plot things grow on.</summary>
/// <param name="stages">Its stages of growth.</param>
/// <param name="water">Whether it needs water.</param>
/// <param name="ripe_hours">Hours a ripe crop stays, 0 for good.</param>
/// <param name="regrow">Times a crop grows again.</param>
/// <param name="replant">Whether it replants itself.</param>
/// <param name="sprite">Its sprite's key, or 0.</param>
public sealed record PlotType(int stages, bool water, int ripe_hours, int regrow, bool replant, uint sprite);

/// <summary>A crop.</summary>
/// <param name="item">The item it gives, counted from 1.</param>
/// <param name="type">The plot type it grows on.</param>
/// <param name="stage_hours">Hours per stage.</param>
/// <param name="lowest">Items it gives at least.</param>
/// <param name="highest">Items it gives at most.</param>
/// <param name="sprite">Its sprite's key.</param>
public sealed record PlotCrop(int item, int type, int stage_hours, int lowest, int highest, uint sprite);

/// <summary>An object that is a plot.</summary>
/// <param name="map">Its map's number.</param>
/// <param name="local">Its number on the map.</param>
/// <param name="type">Its plot type.</param>
/// <param name="start">The crop it starts with, counted from 1, or 0.</param>
/// <param name="name">Its name, or "".</param>
public sealed record PlotPlace(int map, int local, int type, int start, string name);

/// <summary>A world's plots.</summary>
/// <param name="in_engine">Whether the engine keeps their state.</param>
/// <param name="types">Plot types.</param>
/// <param name="crops">Crops.</param>
/// <param name="places">Plots.</param>
/// <param name="crop_ids">The crops' names.</param>
public sealed record CompiledPlots(bool in_engine, IReadOnlyList<PlotType> types, IReadOnlyList<PlotCrop> crops,
                                   IReadOnlyList<PlotPlace> places, IReadOnlyList<string> crop_ids);

/// <summary>Compiles a world's plots.</summary>
public static class PlotCompiler
{
   private const string WHERE = "world plots";
   private const int MAX_STAGES = 8;
   private const int MAX_HOURS = 0xFFFF;
   private const int MAX_BYTE = 0xFF;
   private const int MAX_IDS = 0xFFFE;

   private static readonly string[] storages = ["engine", "game"];
   private static readonly FrozenSet<string> plot_keys = ["storage", "types", "crops", "places"];
   private static readonly FrozenSet<string> type_keys =
      ["id", "stages", "water", "ripe_hours", "regrow", "replant", "sprite"];
   private static readonly FrozenSet<string> crop_keys = ["id", "item", "type", "stage_hours", "yield", "sprite"];
   private static readonly FrozenSet<string> place_keys = ["map", "object", "type", "name", "start"];

   /// <summary>Compiles the plots, or gives null when the world has none.</summary>
   /// <param name="world">The world.</param>
   /// <param name="map_names">The maps compiled.</param>
   /// <param name="world_maps">Every map of the world.</param>
   /// <param name="objects">The maps' objects.</param>
   /// <param name="read_items">Reads the game's items; null when the world names no battle data.</param>
   public static CompiledPlots? compile(JsonObject world, IReadOnlyList<string> map_names,
                                        IReadOnlyList<string> world_maps,
                                        IReadOnlyDictionary<string, MapObjects> objects,
                                        Func<IReadOnlyList<string>?> read_items)
   {
      if (!world.TryGetValue("plots", out object? raw))
      {
         return null;
      }

      JsonObject plots = Rules.keys(raw, plot_keys, WHERE);
      int storage = storages.position(plots.get("storage", storages[0]));

      if (storage < 0)
      {
         throw new ManifestError($"{WHERE}: storage must be one of {string.Join(", ", storages)}");
      }

      List<JsonObject> raw_types = entries(plots, "types", type_keys, $"{WHERE} type", MAX_BYTE);
      List<string> type_ids = raw_types.Select(t => t.text("id")!).ToList();

      if (type_ids.Count == 0)
      {
         throw new ManifestError($"{WHERE}: needs a type");
      }

      List<PlotType> types = raw_types.Select(read_type).ToList();
      List<JsonObject> raw_crops = entries(plots, "crops", crop_keys, $"{WHERE} crop", MAX_IDS);
      List<string> crop_ids = raw_crops.Select(c => c.text("id")!).ToList();
      IReadOnlyList<string>? items = raw_crops.Any(c => c.get("item") is string) ? read_items() : null;
      List<PlotCrop> crops = raw_crops.Select(c => read_crop(c, items, type_ids)).ToList();
      return new CompiledPlots(storage == 0, types, crops,
                               places(plots, map_names, world_maps, objects, type_ids, crop_ids, crops), crop_ids);
   }

   private static List<JsonObject> entries(JsonObject plots, string key, FrozenSet<string> allowed, string where,
                                           int most)
   {
      string message = $"{where}: a list of up to {most}";
      JsonArray raw = Manifests.list(plots, key, message);

      if (raw.Count > most)
      {
         throw new ManifestError(message);
      }

      List<JsonObject> found = raw.Select((entry, i) =>
      {
         JsonObject checked_entry = Rules.keys(entry, allowed, $"{where} {i}");
         return checked_entry.text("id") is { Length: > 0 } ? checked_entry : throw new ManifestError(
            $"{where} {i}: needs an id");
      }).ToList();
      return found.DistinctBy(e => e.text("id")).Count() == found.Count ? found : throw new ManifestError(
         $"{where}: ids must be distinct");
   }

   private static PlotType read_type(JsonObject type)
   {
      string where = $"{WHERE} type {JsonText.repr(type["id"])}";
      return new PlotType(Manifests.integer(type.get("stages"), 1, MAX_STAGES, $"{where} stages"),
                          Rules.flag(type, "water", false, $"{where} water: true or false"),
                          Manifests.integer(type.get("ripe_hours", 0L), 0, MAX_HOURS, $"{where} ripe_hours"),
                          Manifests.integer(type.get("regrow", 0L), 0, MAX_BYTE, $"{where} regrow"),
                          Rules.flag(type, "replant", false, $"{where} replant: true or false"),
                          type.TryGetValue("sprite", out object? named) ? sprite(named, $"{where} sprite") : 0);
   }

   private static PlotCrop read_crop(JsonObject crop, IReadOnlyList<string>? items, List<string> type_ids)
   {
      string where = $"{WHERE} crop {JsonText.repr(crop["id"])}";
      int item;

      if (crop.get("item") is string named)
      {
         item = (items?.position(named) ?? -1) + 1;

         if (item == 0)
         {
            throw new ManifestError($"{where}: item {JsonText.repr(named)} is no item of the world's battle data");
         }
      }
      else
      {
         item = Manifests.integer(crop.get("item"), 1, MAX_HOURS, $"{where} item");
      }

      int type = type_index(crop, type_ids, where);
      object? amount = crop.get("yield", 1L);
      (object? low, object? high) = amount is JsonArray range
         ? range.Count == 2 ? (range[0], range[1]) : (null, null)
         : (amount, amount);
      int lowest = Manifests.integer(low, 0, MAX_BYTE, $"{where} yield");
      int highest = Manifests.integer(high, lowest, MAX_BYTE,
                                      $"{where} yield (its maximum is at least its minimum)");
      return new PlotCrop(item, type, Manifests.integer(crop.get("stage_hours"), 1, MAX_HOURS, $"{where} stage_hours"),
                          lowest, highest, sprite(crop.get("sprite"), $"{where} sprite"));
   }

   private static int type_index(JsonObject entry, List<string> type_ids, string where)
   {
      int type = type_ids.position(entry.get("type"));
      return type >= 0 ? type : throw new ManifestError(
         $"{where}: unknown type {JsonText.repr(entry.get("type"))}");
   }

   private static uint sprite(object? value, string where)
   {
      return value is string text && text.StartsWith(Rules.SPRITE, StringComparison.Ordinal)
         ? Rules.key_of(text, where)
         : throw new ManifestError($"{where}: a sprite asset reference, 'sprite:NAME'");
   }

   private static List<PlotPlace> places(JsonObject plots, IReadOnlyList<string> map_names,
                                         IReadOnlyList<string> world_maps,
                                         IReadOnlyDictionary<string, MapObjects> objects, List<string> type_ids,
                                         List<string> crop_ids, List<PlotCrop> crops)
   {
      string message = $"{WHERE}: places is a list of up to {MAX_IDS}";
      JsonArray raw = Manifests.list(plots, "places", message);

      if (raw.Count > MAX_IDS)
      {
         throw new ManifestError(message);
      }

      // Plots on maps that are not compiled this time are left out.
      List<object?> wanted = raw.Where(p => !(p is JsonObject place && world_maps.holds(place.get("map")) &&
                                              !map_names.holds(place.get("map")))).ToList();
      List<PlotPlace> found = [];

      for (int i = 0; i < wanted.Count; i++)
      {
         string where = $"{WHERE} place {i}";
         JsonObject place = Rules.keys(wanted[i], place_keys, where);
         int map = map_names.position(place.get("map"));

         if (map < 0)
         {
            throw new ManifestError($"{where}: unknown map {JsonText.repr(place.get("map"))}");
         }

         int local = local_id(place, objects[map_names[map]].names, where);
         int type = type_index(place, type_ids, where);
         int start = 0;

         if (place.TryGetValue("start", out object? crop))
         {
            start = crop_ids.position(crop) + 1;

            if (start == 0)
            {
               throw new ManifestError($"{where}: unknown start crop {JsonText.repr(crop)}");
            }

            if (crops[start - 1].type != type)
            {
               throw new ManifestError($"{where}: start crop {JsonText.repr(crop)} is of another type");
            }
         }

         object? name = place.get("name");

         if (name is not null && (name is not string { Length: > 0 } || found.Any(p => p.name == (string)name)))
         {
            throw new ManifestError($"{where}: name must be a distinct name");
         }

         found.Add(new PlotPlace(map, local, type, start, name as string ?? ""));
      }

      List<(int map, int local)> keys = found.Select(p => (p.map, p.local)).ToList();
      return keys.SequenceEqual(keys.Distinct().Order()) ? found : throw new ManifestError(
         $"{WHERE}: places are listed in the world's map order, then local ID, each object once (a plot's id is " +
         "its place's index)");
   }

   private static int local_id(JsonObject place, IReadOnlyList<string> on_map, string where)
   {
      string map = JsonText.repr(place["map"]);

      if (place.get("object") is string named)
      {
         int index = on_map.position(named);
         return index >= 0 ? index : throw new ManifestError(
            $"{where}: map {map} has no object {JsonText.repr(named)}");
      }

      int local = Manifests.integer(place.get("object"), 0, MAX_BYTE, $"{where} object");
      return local < on_map.Count ? local : throw new ManifestError($"{where}: map {map} has no object {local}");
   }
}
