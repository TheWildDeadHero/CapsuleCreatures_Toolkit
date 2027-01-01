using Jade.Core.Compilers.Bestiaries;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;
using static Jade.Core.Compilers.Bestiaries.BestiaryFormat;

namespace Jade.Core.Bestiaries;

/// <content>Edits of parameters, their values and areas.</content>
public static partial class BestiaryEdits
{
   private const string PARAMETERS = "parameters";
   private const string AREAS = "areas";
   private const string MAPS = "maps";
   private const string DEFAULT = "default";
   private static readonly string[] declaration_keys = ["name", "kind"];

   /// <summary>The kinds a parameter can have.</summary>
   public static IReadOnlyList<string> parameter_kinds { get; } = [.. kinds, LIST];

   /// <summary>What a kind's parameter can set besides its name and kind.</summary>
   /// <exception cref="DocumentError">There is no such kind.</exception>
   public static List<string> settings_of(string kind)
   {
      return parameter_kinds.Contains(kind)
         ? keys[kind == AREA ? AREA_PARAMETER : kind].Except(declaration_keys).Order(PythonText.order).ToList()
         : throw new DocumentError(
            $"unknown parameter kind {JsonText.repr(kind)} (kinds: {string.Join(", ", parameter_kinds)})");
   }

   /// <summary>Adds a parameter.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="parameter">Its name.</param>
   /// <param name="kind">Its kind.</param>
   /// <param name="settings">Its settings, or null.</param>
   /// <param name="index">Its place, or null for the end.</param>
   public static void add_parameter(this Bestiary bestiary, string? parameter, string kind,
                                    JsonObject? settings = null, int? index = null)
   {
      string name = clean(parameter, "parameter");
      refuse_taken(Bestiary.names(bestiary.parameters), name, "a parameter");
      JsonObject made = new() { [NAME] = name, ["kind"] = kind };
      check_settings(kind, settings ?? []);

      foreach ((string key, object? value) in settings ?? [])
      {
         made[key] = JsonValues.copy(value);
      }

      bestiary.change($"Add parameter {name}", data => insert(data.array_or_new(PARAMETERS), made, index));
   }

   /// <summary>Removes a parameter with every entry's value of it.</summary>
   /// <returns>How many values went.</returns>
   public static int remove_parameter(this Bestiary bestiary, string name)
   {
      bestiary.parameter(name);
      int count = 0;
      bestiary.change($"Remove parameter {name}", data =>
      {
         remove(data.array(PARAMETERS), NAME, name);
         drop_subject(data, name);
         count = drop_values(data, name);
      });
      return count;
   }

   /// <summary>Renames a parameter; values, rules and tasks follow.</summary>
   /// <returns>How many values followed.</returns>
   public static int rename_parameter(this Bestiary bestiary, string old, string? new_name)
   {
      string name = clean(new_name, "parameter");
      bestiary.parameter(old);

      if (name == old)
      {
         return 0;
      }

      refuse_taken(Bestiary.names(bestiary.parameters), name, "a parameter");
      int count = 0;
      bestiary.change($"Rename parameter {old}", data =>
      {
         bestiary.parameter(old)[NAME] = name;
         count = rename_values(data, old, name);
         rename_subject(data, old, name);
      });
      return count;
   }

   /// <summary>Moves a parameter up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_parameter(this Bestiary bestiary, string name, int by)
   {
      bestiary.parameter(name);
      return swap(bestiary, $"Move parameter {name}", PARAMETERS,
                  Bestiary.names(bestiary.parameters).IndexOf(name), by);
   }

   /// <summary>Changes a parameter's kind and settings. Another kind drops the settings of the old one.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="name">The parameter.</param>
   /// <param name="kind">Its kind, or null to keep it.</param>
   /// <param name="settings">The settings to change; null takes one out.</param>
   /// <param name="drops_values">Whether every entry's value of it goes.</param>
   /// <returns>How many values went.</returns>
   public static int set_parameter(this Bestiary bestiary, string name, string? kind = null,
                                   JsonObject? settings = null, bool drops_values = false)
   {
      string new_kind = kind ?? bestiary.parameter(name).text("kind") ?? "";
      bestiary.parameter(name);
      check_settings(new_kind, (settings ?? []).Where(setting => setting.Value is not null));
      int count = 0;
      bestiary.change($"Parameter {name}", data =>
      {
         JsonObject parameter = bestiary.parameter(name);

         if (parameter.text("kind") != new_kind)
         {
            foreach (string key in parameter.Keys.Except([.. declaration_keys, "storage"]).ToList())
            {
               parameter.Remove(key);
            }

            parameter["kind"] = new_kind;
         }

         foreach ((string key, object? value) in settings ?? [])
         {
            if (value is null)
            {
               parameter.Remove(key);
            }
            else
            {
               parameter[key] = JsonValues.copy(value);
            }
         }

         count = drops_values ? drop_values(data, name) : 0;
      });
      return count;
   }

   /// <summary>Sets an entry's value of a parameter; null: the parameter's default.</summary>
   public static void set_value(this Bestiary bestiary, string key, string parameter, object? value)
   {
      bestiary.entry(key);
      bestiary.parameter(parameter);
      bestiary.change($"{key} {parameter}", data =>
      {
         if (value is not null)
         {
            values(data).child_or_new(key)[parameter] = JsonValues.copy(value);
         }
         else
         {
            values(data).child(key)?.Remove(parameter);
            tidy(data, key);
         }
      });
   }

   // -- areas -----------------------------------------------------------------------------------------------------

