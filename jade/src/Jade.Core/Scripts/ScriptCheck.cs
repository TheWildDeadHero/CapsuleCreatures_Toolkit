using Jade.Core.Compilers.Scripts;
using Jade.Core.Text;

namespace Jade.Core.Scripts;

/// <summary>A declaration of a game's scripts.</summary>
/// <param name="kind">Its kind (<see cref="ScriptCheck.KINDS"/>).</param>
/// <param name="name">Its name.</param>
/// <param name="file">The source it is in.</param>
/// <param name="line">Its line, from 1.</param>
/// <param name="detail">What it declares, in short.</param>
public sealed record ScriptName(string kind, string name, string file, int line, string detail);

/// <summary>What the compiler says of a game's scripts.</summary>
public sealed class ScriptCheck
{
   /// <summary>The kinds of declarations, in the order the outline shows them.</summary>
   public static readonly IReadOnlyList<string> KINDS =
      ["script", "flag", "var", "const", "native", "map", "movement", "mart", "step"];

   private const string ARROW = "->";

   internal ScriptCheck(ScriptBuild build, IReadOnlyDictionary<string, string> texts)
   {
      ScriptCompiler program = build.program;
      messages = build.messages;
      result = messages.Any(message => message.is_error) ? null : build.result;
      override_sets = program.override_sets;
      List<string> steps = program.steps.Keys.ToList();
      items =
      [
         .. named("script", program.scripts, _ => ""), .. named("flag", program.flags, node => node.text("lifetime")!),
         .. named("var", program.variables, node => variable_detail(node, program.ranges[node.name])),
         .. named("const", program.constants, node => node.number("value").ToString()),
         .. named("native", program.natives, native_detail),
         .. named("map", program.maps, node => map_detail(node, texts)),
         .. named("movement", program.movements,
            node => $"{((System.Collections.ICollection)node["steps"]!).Count} steps"),
         .. named("mart", program.marts, node => $"{node.nodes("items").Count} items"),
         .. named("step", program.steps, node => $"id {steps.IndexOf(node.name)}"),
      ];
   }

   /// <summary>Errors and warnings, in order.</summary>
   public IReadOnlyList<ScriptMessage> messages { get; }

   /// <summary>The scripts as the game gets them, or null when they do not compile.</summary>
   public CompiledScripts? result { get; }

   /// <summary>The declarations, by kind and then in the order of the sources.</summary>
   public IReadOnlyList<ScriptName> items { get; }

   /// <summary>The names of the sets of changed cells in the world's maps.</summary>
   public IReadOnlyList<string> override_sets { get; }

   /// <summary>Whether the scripts compile.</summary>
   public bool is_right => messages.All(message => !message.is_error);

   /// <summary>The result in one line.</summary>
   public string summary
   {
      get
      {
         int errors = messages.Count(message => message.is_error);
         int warnings = messages.Count - errors;

         if (errors > 0 || result is null)
         {
            return $"{errors} error(s), {warnings} warning(s)";
         }

         return $"{result.script_count} scripts, {result.flag_names.Count} flags, {result.variables.Count} " +
                $"variables, {result.code.Length} B code, {result.save_bytes} B save" +
                (warnings > 0 ? $", {warnings} warning(s)" : "");
      }
   }

   /// <summary>The declarations of a kind.</summary>
   /// <param name="kind">The kind.</param>
   public IEnumerable<ScriptName> of_kind(string kind) => items.Where(item => item.kind == kind);

   /// <summary>The declaration with a name, or null.</summary>
   /// <param name="name">The name.</param>
   public ScriptName? find(string name) => items.FirstOrDefault(item => item.name == name);

   /// <summary>The declared names by kind, for completion.</summary>
   public IReadOnlyDictionary<string, IReadOnlyList<string>> names()
   {
      Dictionary<string, IReadOnlyList<string>> found = KINDS.ToDictionary(
         kind => kind, IReadOnlyList<string> (kind) => of_kind(kind).Select(item => item.name).ToList());
      found[ScriptWords.OVERRIDES] = override_sets;
      return found;
   }

   private static IEnumerable<ScriptName> named(string kind, OrderedDictionary<string, ScriptNode> table,
                                                Func<ScriptNode, string> detail)
   {
      return table.Select(entry => new ScriptName(kind, entry.Key, entry.Value.file, entry.Value.line,
                                                  detail(entry.Value)))
                  .OrderBy(item => item.file, PythonText.order).ThenBy(item => item.line);
   }

   private static string variable_detail(ScriptNode node, VariableRange range)
   {
      return $"{node.text("type")} {node.text("lifetime")} {range.lowest}..{range.highest}";
   }

   private static string native_detail(ScriptNode node)
   {
      return $"({string.Join(", ", (List<string>)node["params"]!)}){(node.on("returns") ? " -> value" : "")}" +
             (node.on("waits") ? " waits" : "");
   }

   private static string map_detail(ScriptNode map, IReadOnlyDictionary<string, string> texts)
   {
      string[] lines = (texts.GetValueOrDefault(map.file) ?? "").Split('\n');
      return string.Join(", ", map.nodes("entries").Select(
                            entry => $"{entry.text("kind")}{condition(entry)} {ARROW} {entry.text("script")}"));

      // The condition as it is written, between the kind and the arrow.
      string condition(ScriptNode entry)
      {
         if (!entry.has("cond") || entry.line < 1 || entry.line > lines.Length)
         {
            return "";
         }

         string kind = entry.text("kind")!;
         string line = lines[entry.line - 1];
         int start = line.IndexOf(kind, StringComparison.Ordinal);
         int end = start < 0 ? -1 : line.IndexOf(ARROW, start, StringComparison.Ordinal);
         return end > start ? " " + line[(start + kind.Length)..end].Trim() : "";
      }
   }
}
