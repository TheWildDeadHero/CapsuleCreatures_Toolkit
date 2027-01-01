using Jade.Core.Compilers.Scripts;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Scripts;

namespace Jade.Cli.Probes;

/// <summary>The probes of the script compiler and the Scripts page's logic.</summary>
internal static class ScriptProbes
{
   public static void add(ProbeTable table)
   {
      table.add("scripts.compile", compile);
      table.add("scripts.project", edit);
      table.add("scripts.placeholders", edit_placeholders);
      table.add("scripts.words", _ => new JsonObject
      {
         ["keywords"] = new JsonArray(ScriptWords.keywords()),
         ["templates"] = named(ScriptWords.templates.Select(t => (t.Key, (object?)t.Value))),
      });
      table.add("scripts.complete", request => new JsonArray(ScriptWords.completions(
         request.text("text")!, request.child("names")!.ToDictionary(
            entry => entry.Key,
            IReadOnlyList<string> (entry) => ((JsonArray)entry.Value!).OfType<string>().ToList()))));
      table.add("scripts.help", request => ScriptWords.help(request.text("before")!, request.text("word")!));
   }

   private static object? compile(JsonObject request)
   {
      Dictionary<string, string> sources = (request.child("sources") ?? []).ToDictionary(
         source => source.Key, source => (string)source.Value!);
      ScriptBuild build = request.child("manifest") is JsonObject manifest
         ? ScriptBuild.of(manifest, request.text("folder")!, sources)
         : ScriptBuild.load(request.text("path")!, sources, request.array("excluded")?.OfType<string>());
      return new JsonObject
      {
         ["messages"] = new JsonArray(build.messages.Select(message => message.text)),
         ["result"] = build.result is CompiledScripts result ? shown(result) : null,
      };
   }

   /// <summary>Runs edits on a game's scripts and gives what they say and leave.</summary>
   private static object? edit(JsonObject request)
   {
      ScriptProject project = ScriptProject.open(request.text("path")!);
      JsonArray answers = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         try
         {
            answers.Add(run(project, step.OfType<string>().ToList(), step[^1]));
         }
         catch (DocumentError e)
         {
            answers.Add($"error: {e.Message}");
         }
      }

