using Jade.Core.Compilers.Rulesets;
using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;
using static Jade.Core.Compilers.Battles.CombineCompiler;

namespace Jade.Core.Compilers.Battles;

/// <summary>Reads what combination methods take, before the rest of the battle is known.</summary>
internal static class MethodRecords
{
   private const string INPUTS = "inputs";
   private const string COUNT = "count";
   private const string SLOTS = "slots";
   private const string REQUIRES = "requires";
   private const string WHEN = "when";
   private const string VALUE = "value";

   private static readonly HashSet<string> method_keys =
   [
      "name", "label", "kind", INPUTS, "odds", "fee", "tables", "results", "level", "moves", AFTERWARDS_KEY, HELD_KEY,
      "delivery", "allow_eggs", FROM_BOXES, "messages", "cycle_steps", RESULT_CHOOSER, LISTS,
   ];

   private static readonly HashSet<string> inputs_keys = [COUNT, SLOTS];
   private static readonly HashSet<string> slot_keys = ["role", REQUIRES, ITEM, QUANTITY, AFTERWARDS_KEY];

   /// <summary>Words an input cannot be called.</summary>
   public static readonly IReadOnlyList<string> RESERVED_ROLES = new[]
   {
      "level_sum", "level_avg", "level_min", "level_max", "same_species", ValueScope.COUNT, ValueScope.CANDIDATE,
      ValueScope.RESULT, "sp", "type", "flag", "var",
   }.Order(StringComparer.Ordinal).ToList();

   /// <summary>Reads the methods.</summary>
   public static List<MethodRecord> read(object? value, int most_inputs, string where)
   {
      return FieldCompiler.named_entries(value, KEY, RulesetLimits.MAX_COMBINE_METHODS, method_keys, "methods", where,
                                         (entry, name, place) => read_method(entry, name, most_inputs, place));
   }

   private static MethodRecord read_method(JsonObject entry, string name, int most_inputs, string place)
   {
      string label = FieldCompiler.label_of(entry, name, place);
      string kind = one_of(entry.get("kind", IMMEDIATE), KINDS, $"{place}.kind");
      JsonObject inputs = check_keys(entry.get(INPUTS), inputs_keys, $"{place}.{INPUTS}");
      (int min, int max) = count_of(inputs.get(COUNT, (long)PAIR), most_inputs, $"{place}.{INPUTS}.{COUNT}");

      if (inputs.get(SLOTS) is not JsonArray slots || slots.Count != max)
      {
         throw new ManifestError($"{place}.inputs.slots: one slot per input ({max})");
      }

      List<string> roles = [];

      foreach ((int i, object? one) in slots.Index())
      {
         roles.Add(read_slot(one, kind, roles, $"{place}.inputs.slots[{i}]"));
      }

      List<JsonObject> given = slots.objects().ToList();
      return new MethodRecord(name, label, kind, min, max, roles, places_of(given), given, entry);
   }

   private static (int min, int max) count_of(object? value, int most, string place)
   {
      (object? low, object? high) = value switch
      {
         long => (value, value), JsonArray { Count: PAIR } pair => (pair[0], pair[1]), _ => (null, null),
      };
      return low is long a && high is long b && a >= 1 && a <= b && b <= most
         ? ((int)a, (int)b)
         : throw new ManifestError($"{place}: N or [min, max], 1 to {most} (the platform's max_combine_inputs)");
   }

   private static string read_slot(object? value, string kind, List<string> before, string place)
   {
      JsonObject slot = check_keys(value, slot_keys, place);

      if (!is_identifier(slot.get("role")) || before.Contains(slot.text("role")!) ||
          RESERVED_ROLES.Contains(slot.text("role")!))
      {
         throw new ManifestError($"{place}.role: a name of its own (a lower-case identifier; not " +
                                 $"{string.Join(", ", RESERVED_ROLES)})");
      }

      object? requires = slot.get(REQUIRES);

      if (requires is not null && (requires is not string text || text.Trim().Length == 0))
      {
         throw new ManifestError($"{place}.requires: an expression over the input's record (or leave it out)");
      }

      check_kind(slot, kind, place);
      return slot.text("role")!;
   }

