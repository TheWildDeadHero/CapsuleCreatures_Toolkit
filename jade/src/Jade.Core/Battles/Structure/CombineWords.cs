using System.Text.RegularExpressions;
using Jade.Core.Compilers.Battles;
using Jade.Core.Json;

namespace Jade.Core.Battles.Structure;

/// <summary>The parts of combination methods, and what in them names something of the battle.</summary>
internal static partial class CombineWords
{
   public const string ROLE = "role";
   public const string REQUIRES = "requires";
   public const string INPUTS = "inputs";
   public const string SLOTS = "slots";
   public const string RESULTS = "results";
   public const string TABLES = "tables";
   public const string CELLS = "cells";
   public const string KEY = "key";
   public const string RECIPE = "recipe";
   public const string RESULT = "result";
   public const string PICK = "pick";
   public const string ORDER = "order";
   public const string WHEN = "when";
   public const string VALUE = "value";
   public const string MOVES = "moves";
   public const string SOURCES = "sources";
   public const string AMOUNTS = "amounts";
   public const string AMOUNT = "amount";
   private const string METHODS = CombineCompiler.KEY;

   /// <summary>The slots of a method.</summary>
   public static List<JsonObject> slots(JsonObject method) => [.. method.child(INPUTS)?.objects(SLOTS) ?? []];

   /// <summary>The names of a method's slots.</summary>
   public static List<string> roles(JsonObject method)
   {
      return slots(method).Select(slot => StructureWords.shown(slot.get(ROLE) ?? "")).ToList();
   }

   /// <summary>Whether a slot takes an item instead of a creature.</summary>
   public static bool is_item_slot(JsonObject slot) => slot.ContainsKey(CombineCompiler.ITEM);

   /// <summary>The names of the slots that take creatures.</summary>
   public static List<string> record_roles(JsonObject method)
   {
      return slots(method).Where(slot => !is_item_slot(slot)).Select(slot => StructureWords.shown(slot.get(ROLE) ?? ""))
         .ToList();
   }

   /// <summary>The items a slot takes.</summary>
   public static List<string> items(JsonObject slot) => slot.get(CombineCompiler.ITEM) switch
   {
      JsonArray list => list.Select(StructureWords.shown).ToList(),
      null => [],
      var one => [StructureWords.shown(one)],
   };

   /// <summary>The result rules of a method.</summary>
   public static List<JsonObject> rules(JsonObject method) => [.. method.objects(RESULTS)];

   /// <summary>The tables of a method.</summary>
   public static List<(string name, JsonObject table)> tables(JsonObject method)
   {
      return (method.child(TABLES) ?? []).Where(one => one.Value is JsonObject)
                                         .Select(one => (one.Key, (JsonObject)one.Value!)).ToList();
   }

   /// <summary>The lists a method passes on.</summary>
   public static List<JsonObject> lists(JsonObject method) => [.. method.objects(CombineCompiler.LISTS)];

   /// <summary>What gives the result moves.</summary>
   public static List<JsonObject> sources(JsonObject method) => [.. method.child(MOVES)?.objects(SOURCES) ?? []];

   /// <summary>The conditions on one creature: of slots and of recipes.</summary>
   public static IEnumerable<WordHolder> conditions(JsonObject method)
   {
      string name = named(method);

      foreach ((int i, JsonObject slot) in slots(method).Index())
      {
         if (slot.text(REQUIRES) is not null)
         {
            yield return new WordHolder(slot, REQUIRES, $"{METHODS} {name}: slot {i} {REQUIRES}",
                                        new HashSet<string>());
         }
      }

      foreach ((int i, JsonObject rule) in rules(method).Index())
      {
         foreach ((int k, object? part) in (rule.array(RECIPE) ?? []).Index())
         {
            if (part is JsonObject matcher && matcher.text(WHEN) is not null)
            {
               yield return new WordHolder(matcher, WHEN, $"{METHODS} {name}: rule {i} input {k} {WHEN}",
                                           new HashSet<string>());
            }
         }
      }
   }

