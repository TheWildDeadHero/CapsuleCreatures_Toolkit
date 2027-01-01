using Jade.Core.Builds;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Projects;
using Jade.Core.Text;

namespace Jade.Cli.Probes;

/// <summary>The probes of the Project page's logic.</summary>
internal static class ProjectProbes
{
   public static void add(ProbeTable table)
   {
      table.add("project.settings", edit_settings);
      table.add("project.build_folder", edit_build_folder);
      table.add("project.build_folders", request => new JsonArray(
         BuildFolder.of_game(request.text("path")!).Select(build => build.path)));
      table.add("project.memory_log", request =>
      {
         (List<MemoryReport> reports, List<string> failures) = MemoryReport.read_log(request.text("text")!);
         return new JsonArray { rows(reports), new JsonArray(failures) };
      });
      table.add("project.memory_symbols", request => rows(
      [
         MemoryReport.of_symbols(request.text("text")!, "game", (int)request.integer("reserve", 0)),
      ]));
      table.add("project.usage", read_usage);
      table.add("project.scopes", request => new JsonArray(SymbolNames.scopes_of(request.text("name")!)));
      table.add("project.texts", request => new JsonArray(TextUses.of(ProjectManifest.open(request.text("path")!))
         .Select(use => new JsonArray { use.where, use.text, use.is_markup })));
      table.add("project.missing", request =>
      {
         Document project = ProjectManifest.open(request.text("path")!);
         JsonObject found = [];

         foreach ((string character, List<string> uses) in TextUses.missing(project, GameTexts.page(project)))
         {
            found[character] = new JsonArray(uses);
         }

         return new JsonArray { found, CodePageEdits.font_problem(project, GameTexts.page(project)) };
      });
      table.add("project.code_page", edit_code_page);
   }

   /// <summary>Runs edits; a refusal is an answer too.</summary>
   public static JsonArray run_all(JsonObject request, Func<JsonArray, object?> run)
   {
      JsonArray answers = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         try
         {
            answers.Add(run(step));
         }
         catch (DocumentError e)
         {
            answers.Add($"error: {e.Message}");
         }
      }

      return answers;
   }

   private static object? edit_settings(JsonObject request)
   {
      Document project = new(request.child("data")!, Path.GetFullPath("project.json"), ProjectManifest.SCHEMA);
      JsonArray answers = run_all(request, step =>
      {
         switch ((string)step[0]!)
         {
            case "set":
               BuildSettings.set(project, (string)step[1]!, step[2]);
               return null;

            case "clear":
               BuildSettings.clear(project, (string)step[1]!);
               return null;

            default:
               BuildSettings.set_wait_field(project, WaitStates.fields.First(field => field.name == (string)step[1]!),
                                            step[2]);
               return null;
         }
      });
      JsonObject answer = new()
      {
         ["answers"] = answers, ["data"] = project.data,
         ["problems"] = new JsonArray(BuildSettings.problems(project).Select(problem => new JsonArray
         {
            problem.is_error ? "error" : "warning", problem.text,
         })),
      };
      answer["rows"] = new JsonArray(BuildSettings.rows(project).Select(row => new JsonArray
      {
         row.setting.key, (long)row.value, row.shown, row.is_given, row.problem,
      }));
      return answer;
   }

   private static object? edit_build_folder(JsonObject request)
   {
      BuildFolder folder = new(request.text("path")!);
      JsonArray answers = run_all(request, step =>
      {
         folder.set((string)step[0]!, (string)step[1]!);
         return null;
      });
      LinkSettings settings = folder.settings();
      return new JsonArray
      {
         answers, settings.checks, (long)settings.reserve, (long?)settings.arena, settings.is_gba,
         File.ReadAllText(Path.Combine(folder.path, "CMakeCache.txt")),
      };
   }

   private static JsonArray rows(IEnumerable<MemoryReport> reports)
   {
      return new JsonArray(reports.Select(report => new JsonArray
      {
         report.name, report.ewram_used, report.ewram_bytes, report.iwram_used, report.iwram_bytes, report.stack,
         report.reserve, report.fits, new JsonArray(report.problems), report.arena_share(32768),
      }));
   }

   private static object? read_usage(JsonObject request)
   {
      Document project = ProjectManifest.open(request.text("project")!);
      BuildUsage usage = BuildUsage.read(request.text("folder")!, project);
      Dictionary<string, IReadOnlyList<string>> chosen = request.child("chosen")!.ToDictionary(
         entry => entry.Key,
         IReadOnlyList<string> (entry) => ((JsonArray)entry.Value!).OfType<string>().ToList());
      JsonObject? old = ExclusionManifest.of(project);
      JsonObject answer = new()
      {
         ["modules"] = new JsonArray(usage.modules().Select(module => new JsonArray
         {
            module.name, new JsonArray(module.used_by), module.is_excludable, module.is_suggested,
            module.is_called_by_code, module.gba_bytes,
         })),
         ["ops"] = items(usage.script_ops()), ["effects"] = items(usage.effect_items()),
         ["findings"] = new JsonArray(usage.findings.Select(finding => new JsonArray { finding.level, finding.text })),
      };
      List<ItemUsage> effects = usage.effect_items();
      answer["core"] = new JsonArray(effects.Where(item => item.is_core).Select(item => item.name));
      answer["filtered"] = new JsonArray(request.array("filters")!.Cast<JsonArray>().Select(given =>
      {
         EffectItemFilter filter = new() { text = (string)given[0]!, kind = given[1] as string,
                                           state = given[2] as string };
         return new JsonArray(filter.kept(effects, item => ExclusionManifest.names(old, item.list).Contains(item.name))
                                    .Select(item => $"{ExclusionManifest.kind_of(item)} {item.name}"));
      }));
      (string path, bool is_added) = ExclusionManifest.save(project, usage.manifest(chosen, old));
      answer["saved"] = new JsonArray { is_added, File.ReadAllText(path), project.data };
      return answer;
   }

   private static JsonArray items(List<ItemUsage> items)
   {
      return new JsonArray(items.Select(item => new JsonArray { item.list, item.name, item.uses, item.is_suggested }));
   }

   private static object? edit_code_page(JsonObject request)
   {
      Document page = new(request.child("data")!, Path.GetFullPath("page.json"), CodePage.SCHEMA);
      JsonArray answers = run_all(request, step =>
      {
         page.edit("step", () =>
         {
            switch ((string)step[0]!)
            {
               case "set":
                  CodePageEdits.set_code(page, (int)(long)step[1]!, (string)step[2]!);
                  break;

               case "unset":
                  CodePageEdits.unset_code(page, (int)(long)step[1]!);
                  break;

               default:
                  CodePageEdits.set_alias(page, (string)step[1]!, step[2] as string);
                  break;
            }
         });
         return null;
      });
      return new JsonArray { answers, JsonText.format_flat(page.data) };
   }
}
