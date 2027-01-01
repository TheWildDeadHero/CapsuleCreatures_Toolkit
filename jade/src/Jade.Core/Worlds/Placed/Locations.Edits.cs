using System.Text.RegularExpressions;
using Jade.Core.Compilers.Overworld;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Worlds;

/// <content>Edits of the locations; those of the world file are called inside an edit of it.</content>
public static partial class Locations
{
   private static readonly string[] style_fields = [FRAME, "ink", "shadow", "fill", "border", "frames", "slide"];

   [GeneratedRegex("^#[0-9A-Fa-f]{6}$")]
   private static partial Regex color_pattern { get; }

   /// <summary>Sets the transition of warps that name none; null removes it.</summary>
   public static void set_transition(JsonObject world, string? name)
   {
      if (name is null)
      {
         world.Remove("transition");
      }
      else
      {
         world["transition"] = EventCompiler.TRANSITIONS.Contains(name)
            ? name
            : throw new DocumentError($"transition is one of {string.Join(", ", EventCompiler.TRANSITIONS)}");
      }
   }

   // -- banner styles ----------------------------------------------------------------------------------------------

   /// <summary>Adds a banner style.</summary>
   public static void add_style(JsonObject world, string name)
   {
      check_key(name, "banner style");

      if (styles(world).ContainsKey(name))
      {
         throw new DocumentError($"there is a banner style {JsonText.repr(name)} already");
      }

      if (styles(world).Count >= LocationCompiler.MAX_STYLES)
      {
         throw new DocumentError($"a world has up to {LocationCompiler.MAX_STYLES} banner styles");
      }

      world.child_or_new(STYLES)[name] = new JsonObject();
   }