   /// <summary>The expressions that read the inputs by their slots' names.</summary>
   public static IEnumerable<WordHolder> expressions(JsonObject method)
   {
      string where = $"{METHODS} {named(method)}: ";
      HashSet<string> records = [.. roles(method)];
      List<(JsonObject? holder, string key, string label)> found = [];
      found.AddRange(slots(method).Select((slot, i) => ((JsonObject?)slot, CombineCompiler.QUANTITY,
                                                        $"slot {i} {CombineCompiler.QUANTITY}")));
      found.Add((method.child("odds"), VALUE, "odds"));
      found.Add((method.child("fee"), VALUE, "fee"));
      found.Add((method, "level", "level"));

      foreach ((int i, JsonObject rule) in rules(method).Index())
      {
         found.AddRange(new[] { WHEN, "expression", "weight" }.Select(key => ((JsonObject?)rule, key,
                                                                              $"rule {i} {key}")));
         found.Add((rule.child("chance"), VALUE, $"rule {i} chance"));
         found.Add((rule, PICK, $"rule {i} {PICK}"));
         found.Add((rule.child(PICK), "where", $"rule {i} {PICK}"));
      }

      found.AddRange(lists(method).Select(list => ((JsonObject?)list, AMOUNT,
                                                   $"list {StructureWords.shown(list.get(ROLE))} {AMOUNT}")));
      return found.Where(one => one.holder?.text(one.key) is not null)
                  .Select(one => new WordHolder(one.holder!, one.key, where + one.label, records));
   }

   /// <summary>Follows an entry's new name in the methods, the nurseries and the calls.</summary>
   public static List<string> follow_entry(JsonObject data, string kind, string old, string? name)
   {
      return kind switch
      {
         BattleKinds.ITEMS => follow_item(data, old, name),
         BattleKinds.SPECIES => [.. follow_species(data, old, name),
                                 .. follow_words(data, word_of(ValueScope.SPECIES_WORD, old),
                                                 name is null ? null : word_of(ValueScope.SPECIES_WORD, name))],
         BattleKinds.TYPES => [.. follow_type(data, old, name),
                               .. follow_words(data, word_of(ValueScope.TYPE_WORD, old),
                                               name is null ? null : word_of(ValueScope.TYPE_WORD, name)),
                               .. follow_has_type(data, old, name)],
         _ => [],
      };
   }

   /// <summary>Follows a species field's new name.</summary>
   public static List<string> follow_species_field(JsonObject data, string old, string? name)
   {
      List<string> found = follow_parts(data, old, name, part_records);

      foreach (Reader reader in readers(data))
      {
         HashSet<string> parts = part_records(reader);
         found.AddRange(reader.rewrite(word =>
         {
            int dot = word.IndexOf('.');
            return dot > 0 && word[..dot] == old && !parts.Contains(old) ? $"{name ?? old}{word[dot..]}" : null;
         }, name is not null, true));

         if (reader.method is not JsonObject method)
         {
            continue;
         }

         string where = $"{METHODS} {named(method)}: ";
         tables(method).ForEach(one => one.table.follow(KEY, old, name, $"{where}table {one.name} {KEY}", found));

         foreach ((int i, JsonObject rule) in rules(method).Index())
         {
            foreach (JsonObject matcher in rule.objects(RECIPE).Where(one => one.ContainsKey(old)))
            {
               found.Add($"{where}rule {i} {RECIPE}");

               if (name is not null)
               {
                  object? value = matcher[old];
                  matcher.Remove(old);
                  matcher[name] = value;
               }
            }

            rule.child(PICK).follow(ORDER, old, name, $"{where}rule {i} {PICK} {ORDER}", found);
         }
      }

      return found;
   }

   /// <summary>Follows the new name of a species field's value.</summary>
   public static List<string> follow_field_value(JsonObject data, string field, string old, string name)
   {
      List<string> found = follow_words(data, $"{field}.{old}", $"{field}.{name}");

      foreach (JsonObject method in data.objects(METHODS))
      {
         follow_cells(method, field, old, name, found);
         follow_recipes(method, field, old, name, found);
      }

      return found;
   }

