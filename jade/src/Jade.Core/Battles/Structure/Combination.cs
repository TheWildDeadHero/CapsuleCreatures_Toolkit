using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>One combination method in a list.</summary>
internal sealed record MethodRow(int index, string name, string label, string kind, long min, long max,
                                 List<string> roles, string delivery, string afterwards, string held_items, int rules,
                                 List<string> tables, List<string> users);

/// <summary>The combination methods: what creatures and items can be combined to.</summary>
internal static class Combination
{
   public const string KEY = CombineCompiler.KEY;
   public const string KIND = "kind";
   public const string LABEL = "label";
   public const string DELIVERY = "delivery";
   public const string EGGS = "allow_eggs";
   public const string LEVEL = "level";
   public const string ODDS = "odds";
   public const string FEE = "fee";
   public const string REQUIRES = "requires";
   public const int MOST = RulesetLimits.MAX_COMBINE_METHODS;
   public const int FEWEST_INPUTS = 1;
   public const int LONGEST_LABEL = 16;
   private const string INPUTS = "inputs";
   private const string COUNT = "count";
   private const string SLOTS = "slots";
   private const string ROLE = "role";
   private const string RESULTS = "results";
   private const string MESSAGES = "messages";
   private const string VALUE = "value";
   private const string INPUT = "input";
   private const string RENAME = "Rename combination method";
   private const string SCRIPT_WORD = "combine";
   private const int USUAL_COUNT = 2;

   private static readonly string[] logic_lists = [KEY];
   private static readonly string[] item_role_lists = ["combine_items"];
   private static readonly string[] first_roles = ["first", "second"];
   private static readonly string[] script_words =
      ["open", "run", "preview", "status", "fee", "options", "option"];

   public static readonly NamedList LIST = new(KEY, "combination method", MOST);

   /// <summary>The most inputs a method can have on a platform.</summary>
   public static int most_inputs => PlatformLimits.of(null).max_combine_inputs;

   /// <summary>What happens to a slot's input afterwards; an item can't be changed.</summary>
   public static List<string> slot_afterwards(bool is_item)
   {
      return CombineCompiler.SLOT_AFTERWARDS.Where(one => !is_item || one != "changed").ToList();
   }

   /// <summary>The methods' slots as the effect compiler knows them; what does not compile yet is left out.</summary>
   public static List<MethodRecord> records(JsonObject data)
   {
      List<MethodRecord> found = [];

      foreach (JsonObject one in data.objects(KEY).Where(one => one.text(Given.NAME) is not null))
      {
         try
         {
            found.AddRange(MethodRecords.read(new JsonArray([one]), new PlatformLimits().max_combine_inputs, KEY));
         }
         catch (Compilers.ManifestError)
         {
            (long min, long max) = count_of(one);
            List<JsonObject> slots = CombineWords.slots(one);
            found.Add(new MethodRecord(one.text(Given.NAME)!, "", CombineCompiler.IMMEDIATE, (int)min, (int)max,
                                       CombineWords.roles(one), MethodRecords.places_of(slots), slots, one));
         }
      }

      return found;
   }

   public static (long min, long max) count_of(JsonObject method)
   {
      object? count = method.child(INPUTS)?.get(COUNT, (long)USUAL_COUNT);
      return count is long one ? (one, one) : Given.is_pair(count, out long low, out long high) ? (low, high)
         : (USUAL_COUNT, USUAL_COUNT);
   }

   public static bool offers_results(JsonObject method) => chooser_of(method) != CombineCompiler.RESULT_CHOOSERS[0];

   public static string chooser_of(JsonObject method)
   {
      return method.text(CombineCompiler.RESULT_CHOOSER) ?? CombineCompiler.RESULT_CHOOSERS[0];
   }

   public static List<MethodRow> rows(BattleProject project)
   {
      return LIST.all(project).Select((one, i) =>
      {
         string name = one.text(Given.NAME)!;
         (long min, long max) = count_of(one);
         return new MethodRow(i, name, word(one, LABEL, name), word(one, KIND, CombineCompiler.IMMEDIATE), min, max,
                              CombineWords.roles(one), word(one, DELIVERY, CombineCompiler.DELIVERIES[0]),
                              word(one, CombineCompiler.AFTERWARDS_KEY, CombineCompiler.AFTERWARDS[0]),
                              word(one, CombineCompiler.HELD_KEY, CombineCompiler.HELD_ITEMS[0]),
                              CombineWords.rules(one).Count,
                              CombineWords.tables(one).Select(table => table.name).ToList(),
                              LogicReferences.users(project, KEY, name));
      }).ToList();

      static string word(JsonObject one, string key, string usual) => StructureWords.shown(one.get(key, usual));
   }

