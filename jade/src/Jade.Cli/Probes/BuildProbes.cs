using Jade.Core.Builds;
using Jade.Core.Json;
using Jade.Core.Pages;

namespace Jade.Cli.Probes;

/// <summary>The probes of building a game.</summary>
internal static class BuildProbes
{
   public static void add(ProbeTable table)
   {
      table.add("build.plans", plans);
      table.add("build.command", request => CommandText.join(CommandText.split(request.text("text")!)));
   }

   private static object? plans(JsonObject request)
   {
      GameStarter? starter = request.array("starter") is { } given ? new GameStarter(given.OfType<string>().ToList())
         : null;
      return new JsonArray(BuildTarget.all.Select(target =>
      {
         BuildPlan plan = BuildPlan.of(ProjectManifest.open(request.text("path")!),
            target, request.get("debug") is true);
         JsonArray steps = new(plan.steps.Select(shown));
         return new JsonArray
         {
            target.title, plan.folder, new JsonArray(plan.problems), steps, plan.output(),
            shown((starter ?? BuildTools.starter(target)) is { } command ? plan.start(command) : null),
         };
      }));
   }

   private static object? shown(BuildStep? step)
   {
      return step is null ? null : new JsonArray
      {
         step.title, new JsonArray(step.command), step.folder,
            new JsonArray(step.environment.Values), CommandText.join(step.command),
      };
   }
}
