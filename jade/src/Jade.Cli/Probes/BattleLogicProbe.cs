using Jade.Core.Battles;
using Jade.Core.Battles.Logic;
using Jade.Core.Compilers.Effects;
using Jade.Core.Compilers.Rulesets;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>What the logic page says about effect logic, and its changes of syntax trees.</summary>
internal static class BattleLogicProbe
{
   private const string BODY = "body";

   /// <summary>Adds the probes.</summary>
   public static void add(ProbeTable table)
   {
      table.add("logic.check", request => check(BattlePreviewProbe.open(request), request));
      table.add("logic.catalog", request => catalog(BattlePreviewProbe.open(request)));
      table.add("logic.owner", request => owner(BattlePreviewProbe.open(request), request.text("owner")!));
      table.add("logic.edits", request => edits(BattlePreviewProbe.open(request), request));
   }

   private static JsonObject check(BattleProject project, JsonObject request)
   {
      foreach ((string file, object? text) in request.child("texts")!)
      {
         LogicOwners.write(project.effect_source(file), (string)text!, "Edit logic text");
      }

      IReadOnlyList<LogicProblem> problems = LogicCheck.problems(project);
      return new JsonObject
      {
         ["problems"] = new JsonArray(problems.Select(one => one.ToString())),
         ["budgets"] = problems.Any(one => one.is_error) ? null : new JsonObject(LogicOwners.all(project).Select(
            one => KeyValuePair.Create(one.id, (object?)budgets(project, one.id)))),
      };
   }

   private static JsonArray budgets(BattleProject project, string owner)
   {
      return new JsonArray(LogicCheck.budgets(project, owner)!.Select(one => new JsonArray
      {
         (long)one.index, (long)one.stack, (long)one.events, (long)one.events_limit, one.draws, one.yields, one.asks,
         (long)one.locals,
      }));
   }

   private static JsonObject catalog(BattleProject project)
   {
      return new JsonObject
      {
         ["hooks"] = new JsonArray(LogicCatalog.hooks().Select(one => new JsonArray
         {
            one.name, one.is_phase, one.can_repeat, one.text,
         })),
         ["points"] = new JsonArray(LogicCatalog.points(project).Select(one => new JsonArray { one.name, one.text })),
         ["functions"] = new JsonArray(LogicCatalog.FUNCTIONS.Select(one => new JsonArray
         {
            one.name, (long)one.least, (long)one.most, one.signature, one.text, LogicCatalog.call(one.name, one.most),
         })),
         ["reads"] = new JsonArray(LogicCatalog.SUBJECTS.Select(one => new JsonArray
         {
            one.subject, new JsonArray(one.has.Select(read => new JsonArray
            {
               read.Key, read.Value.kind, read.Value.argument,
               new JsonArray(LogicCatalog.arguments(LogicNames.lists(project), read.Value.argument)),
            })),
         })),
         ["palette"] = new JsonArray(StatementPalette.all(project).Select(
            one => new JsonArray { one.group, one.label, one.text })),
         ["words"] = new JsonArray(LogicCatalog.words(project)),
      };
   }

   private static JsonArray owner(BattleProject project, string owner)
   {
      JsonObject tree = LogicOwners.tree_of(project, owner);
      JsonArray shown = [];

      foreach ((int i, JsonObject handler) in tree.objects("handlers").Index())
      {
         NodePath path = new("handlers", i);
         shown.Add(new JsonArray { path.text, EffectFormatter.handler_head(handler) });

         if (handler.ContainsKey("when"))
         {
            shown.Add(range(LogicCheck.range(project, tree, path.then("when"))));
         }

         add_body(project, tree, path.then(BODY), handler.array(BODY), shown);
      }

      return shown;
   }

   private static void add_body(BattleProject project, JsonObject tree, NodePath path, JsonArray? body, JsonArray shown)
   {
      foreach ((int i, JsonObject statement) in (body ?? []).objects().Index())
      {
         NodePath at = path.then(i);
         shown.Add(new JsonArray
         {
            at.text, EffectFormatter.statement_head(statement),
            new JsonArray(StatementFields.of(statement).Select(field => new JsonArray
            {
               field.name, field.is_optional, field.list, new JsonArray(field.choices ?? []),
               StatementFields.text_of(statement, field),
               field.kind == FieldKind.Expression && statement.ContainsKey(field.name)
                  ? range(LogicCheck.range(project, tree, at.then(field.name))) : null,
            })),
         });

         foreach (string key in StatementFields.blocks_of(statement))
         {
            add_body(project, tree, at.then(key), statement.array(key), shown);
         }
      }
   }

   private static JsonArray? range(Bounds? range) => range is Bounds given ? [given.low, given.high] : null;

   private static JsonObject edits(BattleProject project, JsonObject request)
   {
      JsonObject tree = LogicOwners.tree_of(project, request.text("owner")!);
      JsonArray told = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         try
         {
            told.Add(edit(tree, (string)step[0]!, new NodePath((string)step[1]!), step));
         }
         catch (DocumentError error)
         {
            told.Add(error.Message);
         }
      }

      return new JsonObject { ["told"] = told, ["tree"] = tree };
   }

   private static object? edit(JsonObject tree, string what, NodePath path, JsonArray step)
   {
      const int VALUE = 2;
      const int PLACE = 3;
      string? text = step[VALUE] as string;
      int? place = step[PLACE] is long number ? (int)number : null;

      switch (what)
      {
         case "insert":
            return (long)LogicTree.insert(tree, path, place, LogicParts.statement(text!));
         case "delete":
            LogicTree.remove(tree, path);
            return null;
         case "move":
            return LogicTree.move(tree, path, place!.Value);
         case "into":
            return LogicTree.move_to(tree, path, new NodePath(text!), place).text;
         case "expression":
            LogicTree.set_expression(tree, path, text);
            return null;
         default:
            JsonObject statement = (JsonObject)LogicTree.node_at(tree, path)!;
            IReadOnlyList<StatementField> fields = StatementFields.of(statement);

            if (fields.Count > 0)
            {
               StatementFields.set(tree, path, fields[place!.Value % fields.Count], text!);
            }

            return null;
      }
   }
}
