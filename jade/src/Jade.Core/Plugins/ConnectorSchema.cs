using System.Text;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Plugins;

/// <summary>A field of a plugin's data, as its connector describes it.</summary>
/// <param name="data">The description: "type", "default" or "required", "title", "help" and the type's own
/// keys.</param>
internal sealed class ConnectorField(JsonObject data)
{
   private const string EVERY_ITEM = "*";

   /// <summary>Its type: integer, number, boolean, choice, text, ref, list, block or json.</summary>
   public string type { get; } = data.text("type") ?? "json";

   /// <summary>Whether it may be left out.</summary>
   public bool has_default => data.ContainsKey("default");

   /// <summary>What it is when it is left out.</summary>
   public object? missing => JsonValues.copy(data.get("default"));

   /// <summary>Its name for the user, or null.</summary>
   public string? title => data.text("title");

   /// <summary>What it means.</summary>
   public string help => data.text("help") ?? "";

   /// <summary>The smallest value of a number.</summary>
   public double lowest => number(data.get("minimum"));

   /// <summary>The largest value of a number.</summary>
   public double highest => number(data.get("maximum"));

   /// <summary>The values of a choice.</summary>
   public IReadOnlyList<string> choices => data.array("choices")?.OfType<string>().ToList() ?? [];

   /// <summary>The kind of thing a reference names.</summary>
   public string kind => data.text("kind") ?? "";

   /// <summary>The fields of a block by their keys.</summary>
   public OrderedDictionary<string, ConnectorField> fields
   {
      get
      {
         OrderedDictionary<string, ConnectorField> found = [];

         foreach ((string key, object? value) in data.child("fields") ?? [])
         {
            found[key] = new ConnectorField((JsonObject)value!);
         }

         return found;
      }
   }

   private ConnectorField? item => data.child("item") is JsonObject described ? new ConnectorField(described) : null;

   /// <summary>What is wrong with a value, a line for each problem.</summary>
   /// <param name="value">The value.</param>
   /// <param name="where">Its place, for the messages.</param>
   public List<string> check(object? value, string where)
   {
      switch (type)
      {
         case "integer":
            return value is not (long or System.Numerics.BigInteger)
               ? [$"{where}: a whole number is needed, not {JsonText.repr(value)}"]
               : in_range(value, where);

         case "number":
            return value is not (long or System.Numerics.BigInteger or double)
               ? [$"{where}: a number is needed, not {JsonText.repr(value)}"]
               : in_range(value, where);

         case "boolean":
            return value is bool ? [] : [$"{where}: true or false is needed, not {JsonText.repr(value)}"];

         case "choice":
            return value is string name && choices.Contains(name) ? []
               : [$"{where}: one of {string.Join(", ", choices)} is needed, not {JsonText.repr(value)}"];

         case "text":
            long longest = data.integer("max_length", 0);
            return value is not string text ? [$"{where}: text is needed, not {JsonText.repr(value)}"]
               : characters(text) <= longest ? []
               : [$"{where}: at most {longest} characters ({characters(text)} given)"];

         case "ref":
            return value is string { Length: > 0 } || (value is null && has_default && data.get("default") is null) ? []
               : [$"{where}: the name of a {kind} is needed, not {JsonText.repr(value)}"];

         case "list":
            return check_list(value, where);

         case "block":
            return check_block(value, where);

         default:
            return [];
      }
   }

   /// <summary>A block with the defaults of its missing fields; a field that must be given stays missing.</summary>
   public JsonObject complete(JsonObject block)
   {
      JsonObject made = [];

      foreach ((string key, ConnectorField field) in fields)
      {
         if (!block.ContainsKey(key) && !field.has_default)
         {
            continue;
         }

         object? value = block.ContainsKey(key) ? block[key] : field.missing;
         made[key] = field.type == "block" && value is JsonObject inner ? field.complete(inner) : value;
      }

      return made;
   }