   public static void add(BattleProject project, string name, int count = USUAL_COUNT, int? at = null)
   {
      name = LIST.check_name(project, name);
      LIST.check_room(project);

      if (count < FEWEST_INPUTS || count > most_inputs)
      {
         throw new DocumentError($"inputs: {FEWEST_INPUTS} to {most_inputs} (got {count})");
      }

      List<string> roles = usual_roles(count).Take(count).ToList();
      LIST.insert(project, new JsonObject
      {
         [Given.NAME] = name, [KIND] = CombineCompiler.IMMEDIATE,
         [INPUTS] = new JsonObject
         {
            [COUNT] = (long)count, [SLOTS] = new JsonArray(roles.Select(role => new JsonObject { [ROLE] = role })),
         },
         [RESULTS] = new JsonArray([new JsonObject { ["expression"] = $"{roles[0]}.species" }]),
      }, at);
   }

   /// <summary>The scripts that name a method.</summary>
   public static List<string> script_users(BattleProject project, string name)
   {
      return ScriptUses.find(project, new System.Text.RegularExpressions.Regex(
                                $@"\b{SCRIPT_WORD}\s+({string.Join('|', script_words)})\s+" +
                                $@"{System.Text.RegularExpressions.Regex.Escape(name)}\b"));
   }

   public static void remove(BattleProject project, string name)
   {
      LIST.entry(project, name);
      List<string> found =
      [
         .. LogicReferences.users(project, KEY, name),
         .. script_users(project, name),
         .. Nurseries.follow_method(project.merged(), name, null),
      ];
      found.AddRange(input_users(project, name).Where(user => !found.Contains(user)));

      if (found.Count > 0)
      {
         throw new DocumentError($"combination method {JsonText.repr(name)} is used by {string.Join(", ", found)}");
      }

      LIST.remove(project, name);
   }

   /// <returns>The places that followed.</returns>
   public static List<string> rename(BattleProject project, string old, string name)
   {
      name = LIST.check_name(project, name, old);
      JsonObject one = LIST.entry(project, old);
      List<string> places = [];
      LIST.change(project, () =>
      {
         one[Given.NAME] = name;
         List<string> nurseries = Nurseries.follow_method(project.merged(), old, name);
         List<string> inputs = [];

         foreach (string role in CombineWords.roles(one))
         {
            inputs.AddRange(rename_input(project, $"{old}.{role}", $"{name}.{role}"));
            inputs.AddRange(LogicReferences.follow(project, item_role_lists, $"{old}.{role}", $"{name}.{role}",
                                                   RENAME));
         }

         places.AddRange(LogicReferences.follow(project, logic_lists, old, name, RENAME));
         places.AddRange(inputs.Distinct().Order(StringComparer.Ordinal));
         places.AddRange(nurseries.Select(place => $"structure: {place}"));
      });
      return [.. places, .. ScriptUses.follow(project, SCRIPT_WORD, script_words, old, name)];
   }

   public static void set_kind(BattleProject project, string name, string kind)
   {
      LIST.set(project, name, KIND, Asked.choice(kind, CombineCompiler.KINDS, KIND));
   }

   public static void set_delivery(BattleProject project, string name, string delivery)
   {
      set_choice(project, name, DELIVERY, delivery, CombineCompiler.DELIVERIES, DELIVERY);
   }

   public static void set_afterwards(BattleProject project, string name, string after)
   {
      set_choice(project, name, CombineCompiler.AFTERWARDS_KEY, after, CombineCompiler.AFTERWARDS, "afterwards");
   }

   public static void set_held_items(BattleProject project, string name, string where)
   {
      set_choice(project, name, CombineCompiler.HELD_KEY, where, CombineCompiler.HELD_ITEMS, "held items");
   }

   public static void set_result_chooser(BattleProject project, string name, string who)
   {
      set_choice(project, name, CombineCompiler.RESULT_CHOOSER, who, CombineCompiler.RESULT_CHOOSERS, "result chooser");
   }

   public static void set_flag(BattleProject project, string name, string key, bool on)
   {
      LIST.set(project, name, key, on, false);
   }

   public static void set_level(BattleProject project, string name, string expression)
   {
      LIST.set(project, name, LEVEL, Given.is_filled(expression) ? expression.Trim() : null,
               CombineCompiler.DEFAULT_LEVEL);
   }

