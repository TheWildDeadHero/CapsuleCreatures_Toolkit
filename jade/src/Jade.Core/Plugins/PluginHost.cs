using System.Text;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;

namespace Jade.Core.Plugins;

/// <summary>A question to the plugins' Python code.</summary>
/// <param name="name">What is asked; see plugin_host.py.</param>
/// <param name="arguments">Its arguments.</param>
internal sealed record PluginCall(string name, JsonObject arguments);

/// <summary>What the plugins' code answered: a result, or why there is none.</summary>
internal sealed record PluginAnswer(object? result, string? error)
{
   /// <summary>The result.</summary>
   /// <exception cref="DocumentError">There is none.</exception>
   public object? required => error is null ? result : throw new DocumentError(error);
}

/// <summary>
/// Asks a game's plugins. They are Python code, so a Python program runs for each request. A request holds copies of
/// everything it needs: <see cref="run"/> can work on another thread.
/// </summary>
internal sealed class PluginRequest
{
   private static readonly TimeSpan limit = TimeSpan.FromSeconds(60);
   private static readonly UTF8Encoding utf8 = new(false);

   private readonly string text;
   private readonly int count;

   /// <summary>Prepares a request.</summary>
   /// <param name="project">The game's project manifest.</param>
   /// <param name="unsaved">The documents with unsaved changes.</param>
   /// <param name="calls">What is asked.</param>
   public PluginRequest(string project, IEnumerable<Document> unsaved, params IReadOnlyList<PluginCall> calls)
   {
      JsonObject sources = [];

      foreach (Document document in unsaved.Where(document => !document.is_text))
      {
         sources[document.path] = document.data;
      }

      text = JsonText.format_flat(new JsonObject
      {
         ["engine"] = EngineFolder.required,
         ["editor"] = PythonEditor.sources,
         ["project"] = project,
         ["sources"] = sources,
         ["calls"] = new JsonArray(calls.Select(call => new JsonArray { call.name, call.arguments })),
      });
      count = calls.Count;
   }

   /// <summary>Runs the request.</summary>
   /// <returns>An answer for each call; when Python itself fails, every answer says why.</returns>
   public List<PluginAnswer> run()
   {
      // A folder of its own: Python looks for modules beside the script.
      string folder = Directory.CreateTempSubdirectory("jade-plugins-").FullName;

      try
      {
         string script = Path.Combine(folder, "plugin_host.py");
         File.WriteAllBytes(script, script_data());
         ProgramRun answered = Programs.run(PythonEditor.script(script), limit, utf8.GetBytes(text));

         if (answered.exit_code != 0 || answered.output.Length == 0 ||
             JsonText.parse(answered.output) is not JsonArray answers)
         {
            string said = answered.errors.TrimEnd().Split('\n')[^1];
            string reason = said.Length > 0 ? said : $"Python ended with code {answered.exit_code} without an answer";
            return failed($"the plugins could not be asked: {reason}");
         }

         return answers.objects().Select(a => new PluginAnswer(a.get("result"), a.text("error"))).ToList();
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException or
                                     System.Text.Json.JsonException)
      {
         return failed(e.Message);
      }
      finally
      {
         Directory.Delete(folder, true);
      }
   }

   private List<PluginAnswer> failed(string reason)
   {
      return Enumerable.Repeat(new PluginAnswer(null, reason), count).ToList();
   }

   private static byte[] script_data()
   {
      using Stream stream = typeof(PluginRequest).Assembly.GetManifestResourceStream("plugins/plugin_host.py")!;
      byte[] data = new byte[stream.Length];
      stream.ReadExactly(data);
      return data;
   }
}