   /// <summary>Follows a role's new name.</summary>
   public static List<string> follow_role(JsonObject data, string old, string? name)
   {
      List<string> found = [];

      foreach ((string from, string to) in StructureWords.role_words(old).Zip(StructureWords.role_words(name ?? old)))
      {
         found.AddRange(follow_parts(data, from, name is null ? null : to, reader => [.. reader.records]));
      }

      foreach (JsonObject method in data.objects(METHODS))
      {
         foreach ((int i, JsonObject list) in lists(method).Index())
         {
            list.follow(ROLE, old, name, $"{METHODS} {named(method)}: list {i} {ROLE}", found);
            list.follow(AMOUNTS, old, name, $"{METHODS} {named(method)}: list {i} {AMOUNTS}", found);
         }
      }

      return found;
   }

   /// <summary>Follows the new name of a value of the transformation's context.</summary>
   public static List<string> follow_context(JsonObject data, string old, string? name)
   {
      return follow_words(data, old, name);
   }

   /// <summary>Gives a slot's words in its own method a new name.</summary>
   public static List<string> rename_slot(JsonObject method, string old, string name)
   {
      return new Reader(method, roles(method).ToHashSet(), [.. expressions(method)], []).rewrite(word =>
      {
         int dot = word.IndexOf('.');
         return dot > 0 && word[..dot] == old ? name + word[dot..] : null;
      }, true, false);
   }

   /// <summary>Gives a slot's name in the method's sources and lists a new one.</summary>
   public static List<string> rename_from(JsonObject method, string old, string name)
   {
      List<string> found = [];
      string where = $"{METHODS} {named(method)}: ";

      foreach (JsonObject source in sources(method))
      {
         source.follow("from", old, name, $"{where}move source {StructureWords.shown(source.get("kind"))} from",
                       found);
      }

      foreach (JsonObject list in lists(method))
      {
         list.follow("from", old, name, $"{where}list {StructureWords.shown(list.get(ROLE))} from", found);
      }

      return found;
   }

   private static string named(JsonObject method) => StructureWords.shown(method.get(Given.NAME));

   private static string word_of(string prefix, string name) => prefix + Checks.ident(name).ToLowerInvariant();

   private static HashSet<string> part_records(Reader reader)
   {
      return [.. reader.records, ValueScope.CANDIDATE, ValueScope.RESULT];
   }

   private static List<string> follow_words(JsonObject data, string old, string? name)
   {
      return readers(data).SelectMany(reader => reader.rewrite(word => word == old ? name ?? old : null,
                                                               name is not null, true)).ToList();
   }

   private static List<string> follow_parts(JsonObject data, string old, string? name,
                                            Func<Reader, HashSet<string>> records_of)
   {
      List<string> found = [];

      foreach (Reader reader in readers(data))
      {
         HashSet<string> records = records_of(reader);
         found.AddRange(reader.rewrite(word =>
         {
            int dot = word.IndexOf('.');
            return dot > 0 && word[(dot + 1)..] == old && records.Contains(word[..dot])
               ? $"{word[..dot]}.{name ?? old}" : null;
         }, name is not null, false));
      }

      return found;
   }

   private static List<string> follow_has_type(JsonObject data, string old, string? name)
   {
      string from = ValueScope.type_word(old);
      string to = ValueScope.type_word(name ?? old);
      List<string> found = [];

      foreach (Reader reader in readers(data))
      {
         HashSet<string> records = part_records(reader);
         found.AddRange(reader.rewrite(word =>
         {
            int dot = word.IndexOf('.');
            return word == from ? to
               : dot > 0 && word[(dot + 1)..] == from && records.Contains(word[..dot]) ? $"{word[..dot]}.{to}" : null;
         }, name is not null, true));
      }

      return found;
   }