      ScriptCheck check = project.check();
      return new JsonObject
      {
         ["answers"] = answers,
         ["texts"] = named(project.sources.Select(name => (name, (object?)project.text_of(name)))),
         ["manifest"] = JsonValues.copy(project.manifest.data), ["summary"] = check.summary,
         ["names"] = new JsonArray(check.items.Select(item => new JsonArray
         {
            item.kind, item.name, item.file, (long)item.line, item.detail,
         })),
         ["overrides"] = new JsonArray(check.override_sets),
      };
   }

   /// <summary>Runs edits on the placeholders and terms and gives what they say and leave.</summary>
   private static object? edit_placeholders(JsonObject request)
   {
      ScriptProject project = ScriptProject.open(request.text("path")!);
      Placeholders all = new(project);
      JsonArray answers = [];

      foreach (JsonArray step in request.array("steps")!.OfType<JsonArray>())
      {
         try
         {
            answers.Add(run(all, step));
         }
         catch (DocumentError e)
         {
            answers.Add($"error: {e.Message}");
         }
      }

      return new JsonObject
      {
         ["answers"] = answers, ["on"] = all.is_declared, ["problem"] = all.problem,
         ["texts"] = named(project.sources.Select(name => (name, (object?)project.text_of(name)))),
         ["manifest"] = new JsonArray(project.manifest.data.Select(entry => JsonText.format_flat(entry.Value))),
         ["rows"] = new JsonArray(all.rows().Select(row => new JsonArray
         {
            row.name, row.kind, row.value, row.extra, (long?)row.cells, (long)row.uses,
         })),
         ["terms"] = new JsonArray(all.terms().Select(term => new JsonArray
         {
            term.concept, term.one, term.many, new JsonArray(term.bindings), (long)term.uses,
         })),
      };
   }

   private static object? run(Placeholders all, JsonArray step)
   {
      string name = step[1] as string ?? "";

      switch ((string)step[0]!)
      {
         case "markup":
            all.set_markup(step[1] is true);
            return null;

         case "add":
            all.add(name, (string)step[2]!, step[3], step[4] as JsonObject);
            return null;

         case "set":
            all.bind(name, (string)step[2]!, step[3], step[4] as JsonObject);
            return null;

         case "remove":
            all.remove(name);
            return null;

         case "move":
            return all.move(name, (int)(long)step[2]!);

         case "rename":
            return (long)all.rename(name, (string)step[2]!);

         case "term":
            all.set_term(name, (string)step[2]!, step[3] as string);
            return null;

         default:
            all.remove_term(name);
            return null;
      }
   }

   private static object? run(ScriptProject project, List<string> words, object? value)
   {
      switch (words[0])
      {
         case "declare_flag":
            return project.declare(words[1], new ScriptDeclaration(false, words[2]) { lifetime = words[3] });

         case "declare_var":
            return project.declare(words[1], new ScriptDeclaration(true, words[2])
            {
               lifetime = words[3], type = words[4],
               range = value is JsonArray and [long lowest, long highest] ? (lowest, highest) : null,
            });

         case "rename":
            return (long)project.rename(words[1], words[2]);

         case "rename_in":
            return (long)project.rename_in_statements(
               new StatementName(words[1], words[2].Split(' '), words[3].Length > 0 ? words[3] : null), words[4],
               words[5]);

         case "text":
            project.set_text(words[1], words[2]);
            return null;

         case "set":
            project.set_setting(words[1], value);
            return null;

         case "add":
            project.add_source(words[1]);
            return null;

         default:
            project.remove_source(words[1]);
            return null;
      }
   }

   private static JsonObject shown(CompiledScripts result)
   {
      return new JsonObject
      {
         ["code"] = Convert.ToHexStringLower(result.code),
         ["scripts"] = rows(result.scripts, script => [script.offset, script.length, script.waits ? 1 : 0]),
         ["names"] = new JsonArray(result.names),
         ["text"] = numbers(result.text),
         ["flag_first"] = numbers(result.flag_first),
         ["flag_bytes"] = numbers(result.flag_bytes),
         ["var_bytes"] = numbers(result.var_bytes),
         ["vars"] = rows(result.variables, variable => [variable.lowest, variable.highest, variable.offset,
                                                        variable.lifetime, variable.width]),
         ["maps"] = rows(result.maps, map => [map.key, map.first, map.count]),
         ["map_names"] = new JsonArray(result.maps.Select(map => map.name)),
         ["triggers"] = rows(result.triggers, trigger => [trigger.script, trigger.condition, trigger.first_read,
                                                          trigger.reads, trigger.kind]),
         ["deps"] = numbers(result.reads),
         ["flag_names"] = new JsonArray(result.flag_names),
         ["var_names"] = new JsonArray(result.variable_names),
         ["natives"] = new JsonArray(result.natives),
         ["placeholders"] = rows(result.placeholders, holder => [holder.kind, holder.value, holder.index, holder.text]),
         ["name_bytes"] = (long)result.name_bytes,
         ["script_count"] = (long)result.script_count,
         ["uses_self"] = new JsonArray(result.self_users.Order(StringComparer.Ordinal)),
         ["save_bytes"] = (long)result.save_bytes,
      };
   }

   private static JsonObject named(IEnumerable<(string name, object? value)> entries)
   {
      JsonObject found = [];

      foreach ((string name, object? value) in entries)
      {
         found[name] = value;
      }

      return found;
   }

   private static JsonArray numbers(IEnumerable<int> values) => new(values.Select(value => (object?)(long)value));

   private static JsonArray rows<T>(IEnumerable<T> items, Func<T, long[]> cells)
   {
      return new JsonArray(items.Select(item => new JsonArray(cells(item).Cast<object?>())));
   }
}
