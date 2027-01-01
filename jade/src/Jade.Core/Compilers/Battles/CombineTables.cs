using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>The groups species are in: by a species field or by their type.</summary>
/// <param name="fields">The species fields.</param>
/// <param name="types">The types.</param>
internal sealed class GroupValues(IReadOnlyList<SpeciesField> fields, IReadOnlyList<string> types)
{
   /// <summary>The names of the fields.</summary>
   public IReadOnlyList<string> names { get; } = fields.Select(field => field.name).ToList();

   /// <summary>Whether a name is a field.</summary>
   public bool has_field(object? name) => position(names, name) >= 0;

   /// <summary>The number of a field; none for the type.</summary>
   public int number_of(string key) => key == CombineCompiler.TYPE ? NONE8 : position(names, key);

   /// <summary>The number of a group.</summary>
   /// <param name="value">The group as it is written.</param>
   /// <param name="key">What the groups are.</param>
   /// <param name="where">Where it stands.</param>
   public int value(object? value, string key, string where)
   {
      if (key == CombineCompiler.TYPE)
      {
         int type = position(types, value);
         return type >= 0 ? type
            : throw new ManifestError($"{where}: {quote(value)} is not a type ({string.Join(", ", types)})");
      }

      SpeciesField field = fields[position(names, key)];

      if (value is not string word)
      {
         return integer(value, 0, field.max, where);
      }

      int index = position(field.values, word);
      return index >= 0 ? index
         : throw new ManifestError($"{where}: {quote(value)} is not a value of {quote(key)} ({listed(field.values)})");
   }
}

/// <summary>Compiles the tables of a combination method.</summary>
internal static class CombineTables
{
   /// <summary>The most tables of a method.</summary>
   public const int MAX_TABLES = 8;

   /// <summary>The most cells of a table.</summary>
   public const int MAX_CELLS = 1024;

   private static readonly HashSet<string> table_keys = ["key", "inputs", "symmetric", "cells"];

   /// <summary>Compiles the tables.</summary>
   public static List<CombineTable> compile(object? value, MethodRecord method, GroupValues groups, string where)
   {
      if ((value ?? new JsonObject()) is not JsonObject { Count: <= MAX_TABLES } given)
      {
         throw new ManifestError($"{where}: {{name: table}}, at most {MAX_TABLES}");
      }

      return given.Select(one => compile_table(one.Key, one.Value, method, groups, $"{where}.{one.Key}")).ToList();
   }

   private static CombineTable compile_table(string name, object? value, MethodRecord method, GroupValues groups,
                                             string where)
   {
      if (!is_identifier(name))
      {
         throw new ManifestError($"{where}: a table's name is a lower-case identifier");
      }

      JsonObject given = check_keys(value, table_keys, where);

      if (given.get("key") is not string key || (key != CombineCompiler.TYPE && !groups.has_field(key)))
      {
         throw new ManifestError($"{where}.key: a species field ({listed(groups.names, "none declared")}) or " +
                                 quote(CombineCompiler.TYPE));
      }

      (int first, int second) = inputs_of(given.get("inputs", new JsonArray([0L, 1L])), method, where);
      bool is_symmetric = flag(given, "symmetric", true, where);
      return given.get("cells", new JsonArray()) is JsonArray { Count: <= MAX_CELLS } cells
         ? new CombineTable(name, key, groups.number_of(key), first, second, is_symmetric,
                            cells_of(cells, key, is_symmetric, groups, where))
         : throw new ManifestError($"{where}.cells: a list of [a, b, value], at most {MAX_CELLS}");
   }

   private static (int first, int second) inputs_of(object? value, MethodRecord method, string where)
   {
      int count = method.roles.Count;

      if (value is not JsonArray { Count: PAIR } pair || pair[0] is not long first || pair[1] is not long second ||
          first < 0 || first >= count || second < 0 || second >= count || first == second)
      {
         throw new ManifestError($"{where}.inputs: two different input slots (0 to {count - 1})");
      }

      return method.places[(int)first] is not null && method.places[(int)second] is not null
         ? ((int)first, (int)second)
         : throw new ManifestError($"{where}.inputs: a table is keyed by records' species, not by an item slot");
   }

   private static List<(int a, int b, int value)> cells_of(JsonArray cells, string key, bool is_symmetric,
                                                           GroupValues groups, string where)
   {
      HashSet<(int, int)> seen = [];
      List<(int a, int b, int value)> found = [];

      foreach ((int i, object? cell) in cells.Index())
      {
         string place = $"{where}.cells[{i}]";

         if (cell is not JsonArray { Count: PAIR + 1 } row)
         {
            throw new ManifestError($"{place}: [a, b, value]");
         }

         int a = groups.value(row[0], key, place);
         int b = groups.value(row[1], key, place);
         int value = groups.value(row[PAIR], key, place);

         if (!seen.Add(is_symmetric ? (Math.Min(a, b), Math.Max(a, b)) : (a, b)))
         {
            throw new ManifestError($"{place}: the pair {quote(row[0])}, {quote(row[1])} is given twice");
         }

         found.Add((a, b, value));
      }

      return found;
   }
}
