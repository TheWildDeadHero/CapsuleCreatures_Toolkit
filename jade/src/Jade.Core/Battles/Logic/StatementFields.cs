using System.Numerics;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Text;

namespace Jade.Core.Battles.Logic;

/// <summary>What a field of a statement holds.</summary>
internal enum FieldKind { Name, Number, Flag, Choice, Subject, Side, Id, Expression, Expressions }

/// <summary>A field of a statement.</summary>
/// <param name="name">Its key.</param>
/// <param name="kind">What it holds.</param>
/// <param name="is_optional">Whether it can be left out.</param>
/// <param name="list">The list its name is from, or "".</param>
/// <param name="choices">What it can be, or null.</param>
internal sealed record StatementField(string name, FieldKind kind, bool is_optional = false, string list = "",
                                      IReadOnlyList<string>? choices = null);

/// <summary>The fields of the statements of effect logic, and their values as text.</summary>
internal static class StatementFields
{
   private const string STATEMENT = "stmt";
   private const string THEN = "then";
   private const string ELSE = "else";
   private const string BODY = "body";

   private static readonly Dictionary<string, IReadOnlyList<StatementField>> of_control = new()
   {
      ["let"] = [new("name", FieldKind.Name), new("value", FieldKind.Expression)],
      ["assign"] =
      [
         new("target", FieldKind.Expression), new("op", FieldKind.Choice, choices: ["=", "+=", "-="]),
         new("value", FieldKind.Expression),
      ],
      ["if"] = [new("cond", FieldKind.Expression)],
      ["chance"] = [new("n", FieldKind.Expression), new("m", FieldKind.Expression)],
      ["repeat"] = [new("count", FieldKind.Expression), new("max", FieldKind.Number)],
      ["for"] =
      [
         new("var", FieldKind.Name), new("set", FieldKind.Choice, choices: EffectRefs.BATTLER_SETS),
         new("of", FieldKind.Subject),
      ],
      ["call"] = [new("sub", FieldKind.Name)],
      ["ask"] =
      [
         new("kind", FieldKind.Choice, choices: EffectActions.ASK_KINDS), new("who", FieldKind.Subject),
         new("into", FieldKind.Name),
      ],
   };

   private static readonly Dictionary<string, IReadOnlyList<string>> blocks = new()
   {
      ["if"] = [THEN, ELSE], ["chance"] = [BODY, ELSE], ["repeat"] = [BODY], ["for"] = [BODY],
   };

   /// <summary>The blocks a statement can have.</summary>
   public static IReadOnlyList<string> blocks_of(JsonObject statement)
   {
      return blocks.GetValueOrDefault(statement.text(STATEMENT) ?? "", []);
   }

   /// <summary>The fields of a statement, in the order it is written.</summary>
   public static IReadOnlyList<StatementField> of(JsonObject statement)
   {
      string kind = statement.text(STATEMENT) ?? "";
      return of_control.TryGetValue(kind, out IReadOnlyList<StatementField>? fields) ? fields
         : EffectActions.ALL.TryGetValue(kind, out ActionSpec? action) ? action.parts.SelectMany(fields_of).ToList()
         : [];
   }

   /// <summary>A field's value as text; "" when it isn't there.</summary>
   public static string text_of(JsonObject statement, StatementField field)
   {
      if (!statement.TryGetValue(field.name, out object? value))
      {
         return "";
      }

      return field.kind switch
      {
         FieldKind.Flag => value is true ? "1" : "",
         FieldKind.Expression => EffectFormatter.format_expression(value),
         FieldKind.Expressions => string.Join(", ", ((JsonArray)value!).Select(
            one => EffectFormatter.format_expression(one))),
         _ => value?.ToString() ?? "",
      };
   }

   /// <summary>Changes a field of a statement; "" takes an optional one away.</summary>
   /// <exception cref="DocumentError">It can't be that.</exception>
   public static void set(JsonObject tree, NodePath path, StatementField field, string text)
   {
      JsonObject node = LogicTree.node_at(tree, path) as JsonObject ??
         throw new DocumentError($"no statement at {path}");
      string given = text.Trim();

      if (given.Length > 0)
      {
         node[field.name] = value_of(field, given);
      }
      else if (field.is_optional)
      {
         node.Remove(field.name);
      }
      else
      {
         throw new DocumentError($"{field.name} needs a value");
      }
   }

   private static object value_of(StatementField field, string text)
   {
      switch (field.kind)
      {
         case FieldKind.Flag:
            return true;
         case FieldKind.Expression:
            return LogicParts.expression(text);
         case FieldKind.Expressions:
            return new JsonArray(text.Split(',').Select(LogicParts.expression));
         case FieldKind.Number:
            BigInteger number = PythonText.parse_integer(text) ??
               throw new DocumentError($"{field.name}: a whole number (got {JsonText.repr(text)})");
            return number >= long.MinValue && number <= long.MaxValue ? (object)(long)number : number;
         default:
            return field.choices?.Contains(text) != false ? text : throw new DocumentError(
               $"{field.name}: one of {string.Join(", ", field.choices)} (got {JsonText.repr(text)})");
      }
   }

   private static IEnumerable<StatementField> fields_of(ActionPart part)
   {
      return part.kind switch
      {
         PartKind.Flags => part.choices!.Select(flag => new StatementField(flag, FieldKind.Flag, true)),
         PartKind.Mode => [new StatementField(part.field, FieldKind.Choice, choices: part.choices)],
         PartKind.Subject => [new StatementField(part.field, FieldKind.Subject)],
         PartKind.SubjectAfterWord => [new StatementField(part.field, FieldKind.Subject, true)],
         PartKind.Side => [new StatementField(part.field, FieldKind.Side)],
         PartKind.Id => [new StatementField(part.field, FieldKind.Id, false, part.list)],
         PartKind.OptionalId or PartKind.IdAfterWord =>
            [new StatementField(part.field, FieldKind.Id, true, part.list)],
         PartKind.Expressions => [new StatementField(part.field, FieldKind.Expressions)],
         PartKind.Expression => [new StatementField(part.field, FieldKind.Expression)],
         _ => [new StatementField(part.field, FieldKind.Expression, true)],
      };
   }
}
