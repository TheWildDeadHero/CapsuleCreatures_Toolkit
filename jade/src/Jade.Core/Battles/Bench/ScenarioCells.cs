using Jade.Core.Compilers.Battles;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Bench;

/// <summary>What a column of a scenario's table holds.</summary>
internal enum CellForm
{
   /// <summary>A whole number.</summary>
   Number,

   /// <summary>A name; "-" is a stated none.</summary>
   Name,

   /// <summary>Names; "-" is an empty place.</summary>
   Names,

   /// <summary>Names with a signed number.</summary>
   Stages,

   /// <summary>Names with a number.</summary>
   Counts,

   /// <summary>Names with a number, or one per move slot.</summary>
   Pools,
}

/// <summary>A column of a scenario's table: the key it shows, its heading and what it holds.</summary>
internal sealed record ScenarioColumn(string key, string title, CellForm form);

/// <summary>The parties, members and pokes of a scenario as rows of texts.</summary>
internal static class ScenarioCells
{
   private const string EMPTY = "-";
   private const string SEPARATOR = ",";
   private const string SLOT_SEPARATOR = "/";

   /// <summary>The columns of the parties.</summary>
   public static readonly IReadOnlyList<ScenarioColumn> PARTIES =
   [
      new("side", "Side", CellForm.Number), new("controller", "Controller", CellForm.Name),
      new("flags", "Flags", CellForm.Names), new(ScenarioWords.PARTY_DATA, "Party of the data", CellForm.Name),
   ];

   /// <summary>The columns of a party's members.</summary>
   public static readonly IReadOnlyList<ScenarioColumn> MEMBERS =
   [
      new("species", "Species", CellForm.Name), new("level", "Level", CellForm.Number),
      new("item", "Item", CellForm.Name), new("trait", "Trait", CellForm.Name),
      new("moves", "Moves", CellForm.Names), new("hp", "HP", CellForm.Number),
      new("status", "Status", CellForm.Name), new("resources", "Resources", CellForm.Pools),
   ];

   /// <summary>The columns of the pokes.</summary>
   public static readonly IReadOnlyList<ScenarioColumn> POKES =
   [
      new("party", "Party", CellForm.Number), new("member", "Member", CellForm.Number),
      new("hp", "HP", CellForm.Number), new("status", "Status", CellForm.Name),
      new("status_counter", "Status turns", CellForm.Number), new("status_aux", "Confusion", CellForm.Number),
      new("counters", "Counters", CellForm.Counts), new("item", "Item", CellForm.Name),
      new("volatiles", "Volatiles", CellForm.Names), new("stages", "Stages", CellForm.Stages),
      new("resources", "Resources", CellForm.Pools),
   ];

   /// <summary>The texts of a row.</summary>
   public static List<string> texts(JsonObject row, IReadOnlyList<ScenarioColumn> columns)
   {
      return columns.Select(column => !row.TryGetValue(column.key, out object? value) ? ""
         : value is null ? EMPTY : text(value, column.form)).ToList();
   }

   /// <summary>A row from its texts. What has no column stays as it was.</summary>
   /// <param name="texts">The texts.</param>
   /// <param name="columns">Their columns.</param>
   /// <param name="old">The row as it was, or null.</param>
   /// <exception cref="DocumentError">A text is not what its column holds.</exception>
   public static JsonObject row(IReadOnlyList<string> texts, IReadOnlyList<ScenarioColumn> columns, JsonObject? old)
   {
      JsonObject made = [];

      foreach ((ScenarioColumn column, string text) in columns.Zip(texts))
      {
         if (Given.is_filled(text))
         {
            made[column.key] = read(text.Trim(), column);
         }
      }

      foreach ((string key, object? value) in old ?? [])
      {
         if (!columns.Any(column => column.key == key))
         {
            made[key] = JsonValues.copy(value);
         }
      }

      return made;
   }

   private static string text(object value, CellForm form) => (form, value) switch
   {
      (CellForm.Names, JsonArray names) => joined(names.Select(one => one is null ? EMPTY : Checks.shown(one))),
      (CellForm.Stages, JsonObject stages) => joined(stages.Select(one =>
         $"{one.Key} {(one.Value is long and >= 0 ? "+" : "")}{Checks.shown(one.Value)}")),
      (CellForm.Counts, JsonObject counts) => joined(counts.Select(one => $"{one.Key} {Checks.shown(one.Value)}")),
      (CellForm.Pools, JsonObject pools) => joined(pools.Select(one => $"{one.Key} " +
         (one.Value is JsonArray slots ? string.Join(SLOT_SEPARATOR, slots.Select(Checks.shown))
             : Checks.shown(one.Value)))),
      _ => Checks.shown(value),
   };

   private static string joined(IEnumerable<string> parts) => string.Join(SEPARATOR + " ", parts);

   private static object? read(string text, ScenarioColumn column) => column.form switch
   {
      CellForm.Number => ScenarioWords.number(text) ?? throw new DocumentError($"{column.key}: {Checks.quote(text)} " +
                                                                               $"is not a number"),
      CellForm.Names => new JsonArray(parts(text).Select(name => name == EMPTY ? null : name)),
      CellForm.Stages or CellForm.Counts => pairs(text, ScenarioWords.number, "a stage is NAME VALUE (e.g. attack +2)"),
      CellForm.Pools => pairs(text, pool, "a resource is NAME VALUE or NAME V/V/... (one per move slot)"),
      _ => text == EMPTY ? null : text,
   };

   private static JsonObject pairs(string text, Func<string, object?> read, string rule)
   {
      JsonObject made = [];

      foreach (string part in parts(text))
      {
         int space = part.LastIndexOf(' ');
         made[space < 0 ? "" : part[..space].Trim()] = space > 0 && read(part[(space + 1)..]) is object value
            ? value : throw new DocumentError($"{Checks.quote(part)}: {rule}");
      }

      return made;
   }

   private static object? pool(string text)
   {
      List<object?> slots = text.Split(SLOT_SEPARATOR).Select(ScenarioWords.number).ToList();
      return slots.Contains(null) ? null : text.Contains(SLOT_SEPARATOR) ? new JsonArray(slots) : slots[0];
   }

   private static IEnumerable<string> parts(string text)
   {
      return text.Split(SEPARATOR).Select(part => part.Trim()).Where(part => part.Length > 0);
   }
}