   private static List<string> follow_species(JsonObject data, string old, string? name)
   {
      List<string> found = [];

      foreach (JsonObject method in data.objects(METHODS))
      {
         foreach ((int i, JsonObject rule) in rules(method).Index())
         {
            rule.follow_list(RECIPE, old, name, $"{METHODS} {named(method)}: rule {i} {RECIPE}", found);
            rule.follow(RESULT, old, name, $"{METHODS} {named(method)}: rule {i} {RESULT}", found);
         }
      }

      return found;
   }

   private static List<string> follow_type(JsonObject data, string old, string? name)
   {
      List<string> found = [];

      foreach (JsonObject method in data.objects(METHODS))
      {
         follow_recipes(method, CombineCompiler.TYPE, old, name, found);
         follow_cells(method, CombineCompiler.TYPE, old, name, found);
      }

      return found;
   }

   private static List<string> follow_item(JsonObject data, string old, string? name)
   {
      List<string> found = [];

      foreach (JsonObject method in data.objects(METHODS))
      {
         foreach ((int i, JsonObject slot) in slots(method).Index())
         {
            if (!items(slot).Contains(old))
            {
               continue;
            }

            found.Add($"{METHODS} {named(method)}: slot {i} {CombineCompiler.ITEM}");

            if (name is not null)
            {
               slot[CombineCompiler.ITEM] = slot.array(CombineCompiler.ITEM) is JsonArray list
                  ? new JsonArray(list.Select(one => one is string text && text == old ? name : one)) : name;
            }
         }

         follow_recipes(method, CombineCompiler.ITEM, old, name, found);
      }

      return found;
   }

   private static void follow_recipes(JsonObject method, string key, string old, string? name, List<string> found)
   {
      foreach ((int i, JsonObject rule) in rules(method).Index())
      {
         foreach (JsonObject matcher in rule.objects(RECIPE))
         {
            matcher.follow(key, old, name, $"{METHODS} {named(method)}: rule {i} {RECIPE}", found);
         }
      }
   }

   private static void follow_cells(JsonObject method, string key, string old, string? name, List<string> found)
   {
      foreach ((string table, JsonObject given) in tables(method).Where(one => one.table.text(KEY) == key))
      {
         foreach (JsonArray cell in given.array(CELLS)?.OfType<JsonArray>() ?? [])
         {
            if (!cell.Contains(old))
            {
               continue;
            }

            found.Add($"{METHODS} {named(method)}: table {table}");

            for (int i = 0; i < cell.Count && name is not null; i++)
            {
               cell[i] = cell[i] is string text && text == old ? name : cell[i];
            }
         }
      }
   }

   // The nurseries' and the calls' expressions read creatures as the methods' do.
   private static List<Reader> readers(JsonObject data)
   {
      List<Reader> readers = data.objects(METHODS)
         .Select(method => new Reader(method, roles(method).ToHashSet(), [.. expressions(method)],
                                      [.. conditions(method)]))
         .ToList();

      foreach (List<WordHolder> own in new[] { Nurseries.expressions(data), Calls.expressions(data) })
      {
         if (own.Count > 0)
         {
            readers.Add(new Reader(null, own[0].records, own, []));
         }
      }

      return readers;
   }

   private sealed record Reader(JsonObject? method, IReadOnlySet<string> records, List<WordHolder> expressions,
                                List<WordHolder> conditions)
   {
      public List<string> rewrite(Func<string, string?> renamed, bool writes, bool reads_conditions)
      {
         List<string> found = [];

         foreach (WordHolder one in reads_conditions ? expressions.Concat(conditions) : expressions)
         {
            bool is_found = false;
            string text = word().Replace(one.holder.text(one.key)!, match =>
            {
               string? now = renamed(match.Value);
               is_found |= now is not null;
               return now ?? match.Value;
            });

            if (is_found)
            {
               found.Add(one.label);

               if (writes)
               {
                  one.holder[one.key] = text;
               }
            }
         }

         return found;
      }
   }

   [GeneratedRegex(@"(?<![A-Za-z0-9_.])[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z0-9_]+)*(?![A-Za-z0-9_.])")]
   private static partial Regex word();
}