   /// <summary>Sets the odds or the fee.</summary>
   public static void set_value(BattleProject project, string name, string key, string? expression)
   {
      LIST.set(project, name, key, Given.is_filled(expression) ? new JsonObject { [VALUE] = expression.Trim() } : null);
   }

   public static void set_count(BattleProject project, string name, long low, long high)
   {
      if (low < FEWEST_INPUTS || low > high || high > most_inputs)
      {
         throw new DocumentError($"inputs: {FEWEST_INPUTS} <= min <= max <= {most_inputs} (got {low}, {high})");
      }

      JsonObject one = LIST.entry(project, name);
      LIST.change(project, () =>
      {
         JsonObject inputs = one.child_or_new(INPUTS);
         JsonArray slots = inputs.array_or_new(SLOTS);
         List<string> roles = CombineWords.roles(one);

         while (slots.Count < high)
         {
            string role = usual_roles((int)high).First(role => !roles.Contains(role));
            roles.Add(role);
            slots.Add(new JsonObject { [ROLE] = role });
         }

         slots.RemoveRange((int)high, slots.Count - (int)high);
         inputs[COUNT] = low == high ? low : new JsonArray([low, high]);
      });
   }

   /// <summary>Makes a slot take items (their names between commas), or a creature again.</summary>
   public static void set_slot_item(BattleProject project, string name, int slot, string? items)
   {
      JsonObject one = slot_of(LIST.entry(project, name), slot);
      LIST.change(project, () =>
      {
         List<string> names = Asked.names(items ?? "");

         if (names.Count == 0)
         {
            one.Remove(CombineCompiler.ITEM);
            one.Remove(CombineCompiler.QUANTITY);
            return;
         }

         one[CombineCompiler.ITEM] = names.Count == 1 ? names[0] : new JsonArray(names);
         one.Remove(REQUIRES);

         if (one.text(CombineCompiler.AFTERWARDS_KEY) is not string after || !slot_afterwards(true).Contains(after))
         {
            one.Remove(CombineCompiler.AFTERWARDS_KEY);
         }
      });
   }

   public static void set_slot_quantity(BattleProject project, string name, int slot, string? quantity)
   {
      JsonObject one = slot_of(LIST.entry(project, name), slot);
      object? value = Asked.expression(quantity) is object given and not 1L ? given : null;

      if (value is not null && !CombineWords.is_item_slot(one))
      {
         throw new DocumentError($"slot {slot} takes a record: only an item slot has a quantity");
      }

      LIST.change(project, () => one.put(CombineCompiler.QUANTITY, value));
   }

   public static void set_slot_afterwards(BattleProject project, string name, int slot, string? after)
   {
      JsonObject one = slot_of(LIST.entry(project, name), slot);

      if (after is not null)
      {
         Asked.choice(after, slot_afterwards(CombineWords.is_item_slot(one)), "afterwards");
      }

      LIST.change(project, () => one.put(CombineCompiler.AFTERWARDS_KEY, after));
   }

   public static void set_slot_requires(BattleProject project, string name, int slot, string? requires)
   {
      JsonObject one = slot_of(LIST.entry(project, name), slot);
      LIST.change(project, () => one.put(REQUIRES, Given.is_filled(requires) ? requires.Trim() : null));
   }

   /// <returns>The places that followed.</returns>
   public static List<string> rename_slot(BattleProject project, string name, int slot, string role)
   {
      JsonObject method = LIST.entry(project, name);
      JsonObject one = slot_of(method, slot);
      string old = StructureWords.shown(one.get(ROLE) ?? "");
      role = role.Trim();

      if (role != old && CombineWords.roles(method).Contains(role))
      {
         throw new DocumentError($"slot role {JsonText.repr(role)} is taken");
      }

      List<string> places = [];
      LIST.change(project, () =>
      {
         if (role.Length == 0 || role == old)
         {
            return;
         }

         one[ROLE] = role;
         places.AddRange(CombineWords.rename_slot(method, old, role));
         places.AddRange(CombineWords.rename_from(method, old, role));
         follow_in_logic($"{name}.{old}", $"{name}.{role}");

         if (LIST.all(project).All(other => ReferenceEquals(other, method) || !CombineWords.roles(other).Contains(old)))
         {
            follow_in_logic(old, role);
         }
      });
      return places;

      void follow_in_logic(string from, string to)
      {
         places.AddRange(rename_input(project, from, to));
         places.AddRange(LogicReferences.follow(project, item_role_lists, from, to, RENAME));
      }
   }

