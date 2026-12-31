using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The result rules of combination methods and the tables that they look up.</summary>
internal static class CombineRules
{
   public const string TABLE = "table";
   public const string SYMMETRIC = "symmetric";
   public const string CHANCE = "chance";
   public const string WEIGHT = "weight";
   public const string EXPRESSION = "expression";
   public const string OUT_OF = "out_of";
   public const string WHERE = "where";
   public const string CHOOSE = "choose";
   public const string ELSE = "else";
   private const string INPUTS = "inputs";
   private const string VALUES = "values";
   private const long USUAL_WEIGHT = 1;
   private const int CELL_LENGTH = 3;
   private const char OPEN = '(';
   private const char CLOSE = ')';
   private const char MATCHES = '=';

   private static readonly string[] rule_keys =
   [
      CombineWords.WHEN, CHANCE, WEIGHT, CombineWords.RECIPE, CombineWords.RESULT, TABLE, CombineWords.PICK, EXPRESSION,
   ];

   private static readonly string[] pick_words = [CombineWords.ORDER, CHOOSE, ELSE];

   /// <summary>Which species of a cell can be taken; every one only where results are offered.</summary>
   public static List<string> pick_choices(bool offers)
   {
      return CombineCompiler.PICK_CHOICES.Where(one => offers || one != CombineCompiler.EVERY).ToList();
   }

