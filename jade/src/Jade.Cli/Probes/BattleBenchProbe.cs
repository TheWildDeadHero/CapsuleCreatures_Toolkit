using Jade.Core.Battles.Bench;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The bench: its scenarios, and what a run recorded.</summary>
internal static class BattleBenchProbe
{
   private static readonly string[] kinds =
   [
      BenchRun.LINE, BenchRun.DRAW, BenchRun.STEP, BenchRun.EVENT, BenchRun.REQUEST, BenchRun.TRAPPED, BenchRun.NOTE,
      BenchRun.STOP, BenchRun.ERROR,
   ];

   /// <summary>Adds the probes.</summary>
   public static void add(ProbeTable table)
   {
      table.add("bench.check", request => new JsonArray(ScenarioCheck.problems(
         request.child("scenario")!, request.text("path") is null ? null : BattlePreviewProbe.open(request))));
      table.add("bench.start", request => ScenarioEdits.start(BattlePreviewProbe.open(request), "made"));
      table.add("bench.cells", request => cells(request));
      table.add("bench.choices", request => ChoiceTexts.read_choices(request.text("text")!));
      table.add("bench.answers", request => ChoiceTexts.read_answers(request.text("text")!));
      table.add("bench.texts", request => new JsonArray
      {
         ChoiceTexts.choices(request.array("choices")!), ChoiceTexts.answers(request.array("answers")!),
      });
      table.add("bench.difference", request => ScenarioEdits.difference(request.text("wanted")!, request.text("got")!,
                                                                        "name"));
      table.add("bench.generators", request =>
      {
         JsonObject found = [];
         Generators.read(request.text("path")!).ToList().ForEach(one => found[one.Key] = one.Value);
         return found;
      });
      table.add("bench.records", request => shown(new BenchRun((int)request.integer("status", 0),
                                                               request.text("output")!,
                                                               request.text("errors")!, "default")));
      table.add("bench.run", run);
   }

   private static JsonArray cells(JsonObject request)
   {
      IReadOnlyList<ScenarioColumn> columns = request.text("table") switch
      {
         "parties" => ScenarioCells.PARTIES,
         "members" => ScenarioCells.MEMBERS,
         _ => ScenarioCells.POKES,
      };
      JsonObject? old = request.child("row");
      return request.array("texts") is JsonArray texts
         ? new JsonArray([ScenarioCells.row(texts.Cast<string>().ToList(), columns, old)])
         : new JsonArray(ScenarioCells.texts(old!, columns));
   }

   private static JsonObject shown(BenchRun run)
   {
      return new JsonObject
      {
         ["transcript"] = run.transcript, ["errors"] = new JsonArray(run.errors), ["ok"] = run.is_ok,
         ["events"] = new JsonArray(run.events(kinds).Select(one => new JsonArray
         {
            (long)one.index, one.kind, one.turn, one.text, (long)one.draws,
         })),
         ["places"] = new JsonArray(run.of(BenchRun.STEP).Select(BenchRun.position).OfType<TracePosition>().Select(
            one => new JsonArray { one.owner, one.hook, one.step, one.file, (long)one.line, (long)one.column,
                                   one.template })),
      };
   }

   private static JsonObject run(JsonObject request)
   {
      Core.Engine.EngineFolder.use(request.text("engine"));
      string battle = request.text("path")!;
      using BenchRunner runner = new();
      return shown(runner.run(new BenchJob(Path.GetFullPath(battle), request.text("cache")!, "cache", "default", null,
                                           request.child("scenario")!,
                                           request.array("traces")!.Cast<string>().ToList())));
   }
}