   public static void set_message(BattleProject project, string name, string moment, string? key)
   {
      Asked.choice(moment, CombineCompiler.MOMENTS, "moment");
      key = string.IsNullOrEmpty(key) ? null : key;

      if (key is not null && !StepEffects.message_choices(project).Contains(key))
      {
         throw new DocumentError($"{JsonText.repr(key)} is not one of the battle's messages");
      }

      JsonObject one = LIST.entry(project, name);
      LIST.change(project, () =>
      {
         JsonObject given = one.child(MESSAGES) ?? [];
         given.put(moment, key);
         one.put(MESSAGES, given.Count == 0 ? null
                    : new JsonObject(CombineCompiler.MOMENTS.Where(given.ContainsKey)
                                                            .Select(x => KeyValuePair.Create(x, given[x]))));
      });
   }

   public static List<string> message_uses(BattleProject project, string key, string? name = null)
   {
      List<string> found = [];

      foreach (JsonObject one in LIST.all(project))
      {
         foreach (string moment in one.child(MESSAGES)?.Keys.ToList() ?? [])
         {
            one.child(MESSAGES).follow(moment, key, name, $"{KEY} {one[Given.NAME]}: {MESSAGES}.{moment}", found);
         }
      }

      return found;
   }

   /// <summary>The messages that can name an item, because their method takes one.</summary>
   public static Dictionary<string, HashSet<string>> message_arguments(BattleProject project)
   {
      return LIST.all(project).Where(one => CombineWords.slots(one).Any(CombineWords.is_item_slot))
                 .SelectMany(one => (one.child(MESSAGES) ?? []).Values.OfType<string>()).Distinct()
                 .ToDictionary(key => key, _ => new HashSet<string> { CombineCompiler.ITEM });
   }

   private static JsonObject slot_of(JsonObject method, int slot)
   {
      List<JsonObject> slots = CombineWords.slots(method);
      return slot >= 0 && slot < slots.Count ? slots[slot] : throw new DocumentError(
         $"slot {slot}: {method.text(Given.NAME)} has slots 0 to {slots.Count - 1}");
   }

   private static IEnumerable<string> usual_roles(int count)
   {
      return Enumerable.Range(0, count).Select(i => i < first_roles.Length ? first_roles[i] : $"in{i}")
                       .Concat(Enumerable.Range(1, int.MaxValue - 1).Select(i => $"in{i}"));
   }

   private static void set_choice(BattleProject project, string name, string key, string value,
                                  IReadOnlyList<string> choices, string what)
   {
      LIST.set(project, name, key, Asked.choice(value, choices, what), choices[0]);
   }

   // The methods' inputs which logic reads as input.METHOD.ROLE.
   private static List<string> input_users(BattleProject project, string name)
   {
      return CombineWords.roles(LIST.entry(project, name)).SelectMany(role => (IEnumerable<string>)
      [
         .. rename_input(project, $"{name}.{role}", null),
         .. LogicReferences.per_owner(LogicReferences.follow(project, item_role_lists, $"{name}.{role}")),
      ]).Distinct().Order(StringComparer.Ordinal).ToList();
   }

   private static List<string> rename_input(BattleProject project, string old, string? name)
   {
      string from = $"{INPUT}.{old}";
      string to = $"{INPUT}.{name}";
      List<string> found = [];

      foreach (LogicSource shared in LogicSource.all(project))
      {
         LogicSource source = name is null ? shared : shared.copy();
         Dictionary<int, string?> changes = [];

         foreach ((int i, (JsonObject node, OwnerSpan span)) in source.owners.Index())
         {
            if (replace(node))
            {
               changes[i] = LogicSource.format(node);
               found.Add($"{source.file}: {span.kind} {span.name}");
            }
         }

         if (changes.Count > 0 && name is not null)
         {
            LogicOwners.write(source.document, source.splice(changes), RENAME + " (logic)");
         }
      }

      return found;

      bool replace(object? node)
      {
         bool is_changed = false;

         foreach (string key in (node as JsonObject)?.Keys.ToList() ?? [])
         {
            JsonObject one = (JsonObject)node!;

            if (one[key] is string text && (text == from || text.StartsWith(from + ".", StringComparison.Ordinal)))
            {
               one[key] = name is null ? text : to + text[from.Length..];
               is_changed = true;
            }
            else
            {
               is_changed |= replace(one[key]);
            }
         }

         foreach (object? one in node as JsonArray ?? [])
         {
            is_changed |= replace(one);
         }

         return is_changed;
      }
   }
}