   /// <summary>Changes settings of a banner style; one that is null goes back to its default.</summary>
   /// <param name="world">The world file.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="name">The style.</param>
   /// <param name="given">The settings.</param>
   public static void set_style(JsonObject world, string folder, string name, JsonObject given)
   {
      JsonObject style = styles(world).child(name) ?? throw new DocumentError($"no banner style {JsonText.repr(name)}");
      List<string> unknown = given.Keys.Except(style_fields).Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"a banner style has no field(s) {string.Join(", ", unknown)} (known: " +
                                 $"{string.Join(", ", style_fields)})");
      }

      foreach ((string key, object? value) in given)
      {
         if (value is null)
         {
            style.Remove(key);
         }
         else
         {
            style[key] = checked_setting(folder, key, value);
         }
      }
   }

   private static object checked_setting(string folder, string key, object value)
   {
      switch (key)
      {
         case "frames":
            return value is long and >= 1 and <= LocationCompiler.MAX_BANNER_FRAMES ? value : throw new DocumentError(
               $"frames (how long the banner stays) is 1-{LocationCompiler.MAX_BANNER_FRAMES}");

         case "slide":
            return value is long and >= 1 and <= LocationCompiler.MAX_BANNER_SLIDE ? value : throw new DocumentError(
               $"slide (frames to slide in) is 1-{LocationCompiler.MAX_BANNER_SLIDE}");

         case FRAME:
            return value is string { Length: > 0 } path ? relative(folder, path)
                                                        : throw new DocumentError("frame is a 24x24 PNG");

         default:
            return value is string color && color_pattern.IsMatch(color) ? color.ToLowerInvariant()
               : throw new DocumentError(
               $"{key} is a #rrggbb color, got {JsonText.repr(value)}");
      }
   }

   /// <summary>Renames a banner style, also in the locations that use it.</summary>
   public static void rename_style(JsonObject world, string old, string name)
   {
      if (!styles(world).ContainsKey(old))
      {
         throw new DocumentError($"no banner style {JsonText.repr(old)}");
      }

      check_key(name, "banner style");

      if (styles(world).ContainsKey(name))
      {
         throw new DocumentError($"there is a banner style {JsonText.repr(name)} already");
      }

      world[STYLES] = renamed(styles(world), old, name);

      foreach (JsonObject location in all(world).Values.OfType<JsonObject>().Where(l => l.text(BANNER) == old))
      {
         location[BANNER] = name;
      }
   }

   /// <summary>Removes a banner style no location uses.</summary>
   public static void remove_style(JsonObject world, string name)
   {
      if (!styles(world).ContainsKey(name))
      {
         throw new DocumentError($"no banner style {JsonText.repr(name)}");
      }

      List<string> users = all(world).Where(l => l.Value is JsonObject location && location.text(BANNER) == name)
                                     .Select(l => l.Key).ToList();

      if (users.Count > 0)
      {
         throw new DocumentError($"banner style {JsonText.repr(name)} is used by {string.Join(", ", users)}; give " +
                                 $"them " +
                                 "another first");
      }

      remove_from(world, STYLES, name);
   }

   private static JsonObject renamed(JsonObject section, string old, string name)
   {
      JsonObject changed = [];

      foreach ((string key, object? value) in section)
      {
         changed[key == old ? name : key] = value;
      }

      return changed;
   }

   private static void remove_from(JsonObject world, string section, string key)
   {
      JsonObject all = world.child(section)!;
      all.Remove(key);

      if (all.Count == 0)
      {
         world.Remove(section);
      }
   }

   private static void check_key(string key, string what)
   {
      if (string.IsNullOrWhiteSpace(key))
      {
         throw new DocumentError($"a {what} needs a key");
      }
   }

   // -- locations --------------------------------------------------------------------------------------------------

   /// <summary>Adds a location.</summary>
   /// <param name="world">The world file.</param>
   /// <param name="key">What maps name.</param>
   /// <param name="name">The banner's text.</param>
   /// <param name="banner">Its banner style, or null for no banner.</param>
   public static void add(JsonObject world, string key, string name, string? banner)
   {
      check_key(key, LOCATION);

      if (all(world).ContainsKey(key))
      {
         throw new DocumentError($"there is a location {JsonText.repr(key)} already");
      }

      if (all(world).Count >= LocationCompiler.MAX_LOCATIONS)
      {
         throw new DocumentError($"a world has up to {LocationCompiler.MAX_LOCATIONS} locations");
      }

      JsonObject location = new() { ["name"] = checked_name(name) };

      if (banner is not null)
      {
         location[BANNER] = checked_banner(world, banner);
      }

      world.child_or_new(LOCATIONS)[key] = location;
   }

   /// <summary>Changes a location's banner text.</summary>
   public static void set_name(JsonObject world, string key, string name) => find(world, key)["name"] =
      checked_name(name);

   /// <summary>Changes a location's banner style; null: no banner.</summary>
   public static void set_banner(JsonObject world, string key, string? banner)
   {
      JsonObject location = find(world, key);

      if (banner is null)
      {
         location.Remove(BANNER);
      }
      else
      {
         location[BANNER] = checked_banner(world, banner);
      }
   }

   private static string checked_name(string name)
   {
      if (string.IsNullOrWhiteSpace(name))
      {
         throw new DocumentError("a location needs a name (the banner's text)");
      }

      int length = name.EnumerateRunes().Count();
      return length <= LocationCompiler.MAX_NAME ? name : throw new DocumentError(
         $"{JsonText.repr(name)} is {length} characters; a banner fits {LocationCompiler.MAX_NAME}");
   }

   private static string checked_banner(JsonObject world, string banner)
   {
      return styles(world).ContainsKey(banner) ? banner : throw new DocumentError(
         $"no banner style {JsonText.repr(banner)} (styles: {listed(styles(world).Keys)})");
   }

   /// <summary>Renames a location, also in the maps and the levels of the worlds tree that name it.</summary>
   public static void rename(World world, string old, string name)
   {
      JsonObject data = world.file.data;

      if (!all(data).ContainsKey(old))
      {
         throw new DocumentError($"no location {JsonText.repr(old)}");
      }

      check_key(name, LOCATION);

      if (all(data).ContainsKey(name))
      {
         throw new DocumentError($"there is a location {JsonText.repr(name)} already");
      }

      edit_with_maps(world, old, "Rename location", () =>
      {
         data[LOCATIONS] = renamed(all(data), old, name);
         RegionRules.rename(data, [LOCATION], old, name);
      }, map => map[LOCATION] = name);
   }

   /// <summary>Removes a location; its maps are in none then. Refused while a level of the worlds tree names it.
   /// </summary>
   /// <returns>Those maps.</returns>
   public static List<string> remove(World world, string key)
   {
      find(world.file.data, key);

      if (RegionRules.users(world.file.data, [LOCATION], key) is { Count: > 0 } levels)
      {
         throw new DocumentError($"location {JsonText.repr(key)} is named by {string.Join(", ", levels)}: clear " +
                                 "those rules first");
      }

      return edit_with_maps(world, key, "Remove location", () => remove_from(world.file.data, LOCATIONS, key),
                            map => map.Remove(LOCATION));
   }

   /// <summary>Changes the world file and every map of a location as one undo step.</summary>
   private static List<string> edit_with_maps(World world, string key, string label, Action change,
                                              Action<JsonObject> change_map)
   {
      List<string> maps = maps_of(world, key);
      EditGroup.run(label, () =>
      {
         world.file.edit(label, change);

         foreach (Document map in maps.Select(world.map))
         {
            map.edit(label, () => change_map(map.data));
         }
      });
      return maps;
   }

   /// <summary>Puts a map into a location; null: into none.</summary>
   public static void set_map(JsonObject world, JsonObject map, string? key)
   {
      if (key is null)
      {
         map.Remove(LOCATION);
      }
      else
      {
         find(world, key);
         map[LOCATION] = key;
      }
   }

   // -- previews --------------------------------------------------------------------------------------------------

   /// <summary>Sets when a location's preview shows; null removes the preview.</summary>
   public static void set_preview(JsonObject world, string key, string? show)
   {
      JsonObject location = find(world, key);

      if (show is null)
      {
         location.Remove(PREVIEW);
         return;
      }

      if (!SHOWS.Contains(show))
      {
         throw new DocumentError($"a preview shows {string.Join(" or ", SHOWS)}");
      }

      JsonObject preview = location.child(PREVIEW) ?? new JsonObject { [SEQUENCES] = new JsonArray() };

      if (show == ALWAYS)
      {
         preview.Remove("show");
      }
      else
      {
         preview["show"] = show;
      }

      location[PREVIEW] = preview;
   }

   /// <summary>Adds a preview sequence.</summary>
   /// <param name="world">The world file.</param>
   /// <param name="folder">Its folder.</param>
   /// <param name="key">The location.</param>
   /// <param name="sequence">The sequence file.</param>
   /// <param name="when">The conditions it needs, or null.</param>
   /// <returns>Its number.</returns>
   public static int add_sequence(JsonObject world, string folder, string key, string sequence,
                                  IReadOnlyList<string>? when = null)
   {
      JsonObject location = find(world, key);
      JsonObject preview = location.child(PREVIEW) ?? [];
      JsonArray entries = preview.array(SEQUENCES) ?? [];

      if (entries.Count >= LocationCompiler.MAX_PREVIEWS)
      {
         throw new DocumentError($"a preview has up to {LocationCompiler.MAX_PREVIEWS} sequences");
      }

      if (sequence.Length == 0)
      {
         throw new DocumentError("a preview entry needs a sequence file");
      }

      JsonObject entry = [];

      if (checked_conditions(world, when) is JsonArray conditions)
      {
         entry[WHEN] = conditions;
      }

      entry[SEQUENCE] = relative(folder, sequence);
      entries.Add(entry);
      preview[SEQUENCES] = entries;
      location[PREVIEW] = preview;
      return entries.Count - 1;
   }

   /// <summary>Changes a preview entry's sequence file.</summary>
   public static void set_sequence(JsonObject world, string folder, string key, int index, string sequence)
   {
      sequence_entry(world, key, index)[SEQUENCE] = relative(folder, sequence);
   }

   /// <summary>Changes the conditions of a preview entry; null or none: it always plays.</summary>
   public static void set_when(JsonObject world, string key, int index, IReadOnlyList<string>? when)
   {
      JsonObject entry = sequence_entry(world, key, index);

      if (checked_conditions(world, when) is JsonArray conditions)
      {
         entry[WHEN] = conditions;
      }
      else
      {
         entry.Remove(WHEN);
      }
   }

   /// <summary>Removes a preview entry; the preview goes with its last one.</summary>
   public static void remove_sequence(JsonObject world, string key, int index)
   {
      sequence_entry(world, key, index);
      JsonObject location = find(world, key);
      JsonArray entries = location.child(PREVIEW)!.array(SEQUENCES)!;
      entries.RemoveAt(index);

      if (entries.Count == 0)
      {
         location.Remove(PREVIEW);
      }
   }

   private static JsonObject sequence_entry(JsonObject world, string key, int index)
   {
      List<JsonObject> entries = sequences(world, key);
      return index >= 0 && index < entries.Count
         ? entries[index]
         : throw new DocumentError($"location {JsonText.repr(key)} has no preview entry {index}");
   }

   private static JsonArray? checked_conditions(JsonObject world, IReadOnlyList<string>? when)
   {
      if (when is not { Count: > 0 })
      {
         return null;
      }

      List<string> known = condition_names(world);
      return when.FirstOrDefault(name => !known.Contains(name)) is string unknown
         ? throw new DocumentError($"no encounter condition {JsonText.repr(unknown)} (the world's: {listed(known)})")
         : new JsonArray(when);
   }

   private static List<string> condition_names(JsonObject world)
   {
      return (world.array("encounter_conditions") ?? [])
         .Select(c => c as string ?? (c as JsonObject)?.text("name")).OfType<string>().ToList();
   }

   private static string relative(string folder, string path)
   {
      return Path.IsPathRooted(path) ? PathText.relative(path, folder) : path.Replace('\\', '/');
   }

   // -- another world's -------------------------------------------------------------------------------------------

   /// <summary>Brings along the locations that maps from another world name.</summary>
   /// <param name="world">The world they come into.</param>
   /// <param name="source">The world they are from.</param>
   /// <param name="new_maps">The maps' copies by their new names; one whose location the source lacks loses it.</param>
   /// <returns>What came along, in lines.</returns>
   public static List<string> import(World world, World source, IReadOnlyDictionary<string, JsonObject> new_maps)
   {
      JsonObject data = world.file.data;
      JsonObject source_data = source.file.data;
      List<string> wanted = [];
      List<string> dropped = [];

      foreach ((string name, JsonObject map) in new_maps)
      {
         if (map.get(LOCATION) is not object given ||
             (given is string key && (all(data).ContainsKey(key) || wanted.Contains(key))))
         {
            continue;
         }

         if (given is string found && all(source_data).child(found) is not null)
         {
            wanted.Add(found);
         }
         else
         {
            dropped.Add(name);
            map.Remove(LOCATION);
         }
      }

      List<string> lines = dropped.Count == 0 ? [] :
         [$"locations: maps {string.Join(", ", dropped)} named a location the source lacks; they are in none"];

      if (wanted.Count == 0)
      {
         return lines;
      }

      if (all(data).Count + wanted.Count > LocationCompiler.MAX_LOCATIONS)
      {
         throw new DocumentError($"the world would have more than {LocationCompiler.MAX_LOCATIONS} locations");
      }

      List<string> new_styles = [];
      List<string> new_conditions = [];
      JsonObject copies = [];

      foreach (string key in wanted)
      {
         copies[key] = import_copy(world, source, key, new_styles, new_conditions);
      }

      world.file.edit("Import locations", () =>
      {
         foreach (string name in new_styles)
         {
            JsonObject style = JsonValues.copy_object(styles(source_data).child(name)!);

            if (style.text(FRAME) is string frame)
            {
               style[FRAME] = moved(world, source, frame);
            }

            data.child_or_new(STYLES)[name] = style;
         }

         foreach (string condition in new_conditions)
         {
            data.array_or_new("encounter_conditions").Add(condition);
         }

         foreach ((string key, object? location) in copies)
         {
            data.child_or_new(LOCATIONS)[key] = location;
         }
      });
      lines.Add($"locations {string.Join(", ", wanted)}" +
                (new_styles.Count > 0 ? $" (banner styles {string.Join(", ", new_styles)})" : "") +
                (new_conditions.Count > 0 ? $" (encounter conditions {string.Join(", ", new_conditions)})" : ""));
      return lines;
   }

   /// <summary>A location's copy for another world; notes the styles and conditions that world lacks.</summary>
   private static JsonObject import_copy(World world, World source, string key, List<string> new_styles,
                                         List<string> new_conditions)
   {
      JsonObject location = JsonValues.copy_object(all(source.file.data).child(key)!);

      if (location.text(BANNER) is string banner && !styles(world.file.data).ContainsKey(banner) &&
          !new_styles.Contains(banner))
      {
         if (styles(source.file.data).child(banner) is null)
         {
            location.Remove(BANNER);
         }
         else
         {
            new_styles.Add(banner);
         }
      }

      List<string> known = condition_names(world.file.data);

      foreach (JsonObject entry in location.child(PREVIEW)?.array(SEQUENCES)?.objects() ?? [])
      {
         if (entry.text(SEQUENCE) is string path)
         {
            entry[SEQUENCE] = moved(world, source, path);
         }

         new_conditions.AddRange(conditions_of(entry).Where(c => !known.Contains(c) && !new_conditions.Contains(c)));
      }

      return location;
   }

   /// <summary>A path of the source world, relative to the other.</summary>
   private static string moved(World world, World source, string path)
   {
      return PathText.relative(source.full_path(path), world.file.folder);
   }
}
