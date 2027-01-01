using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Games.Upgrades;
using Jade.Core.Json;
using Jade.Core.Pages;

namespace Jade.Cli.Probes;

/// <summary>The probes of new games, samples, worlds added to games and upgrades.</summary>
internal static class GameProbes
{
   public static void add(ProbeTable table)
   {
      table.add("games.names", request =>
      {
         string name = request.text("name")!;
         return new JsonArray { GameNames.build(name), GameNames.rom_title(name), StarterScene.source_text(name) };
      });
      table.add("games.templates", _ =>
      {
         (List<GameTemplate> found, List<string> problems) = GameTemplates.discover();
         return new JsonArray { new JsonArray(found.Select(shown)), new JsonArray(problems) };
      });
      table.add("games.template", request => shown(GameTemplate.load(request.text("path")!, TemplateOrigin.Plugin,
                                                                     "extra")));
      table.add("games.new", request => PathText.relative(
         NewGame.create(request.text("folder")!, template_of(request.text("template")!), request.text("name"),
                        request.get("world") is true), request.text("folder")!));
      table.add("games.apply", request => new JsonArray(GameTemplates.apply(
         GameTemplate.load(request.text("path")!, TemplateOrigin.Plugin), request.text("folder")!,
         request.array("parts")?.OfType<string>().ToList())));
      table.add("games.samples", _ =>
      {
         (List<GameSample> found, List<string> problems) = GameSamples.discover();
         return new JsonArray { new JsonArray(found.Select(shown)), new JsonArray(problems) };
      });
      table.add("games.sample", request => shown(GameSample.load(request.text("path")!)));
      table.add("games.copy", request => GameSamples.copy(GameSample.load(request.text("path")!),
                                                          request.text("folder")!, request.text("name")));
      table.add("games.outside", request => new JsonArray(GameSamples.outside_paths(request.text("path")!)));
      table.add("games.create_world", request => new JsonArray(
         GameWorlds.create(ProjectManifest.open(request.text("path")!), request.get("start") is true)));
      table.add("games.add_world", request =>
      {
         Document project = ProjectManifest.open(request.text("path")!);
         AddWorldPlan add = GameWorlds.plan(project, request.text("source")!);
         return new JsonArray
         {
            add.action.ToString().ToLowerInvariant(), add.source, add.target, add.relative, add.replaces, add.creates,
            new JsonArray(GameWorlds.run(project, add, request.array("maps")?.OfType<string>().ToList(),
                                          request.array("tilesets")?.OfType<string>().ToList())),
         };
      });
      table.add("games.upgrade", upgrade);
      table.add("games.json", request =>
      {
         JsonFile file = JsonFile.open(request.text("path")!);
         return new JsonArray { file.banner, walk(file.data) };
      });
   }

   private static GameTemplate template_of(string id) => GameTemplates.discover().found.First(t => t.id == id);

   private static JsonArray shown(GameTemplate template)
   {
      JsonObject parts = [];

      foreach ((string part, IReadOnlyList<string> files) in template.parts)
      {
         parts[part] = new JsonArray(files);
      }

      return [template.id, template.name, template.description, template.version, template.label, parts];
   }

   private static JsonArray shown(GameSample sample)
   {
      return
      [
         sample.id, sample.name, sample.description, sample.version, sample.folder,
         new JsonArray(sample.shared.Select(share => new JsonArray { share.template.id, share.to })),
      ];
   }

   /// <summary>Upgrades with steps that set a key: [kind, version, key, whether a file is added, what comes out].
   /// </summary>
   private static object? upgrade(JsonObject request)
   {
      List<UpgradeStep> steps = request.array("steps")!.OfType<JsonArray>().Select(step => new UpgradeStep(
         (string)step[0]!, (long)step[1]!, "2030.01.01.0000", $"sets {step[2]}", (data, context) =>
         {
            data["schema"] = $"{step[0]}/{step[4]}";
            data[(string)step[2]!] = true;
            context.note($"look at {step[2]}");

            if (step[3] is true)
            {
               context.add_file($"added_{step[1]}.json", new JsonObject { ["of"] = step[2] });
            }

            return data;
         })).ToList();
      GameUpgrade found = GameUpgrade.plan(request.text("path")!, steps);
      return new JsonArray
      {
         new JsonArray(found.refused), new JsonArray(found.lines), new JsonArray(found.notes), found.describe(),
         found.refused.Count == 0 ? found.apply() is not null : null,
      };
   }

   private static JsonArray walk(object? value)
   {
      return new JsonArray(JsonFile.inside(value).Select(entry => new JsonArray
      {
         entry.name, JsonFile.summary(entry.value), JsonFile.opens(entry.value) ? walk(entry.value) : null,
      }));
   }
}