   /// <summary>Gives a method a table by types or by a species field.</summary>
   public static void add_table(BattleProject project, string method, string table, string key)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      table = free_table(one, table, null);
      Combination.LIST.change(project, () => one.child_or_new(CombineWords.TABLES)[table] =
                                 new JsonObject { [CombineWords.KEY] = key, [CombineWords.CELLS] = new JsonArray() });
   }

   /// <summary>Takes a table away that no rule uses.</summary>
   public static void remove_table(BattleProject project, string method, string table)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      table_of(one, table);
      List<int> used = CombineWords.rules(one).Index().Where(rule => rule.Item.text(TABLE) == table)
         .Select(rule => rule.Index).ToList();

      if (used.Count > 0)
      {
         throw new DocumentError($"table {JsonText.repr(table)} is used by rule(s) {string.Join(", ", used)}");
      }

      Combination.LIST.change(project, () =>
      {
         one.child(CombineWords.TABLES)!.Remove(table);
         drop_empty(one, CombineWords.TABLES);
      });
   }

   /// <summary>Renames a table; its rules follow.</summary>
   public static void rename_table(BattleProject project, string method, string old, string name)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      table_of(one, old);
      name = free_table(one, name, old);
      Combination.LIST.change(project, () =>
      {
         one.child(CombineWords.TABLES)!.rename_key(old, name);

         foreach (JsonObject rule in CombineWords.rules(one).Where(rule => rule.text(TABLE) == old))
         {
            rule[TABLE] = name;
         }
      });
   }

   /// <summary>Sets what a table looks at, whether the order matters and which inputs it reads.</summary>
   public static void set_table(BattleProject project, string method, string table, string? key = null,
                                bool? symmetric = null, (long first, long second)? inputs = null)
   {
      JsonObject given = table_of(Combination.LIST.entry(project, method), table);
      Combination.LIST.change(project, () =>
      {
         if (key is not null)
         {
            given[CombineWords.KEY] = key;
         }

         if (symmetric is bool same)
         {
            given.put(SYMMETRIC, same ? null : false);
         }

         if (inputs is (long first, long second))
         {
            given.put(INPUTS, (first, second) == (0, 1) ? null : new JsonArray([first, second]));
         }
      });
   }

   /// <summary>The filled cells of a table.</summary>
   public static List<(object? row, object? column, object? result)> cells(JsonObject table)
   {
      return (table.array(CombineWords.CELLS) ?? []).OfType<JsonArray>().Where(cell => cell.Count == CELL_LENGTH)
         .Select(cell => (cell[0], cell[1], cell[^1])).ToList();
   }

   /// <summary>The values that a table by this key has rows and columns for.</summary>
   public static List<string> key_values(BattleProject project, string? key)
   {
      return key == CombineCompiler.TYPE ? project.battle.data.names(BattleKinds.TYPES)
         : project.merged().named(SpeciesFields.KEY, key ?? "")?.texts(VALUES) ?? [];
   }

   /// <summary>Fills a cell of a table, or empties it.</summary>
   public static void set_cell(BattleProject project, string method, string table, object? row, object? column,
                               object? value)
   {
      JsonObject given = table_of(Combination.LIST.entry(project, method), table);
      bool same = given.get(SYMMETRIC) is not false;
      Combination.LIST.change(project, () =>
      {
         JsonArray list = given.array_or_new(CombineWords.CELLS);
         list.RemoveAll(cell => cell is JsonArray { Count: CELL_LENGTH } old &&
                                (Equals((old[0], old[1]), (row, column)) ||
                                 (same && Equals((old[0], old[1]), (column, row)))));

         if (value is not null && list.Count >= CombineTables.MAX_CELLS)
         {
            throw new DocumentError($"a table holds at most {CombineTables.MAX_CELLS} cells");
         }

         if (value is not null)
         {
            list.Add(new JsonArray([row, column, value]));
         }
      });
   }

   /// <summary>The kind of a rule: recipe, table or expression.</summary>
   public static string kind_of(JsonObject rule) => CombineCompiler.RULE_KINDS.FirstOrDefault(rule.ContainsKey) ?? "";

   /// <summary>Gives a method one more rule.</summary>
   public static void add(BattleProject project, string method, JsonObject rule, int? at = null)
   {
      JsonObject one = Combination.LIST.entry(project, method);

      if (CombineWords.rules(one).Count >= CombineCompiler.MAX_RULES)
      {
         throw new DocumentError($"at most {CombineCompiler.MAX_RULES} rules");
      }

      if (kind_of(rule).Length == 0)
      {
         throw new DocumentError($"a rule is one of {string.Join(", ", CombineCompiler.RULE_KINDS)}");
      }

      Combination.LIST.change(project, () => one.array_or_new(CombineWords.RESULTS)
                                                .insert(JsonValues.copy_object(rule), at));
   }

   /// <summary>Takes a rule away; the last one stays.</summary>
   public static void remove(BattleProject project, string method, int index)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      JsonObject rule = rule_of(one, index);

      if (CombineWords.rules(one).Count == 1)
      {
         throw new DocumentError("a method needs a result rule");
      }

      Combination.LIST.change(project, () => one.array(CombineWords.RESULTS)!.take(rule));
   }

   /// <summary>Exchanges a rule with a neighbour.</summary>
   public static void move(BattleProject project, string method, int index, int by)
   {
      JsonObject one = Combination.LIST.entry(project, method);
      JsonObject rule = rule_of(one, index);

      if (index + by >= 0 && index + by < CombineWords.rules(one).Count)
      {
         Combination.LIST.change(project, () => one.array(CombineWords.RESULTS)!.move(rule, by));
      }
   }

   /// <summary>Gives a rule's part a value; nothing takes it away.</summary>
   public static void set(BattleProject project, string method, int index, string part, object? value)
   {
      set(project, method, index, [(part, value)]);
   }

   /// <summary>Gives several parts of a rule values in one change.</summary>
   public static void set(BattleProject project, string method, int index,
                          IReadOnlyList<(string key, object? value)> parts)
   {
      JsonObject rule = rule_of(Combination.LIST.entry(project, method), index);
      List<string> unknown = parts.Select(one => one.key).Except(rule_keys).Order(StringComparer.Ordinal).ToList();

      if (unknown.Count > 0)
      {
         throw new DocumentError($"unknown rule part(s) {string.Join(", ", unknown)}");
      }

      Combination.LIST.change(project, () =>
      {
         foreach ((string key, object? value) in parts)
         {
            rule.put(key, value is "" ? null : JsonValues.copy(value));
         }
      });
   }

   /// <summary>Sets how likely a rule is.</summary>
   public static void set_chance(BattleProject project, string method, int index, string? value, long? out_of = null)
   {
      JsonObject? chance = null;

      if (Given.is_filled(value))
      {
         chance = new JsonObject { [CombineWords.VALUE] = value.Trim() };
         chance.put(OUT_OF, out_of == CombineCompiler.DEFAULT_OUT_OF ? null : out_of);
      }

      set(project, method, index, CHANCE, chance);
   }

   /// <summary>Sets a rule's weight among the offered results.</summary>
   public static void set_weight(BattleProject project, string method, int index, string? value)
   {
      set(project, method, index, WEIGHT, weight_of(value));
   }

   /// <summary>A typed weight; null for the usual one.</summary>
   public static object? weight_of(string? text)
   {
      object? value = Asked.expression(text);
      return value is USUAL_WEIGHT ? null : value;
   }

   /// <summary>A rule's chance as text.</summary>
   public static string chance_text(JsonObject rule)
   {
      return rule.child(CHANCE) is not JsonObject chance ? ""
         : $"{StructureWords.shown(chance.get(CombineWords.VALUE))} in " +
           StructureWords.shown(chance.get(OUT_OF, (long)CombineCompiler.DEFAULT_OUT_OF));
   }

   /// <summary>What a recipe's text asks of each input: names and field=value.</summary>
   public static JsonArray read_recipe(string text)
   {
      List<string> parts = [""];
      int depth = 0;

      foreach (char letter in text)
      {
         depth += letter == OPEN ? 1 : letter == CLOSE ? -1 : 0;

         if (letter == ',' && depth == 0)
         {
            parts.Add("");
         }
         else
         {
            parts[^1] += letter;
         }
      }

      return new JsonArray(parts.Select(part => part.Trim()).Where(part => part.Length > 0).Select(part =>
         part.IndexOf(MATCHES) is int at and >= 0
            ? new JsonObject { [part[..at].Trim()] = Asked.number_or_name(part[(at + 1)..].Trim()) } : (object)part));
   }

   /// <summary>A recipe as the text that is typed for it.</summary>
   public static string recipe_text(JsonObject rule)
   {
      return string.Join(", ", (rule.array(CombineWords.RECIPE) ?? []).Select(one => one is JsonObject match
         ? string.Join(", ", match.Select(pair => $"{pair.Key}={StructureWords.shown(pair.Value)}"))
         : StructureWords.shown(one)));
   }

   /// <summary>A rule in one line.</summary>
   public static string describe(JsonObject rule)
   {
      string when = rule.text(CombineWords.WHEN) is string condition ? $" when {condition}" : "";
      when += chance_text(rule) is { Length: > 0 } chance ? $" chance {chance}" : "";
      when += rule.ContainsKey(WEIGHT) ? $" weight {StructureWords.shown(rule[WEIGHT])}" : "";
      return kind_of(rule) switch
      {
         CombineWords.RECIPE => $"recipe {recipe_line(rule)} -> " +
                                $"{StructureWords.shown(rule.get(CombineWords.RESULT))}{when}",
         TABLE => $"table {StructureWords.shown(rule[TABLE])}{pick_line(rule)}{when}",
         EXPRESSION => $"expression {StructureWords.shown(rule[EXPRESSION])}{when}",
         _ => "",
      };
   }

   /// <summary>How a table rule picks a species of a cell.</summary>
   public static JsonObject pick_of(JsonObject rule) => rule.get(CombineWords.PICK) switch
   {
      string where => new JsonObject { [WHERE] = where },
      JsonObject pick => pick,
      _ => [],
   };

   /// <summary>A method's table by name.</summary>
   public static JsonObject table_of(JsonObject method, string table)
   {
      return method.child(CombineWords.TABLES)?.child(table) ?? throw new DocumentError(
         $"no table {JsonText.repr(table)} in {method.text(Given.NAME)} " +
         $"(tables: {NamedList.or_none(CombineWords.tables(method).Select(one => one.name))})");
   }

   /// <summary>Takes a key away whose list or object is empty.</summary>
   public static void drop_empty(JsonObject holder, string key)
   {
      if (holder.get(key) is JsonArray { Count: 0 } or JsonObject { Count: 0 })
      {
         holder.Remove(key);
      }
   }

   private static string recipe_line(JsonObject rule)
   {
      return string.Join(" + ", (rule.array(CombineWords.RECIPE) ?? []).Select(one => one is JsonObject match
         ? string.Join(", ", match.Select(pair => $"{pair.Key} {StructureWords.shown(pair.Value)}"))
         : StructureWords.shown(one)));
   }

   private static string pick_line(JsonObject rule)
   {
      JsonObject pick = pick_of(rule);
      List<string> parts = [.. pick.ContainsKey(WHERE) ? [$"where {StructureWords.shown(pick[WHERE])}"] : (string[])[],
                            .. pick_words.Where(pick.ContainsKey).Select(key =>
                                                                         $"{key} {StructureWords.shown(pick[key])}")];
      return parts.Count > 0 ? $" pick {string.Join(", ", parts)}" : "";
   }

   private static string free_table(JsonObject method, string name, string? current)
   {
      name = name.Trim();
      return name.Length > 0 && (name == current || method.child(CombineWords.TABLES)?.child(name) is null) ? name
         : throw new DocumentError($"a table needs a name of its own (got {JsonText.repr(name)})");
   }

   private static JsonObject rule_of(JsonObject method, int index)
   {
      List<JsonObject> rules = CombineWords.rules(method);
      return index >= 0 && index < rules.Count ? rules[index] : throw new DocumentError(
         $"rule {index}: {method.text(Given.NAME)} has rules 0 to {rules.Count - 1}");
   }
}
