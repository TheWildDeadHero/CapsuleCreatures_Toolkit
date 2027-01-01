using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Plugins;

namespace Jade.Cli.Probes;

/// <summary>The probes of plugins and their data.</summary>
internal static class PluginProbes
{
   public static void add(ProbeTable table)
   {
      table.add("plugins.satisfies", request => CalendarVersion.satisfies(request.text("version")!,
                                                                          request.text("requirement")!));
      table.add("plugins.manifest", request => shown(PluginManifest.read(request.text("folder")!)));
      table.add("plugins.all", request => new JsonArray(
         GamePlugin.all(ProjectManifest.open(request.text("project")!)).Select(
            plugin => new JsonArray { plugin.folder, plugin.problem })));
      table.add("plugins.block", request =>
      {
         ConnectorField schema = new(request.child("schema")!);
         object? value = request.get("value");
         return new JsonArray
         {
            new JsonArray(schema.check(value, request.text("where")!)),
            value is JsonObject block ? schema.complete(block) : null,
            schema.start(),
            new JsonArray(schema.references(request.text("kind")!).Select(path => new JsonArray(path))),
         };
      });
      table.add("plugins.ask", request => new JsonArray(
         new PluginRequest(request.text("project")!, [],
                           request.array("calls")!.Cast<JsonArray>().Select(
                              call => new PluginCall((string)call[0]!, (JsonObject)call[1]!)).ToList())
            .run().Select(answer => new JsonArray { answer.result, answer.error })));
      table.add("plugins.data", edit);
   }

   private static JsonArray shown(PluginManifest manifest)
   {
      return
      [
         manifest.folder, manifest.id, manifest.version, manifest.api, manifest.studio,
         new JsonArray(manifest.plugins), manifest.extension, manifest.connector, manifest.title,
      ];
   }

   /// <summary>Runs steps on a game's plugin data; gives each one's answer and the documents afterwards.</summary>
   private static JsonArray edit(JsonObject request)
   {
      Workspace workspace = new();
      Document project = workspace.adopt(ProjectManifest.open(request.text("project")!), workspace);
      PluginData data = new(project, workspace,
                            request.array("connectors")!.objects().Select(Connector.of).ToList(), workspace);
      JsonArray answers = [];

      foreach (JsonArray step in request.array("steps")!.Cast<JsonArray>())
      {
         try
         {
            answers.Add(new JsonArray { take(data, step), null });
         }
         catch (DocumentError e)
         {
            answers.Add(new JsonArray { null, e.Message });
         }
      }

      JsonObject files = [];

      foreach (Document document in workspace.unsaved.OrderBy(d => d.path, StringComparer.Ordinal))
      {
         files[document.path] = new JsonArray { document.data, document.undo_label };
      }

      return [answers, files];
   }

   private static object? take(PluginData data, JsonArray step)
   {
      string text(int i) => (string)step[i]!;

      switch (text(0))
      {
         case "targets":
            return new JsonArray(data.targets(text(1)).Select(
               target => new JsonArray { target.name, target.path }));

         case "names":
            return new JsonArray(data.names(text(1)));

         case "records":
            return new JsonArray(data.records(text(1), text(2)));

         case "get":
            return data.get(text(1), text(2), text(3));

         case "set":
            data.set(text(1), new BlockChange(text(2), text(3), step[4] as JsonObject));
            return true;

         case "apply":
            return data.apply(text(1), data.changes_of(text(1), step[2]), "Apply");

         case "rename":
            return new JsonArray(data.follow_rename(text(1), text(2), step[3] as string, "Rename"));

         default:
            return new JsonArray(data.problems(text(1), text(2), step[3]));
      }
   }
}