   private static void check_kind(JsonObject slot, string kind, string place)
   {
      bool is_item = slot.ContainsKey(ITEM);
      one_of(slot.get(AFTERWARDS_KEY, AFTERWARDS[0]), is_item ? AFTERWARDS : SLOT_AFTERWARDS, $"{place}.afterwards");

      if (!is_item)
      {
         if (slot.ContainsKey(QUANTITY))
         {
            throw new ManifestError($"{place}.{QUANTITY}: only an item slot takes a quantity");
         }

         return;
      }

      if (slot.get(REQUIRES) is not null)
      {
         throw new ManifestError($"{place}.requires: an item has no record (a slot's {ITEM} says which items it " +
                                 $"takes)");
      }

      if (kind != IMMEDIATE)
      {
         throw new ManifestError($"{place}.{ITEM}: a nursery holds records only");
      }
   }

   /// <summary>Each input's number among the creatures; null for an item.</summary>
   public static List<int?> places_of(IReadOnlyList<JsonObject> slots)
   {
      List<int?> places = [];

      foreach (JsonObject slot in slots)
      {
         places.Add(slot.ContainsKey(ITEM) ? null : places.Count(place => place is not null));
      }

      return places;
   }

   /// <summary>The placeholders of messages of methods that take items.</summary>
   public static Dictionary<string, HashSet<string>> message_arguments(IReadOnlyList<MethodRecord> methods)
   {
      Dictionary<string, HashSet<string>> found = [];

      foreach (MethodRecord method in methods.Where(method => method.places.Contains(null)))
      {
         foreach (string key in (method.source.child("messages") ?? []).Values.OfType<string>())
         {
            found[key] = [ITEM];
         }
      }

      return found;
   }

   /// <summary>The fewest creatures a method takes.</summary>
   public static int fewest_creatures(IReadOnlyList<MethodRecord> methods)
   {
      return Math.Max(1, methods.Select(method => method.places.Take(method.min).Count(place => place is not null))
                                .Append(PAIR).Min());
   }

   /// <summary>The numbers of what inputs are called; null for a name that stands for two.</summary>
   /// <param name="methods">The methods.</param>
   /// <param name="items">Whether to look at the items, not the creatures.</param>
   public static OrderedDictionary<string, int?> slot_roles(IReadOnlyList<MethodRecord> methods, bool items)
   {
      OrderedDictionary<string, int?> found = [];

      foreach ((_, string role, int number) in numbered(methods, items))
      {
         if (!found.TryAdd(role, number) && found[role] != number)
         {
            found[role] = null;
         }
      }

      return found;
   }

   /// <summary>The numbers of inputs as "method.input".</summary>
   public static IEnumerable<KeyValuePair<string, int?>> qualified_roles(IReadOnlyList<MethodRecord> methods,
                                                                         bool items)
   {
      return numbered(methods, items).Select(
         one => KeyValuePair.Create($"{one.method.name}.{one.role}", (int?)one.number));
   }

   private static IEnumerable<(MethodRecord method, string role, int number)> numbered(
      IReadOnlyList<MethodRecord> methods, bool items)
   {
      return from method in methods
             from slot in method.roles.Index()
             where method.places[slot.Index] is null == items
             select (method, slot.Item, items ? slot.Index : method.places[slot.Index]!.Value);
   }

   /// <summary>Every expression of the methods, checked or not.</summary>
   public static List<string> expression_texts(object? value)
   {
      return rows(value).SelectMany(texts_of).OfType<string>().ToList();
   }

   /// <summary>The entries of a value that should be a list.</summary>
   public static IEnumerable<object?> rows(object? value) => value as JsonArray ?? [];

   /// <summary>A value of something that should be an object.</summary>
   public static object? part(object? value, string key) => (value as JsonObject)?.get(key);

   private static IEnumerable<object?> texts_of(object? method)
   {
      foreach (object? slot in rows(part(part(method, INPUTS), SLOTS)))
      {
         yield return part(slot, REQUIRES);
         yield return part(slot, QUANTITY);
      }

      yield return part(part(method, "odds"), VALUE);
      yield return part(part(method, "fee"), VALUE);
      yield return part(method, "level");

      foreach (object? rule in rows(part(method, "results")))
      {
         yield return part(rule, WHEN);
         yield return part(part(rule, "chance"), VALUE);
         yield return part(rule, "weight");

         foreach (object? matcher in rows(part(rule, "recipe")))
         {
            yield return part(matcher, WHEN);
         }

         object? pick = part(rule, "pick");
         yield return pick as string ?? part(pick, "where");
         yield return part(rule, "expression");
      }

      foreach (object? list in rows(part(method, LISTS)))
      {
         yield return part(list, "amount");
      }
   }
}