   /// <summary>Adds an area.</summary>
   /// <param name="bestiary">The bestiary.</param>
   /// <param name="area">Its name.</param>
   /// <param name="maps">Its maps, or null for none.</param>
   public static void add_area(this Bestiary bestiary, string? area, IReadOnlyList<string>? maps = null)
   {
      string name = clean(area, "area");
      refuse_taken(bestiary.area_names, name, "an area");
      bestiary.change($"Add area {name}", data => data.array_or_new(AREAS).Add(
         new JsonObject { [NAME] = name, [MAPS] = new JsonArray(maps ?? []) }));
   }

   /// <summary>Removes an area that no value names; the habitats' changes drop it.</summary>
   public static void remove_area(this Bestiary bestiary, string name)
   {
      bestiary.area(name);

      if (users_of_area(bestiary, name) is { Count: > 0 } users)
      {
         throw new DocumentError($"area {JsonText.repr(name)} is still used by: {string.Join(", ", users)}");
      }

      string? habitat = bestiary.function(HABITAT)?.text(NAME);
      bestiary.change($"Remove area {name}", data =>
      {
         remove(data.array(AREAS), NAME, name);

         foreach (string key in values(data).Keys.ToList())
         {
            if (habitat is not null && values(data).child(key)?.child(habitat) is JsonObject changes)
            {
               changes.array(ADD)?.RemoveAll(name.Equals);
               changes.array(REMOVE)?.RemoveAll(name.Equals);
               tidy_override(data, key, habitat);
            }
         }
      });
   }

   /// <summary>Renames an area; values, defaults and the habitats' changes follow.</summary>
   /// <returns>How many of them followed.</returns>
   public static int rename_area(this Bestiary bestiary, string old, string? new_name)
   {
      string name = clean(new_name, "area");
      bestiary.area(old);

      if (name == old)
      {
         return 0;
      }

      refuse_taken(bestiary.area_names, name, "an area");
      List<string> naming = parameters_of(bestiary.data, AREA);
      string? habitat = bestiary.function(HABITAT)?.text(NAME);
      int count = 0;

      void follow(JsonObject from, string key)
      {
         object? value = from.get(key);

         if (names_it(value, old))
         {
            from[key] = value is JsonArray list ? renamed(list, old, name) : name;
            count++;
         }
      }

      bestiary.change($"Rename area {old}", data =>
      {
         bestiary.area(old)[NAME] = name;

         foreach (JsonObject parameter in bestiary.parameters.Where(p => naming.Contains(p.text(NAME) ?? "")))
         {
            follow(parameter, DEFAULT);
         }

         foreach (JsonObject given in values(data).Values.OfType<JsonObject>())
         {
            naming.ForEach(parameter => follow(given, parameter));

            if (habitat is not null && given.child(habitat) is JsonObject changes)
            {
               follow(changes, ADD);
               follow(changes, REMOVE);
            }
         }
      });
      return count;
   }

   /// <summary>Moves an area up or down.</summary>
   /// <returns>Its place.</returns>
   public static int move_area(this Bestiary bestiary, string name, int by)
   {
      bestiary.area(name);
      return swap(bestiary, $"Move area {name}", AREAS, bestiary.area_names.IndexOf(name), by);
   }

   /// <summary>Sets an area's maps.</summary>
   public static void set_area_maps(this Bestiary bestiary, string name, IEnumerable<string> maps)
   {
      bestiary.area(name);
      JsonArray list = new(maps.Distinct());
      bestiary.change($"Area {name} maps", _ => bestiary.area(name)[MAPS] = list);
   }

   /// <summary>Puts a map into an area, or takes it out.</summary>
   public static void set_area_map(this Bestiary bestiary, string name, string map, bool is_in)
   {
      IEnumerable<string> maps = Bestiary.maps_of(bestiary.area(name));
      bestiary.set_area_maps(name, is_in ? maps.Append(map) : maps.Where(m => m != map));
   }

   /// <summary>The parameters whose values are of a kind, alone or in a list.</summary>
   internal static List<string> parameters_of(JsonObject data, string kind)
   {
      return Bestiary.names(data.array(PARAMETERS)?.objects().Where(
         p => p.text("kind") == kind || (p.text("kind") == LIST && p.text("of") == kind)) ?? []);
   }

   private static bool names_it(object? value, string name)
   {
      return name.Equals(value) || (value is JsonArray list && list.Contains(name));
   }

   private static List<string> users_of_area(Bestiary bestiary, string name)
   {
      List<string> naming = parameters_of(bestiary.data, AREA);
      return
      [
         .. bestiary.data.child("values")?.SelectMany(entry => naming
            .Where(parameter => names_it((entry.Value as JsonObject)?.get(parameter), name))
            .Select(parameter => $"{entry.Key} {parameter}")) ?? [],
         .. bestiary.parameters.Where(p => naming.Contains(p.text(NAME) ?? "") && names_it(p.get(DEFAULT), name))
                               .Select(p => $"parameter {p.text(NAME)} default"),
      ];
   }

   private static void check_settings(string kind, IEnumerable<KeyValuePair<string, object?>> settings)
   {
      List<string> allowed = settings_of(kind);
      List<string> unknown = settings.Select(s => s.Key).Except(allowed).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"a {kind} parameter has no {string.Join(", ", unknown)} (it takes: " +
                                 $"{string.Join(", ", allowed)})");
      }
   }

   /// <summary>Drops every entry's value of a parameter or function.</summary>
   private static int drop_values(JsonObject data, string name)
   {
      int count = values(data).Values.OfType<JsonObject>().Count(given => given.Remove(name));
      values(data).Keys.ToList().ForEach(key => tidy(data, key));
      return count;
   }

   private static int rename_values(JsonObject data, string old, string name)
   {
      return values(data).Values.OfType<JsonObject>().Count(given => rename_key(given, old, name));
   }
}