   /// <summary>A block to start with: a value for each field that must be given, where there is an obvious
   /// one.</summary>
   public JsonObject start()
   {
      JsonObject made = [];

      foreach ((string key, ConnectorField field) in fields.Where(entry => !entry.Value.has_default))
      {
         object? value = field.type switch
         {
            "choice" => field.choices.FirstOrDefault(),
            "integer" or "number" => field.data_of("minimum"),
            "boolean" => false,
            "text" => "",
            "list" => new JsonArray(),
            _ => null,
         };

         if (value is not null)
         {
            made[key] = value;
         }
      }

      return made;
   }

   /// <summary>Where a block names things of a kind: the keys down to each reference, "*" for each item of a list.
   /// </summary>
   public List<IReadOnlyList<string>> references(string of_kind)
   {
      switch (type)
      {
         case "ref":
            return kind == of_kind ? [[]] : [];

         case "list":
            return item?.references(of_kind).Select(IReadOnlyList<string> (rest) => [EVERY_ITEM, .. rest]).ToList() ??
                   [];

         default:
            return fields.SelectMany(entry => entry.Value.references(of_kind)
                                                   .Select(IReadOnlyList<string> (rest) => [entry.Key, .. rest]))
                         .ToList();
      }
   }

   /// <summary>Renames what a reference in a block names.</summary>
   /// <param name="value">The block; it is changed.</param>
   /// <param name="path">The keys down to the reference, from <see cref="references"/>.</param>
   /// <param name="old">The name.</param>
   /// <param name="name">The new name, or null to only look.</param>
   /// <returns>How often the old name was there.</returns>
   public static int rename(object? value, ReadOnlySpan<string> path, string old, string? name)
   {
      if (path is not [string step, .. var rest])
      {
         return 0;
      }

      int found = 0;

      if (step == EVERY_ITEM && value is JsonArray list)
      {
         for (int i = 0; i < list.Count; i++)
         {
            if (rest.Length > 0)
            {
               found += rename(list[i], rest, old, name);
            }
            else if (list[i] is string text && text == old)
            {
               found++;
               list[i] = name ?? old;
            }
         }
      }
      else if (value is JsonObject block && block.ContainsKey(step))
      {
         if (rest.Length > 0)
         {
            found += rename(block[step], rest, old, name);
         }
         else if (block.text(step) == old)
         {
            found++;
            block[step] = name ?? old;
         }
      }

      return found;
   }

   private object? data_of(string key) => data.get(key);

   private List<string> in_range(object value, string where)
   {
      double given = number(value);
      return given >= lowest && given <= highest ? [] :
      [
         $"{where}: {JsonText.number_text(value)} is outside {JsonText.number_text(data["minimum"]!)}.." +
         $"{JsonText.number_text(data["maximum"]!)}",
      ];
   }

   private List<string> check_list(object? value, string where)
   {
      if (value is not JsonArray list)
      {
         return [$"{where}: a list is needed, not {JsonText.repr(value)}"];
      }

      long most = data.integer("max_items", 0);
      return list.Count > most
         ? [$"{where}: at most {most} entries ({list.Count} given)"]
         : list.SelectMany((entry, i) => item?.check(entry, $"{where}[{i}]") ?? []).ToList();
   }

   private List<string> check_block(object? value, string where)
   {
      if (value is not JsonObject block)
      {
         return [$"{where}: an object is needed, not {JsonText.repr(value)}"];
      }

      OrderedDictionary<string, ConnectorField> known = fields;
      List<string> unknown = block.Keys.Where(key => !known.ContainsKey(key)).Order(PythonText.order).ToList();

      if (unknown.Count > 0)
      {
         string has = known.Count == 0 ? "none" : string.Join(", ", known.Keys);
         return [$"{where}: unknown key(s) {string.Join(", ", unknown)} (it has {has})"];
      }

      return known.SelectMany(entry =>
         block.ContainsKey(entry.Key) ? entry.Value.check(block[entry.Key], $"{where}.{entry.Key}")
         : entry.Value.has_default ? []
         : (IEnumerable<string>)[$"{where}: {entry.Key} is needed"]).ToList();
   }

   private static int characters(string text) => text.EnumerateRunes().Count();

   private static double number(object? value)
   {
      return value switch
      {
         long whole => whole,
         double real => real,
         System.Numerics.BigInteger large => (double)large,
         _ => 0,
      };
   }
}
