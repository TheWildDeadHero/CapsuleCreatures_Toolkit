using System.Text.RegularExpressions;
using Jade.Core.Json;

namespace Jade.Core.Plugins;

/// <summary>A window a plugin adds.</summary>
/// <param name="plugin">The plugin.</param>
/// <param name="id">Its name in the program.</param>
/// <param name="title">Its title.</param>
/// <param name="needs">What it opens: "world", "game", "file" or "nothing".</param>
/// <param name="suffixes">The endings of the files it opens.</param>
/// <param name="hosts">The pages it is on, as the Python editor names them.</param>
internal sealed record PluginWindow(string plugin, string id, string title, string needs,
                                    IReadOnlyList<string> suffixes, IReadOnlyList<string> hosts);

/// <summary>Something of a plugin that fills the bestiary from a file.</summary>
/// <param name="plugin">The plugin.</param>
/// <param name="id">Its name in the program.</param>
/// <param name="title">Its title.</param>
/// <param name="description">What it reads.</param>
/// <param name="endings">The endings of the files it reads; none for any.</param>
internal sealed record BestiaryImporter(string plugin, string id, string title, string description,
                                        IReadOnlyList<string> endings);

/// <summary>A command a plugin adds.</summary>
internal sealed record PluginCommand(string plugin, string group, string name, string help,
                                     IReadOnlyList<CommandArgument> arguments);

/// <summary>How a command's argument is written.</summary>
internal enum ArgumentKind
{
   /// <summary>One value.</summary>
   Text,

   /// <summary>Any number of values.</summary>
   List,

   /// <summary>The flag again before each value.</summary>
   Repeated,

   /// <summary>A flag alone.</summary>
   Switch,
}

/// <summary>An argument of a plugin's command.</summary>
/// <param name="name">Its name.</param>
/// <param name="flag">The flag before its value, or null for a value that has its place.</param>
/// <param name="help">What it means.</param>
/// <param name="kind">How it is written.</param>
/// <param name="choices">The values it can have, or none for any.</param>
/// <param name="is_required">Whether it must be given.</param>
/// <param name="usual">What it is when it is left out, or null.</param>
internal sealed record CommandArgument(string name, string? flag, string help, ArgumentKind kind,
                                       IReadOnlyList<string> choices, bool is_required, string? usual);

/// <summary>A file format of a plugin's data.</summary>
internal sealed record PluginFormat(string plugin, string id, string title, string suffix, bool can_export,
                                    bool can_import);

/// <summary>A text a plugin shows for a record.</summary>
internal sealed record PluginPreview(string plugin, string id, string title, IReadOnlyList<string> points);

/// <summary>Something a plugin adds to one of the Python editor's windows.</summary>
internal sealed record PluginExtra(string plugin, string kind, string title)
{
   /// <summary>The kind of a tab on the bestiary's page.</summary>
   public const string BESTIARY_TAB = "bestiary_tab";
}

/// <summary>What a game's plugins add to the editor, as plugin_host.py tells it.</summary>
internal sealed partial class Contributions
{
   /// <summary>Nothing.</summary>
   public static Contributions none { get; } = new([]);

   /// <summary>Reads the answer to "contributions".</summary>
   public Contributions(JsonObject answer)
   {
      follows_renames = answer.get("follows_renames") is true;
      checks_worlds = answer.get("checks_worlds") is true;
      checks_bestiaries = answer.get("checks_bestiaries") is true;
      loaded = texts(answer.get("loaded"));
      errors = rows(answer, "errors").Select(row => ((string)row[0]!, (string)row[1]!)).ToList();
      windows = rows(answer, "panels").Select(
         row => new PluginWindow(text(row, 0), text(row, 1), text(row, 2), text(row, 3), texts(row[4]),
                                 texts(row[5]))).ToList();
      commands = rows(answer, "commands").Select(
         row => new PluginCommand(text(row, 0), text(row, 1), text(row, 2), text(row, 3),
                                  ((JsonArray)row[4]!).objects().Select(argument).ToList())).ToList();
      formats = rows(answer, "formats").Select(
         row => new PluginFormat(text(row, 0), text(row, 1), text(row, 2), text(row, 3), row[4] is true,
                                 row[5] is true)).ToList();
      previews = rows(answer, "previews").Select(
         row => new PluginPreview(text(row, 0), text(row, 1), text(row, 2), texts(row[3]))).ToList();
      templates = rows(answer, "templates").Select(row => (text(row, 0), text(row, 1))).ToList();
      importers = rows(answer, "importers").Select(
         row => new BestiaryImporter(text(row, 0), text(row, 1), text(row, 2), text(row, 3),
                                     endings(text(row, 4)))).ToList();
      extras = rows(answer, "others").Select(
         row => new PluginExtra(text(row, 0), text(row, 1), text(row, 2))).ToList();
   }

   /// <summary>Whether a plugin's code follows renames in the battle data.</summary>
   public bool follows_renames { get; }

   /// <summary>Whether a plugin's code checks worlds.</summary>
   public bool checks_worlds { get; }

   /// <summary>Whether a plugin's code checks bestiaries.</summary>
   public bool checks_bestiaries { get; }

   /// <summary>The ids of the plugins that loaded.</summary>
   public IReadOnlyList<string> loaded { get; }

   /// <summary>The folders of the plugins that did not, and why.</summary>
   public IReadOnlyList<(string folder, string problem)> errors { get; }

   /// <summary>Windows.</summary>
   public IReadOnlyList<PluginWindow> windows { get; }

   /// <summary>Commands.</summary>
   public IReadOnlyList<PluginCommand> commands { get; }

   /// <summary>File formats.</summary>
   public IReadOnlyList<PluginFormat> formats { get; }

   /// <summary>Previews.</summary>
   public IReadOnlyList<PluginPreview> previews { get; }

   /// <summary>Templates of battle data: the plugin and the folder.</summary>
   public IReadOnlyList<(string plugin, string folder)> templates { get; }

   /// <summary>What fills the bestiary from files.</summary>
   public IReadOnlyList<BestiaryImporter> importers { get; }

   /// <summary>What needs a window of the Python editor.</summary>
   public IReadOnlyList<PluginExtra> extras { get; }

   private static CommandArgument argument(JsonObject described)
   {
      return new CommandArgument(described.text("name")!, described.text("flag"), described.text("help") ?? "",
                                 described.text("kind") switch
                                 {
                                    "list" => ArgumentKind.List,
                                    "repeated" => ArgumentKind.Repeated,
                                    "switch" => ArgumentKind.Switch,
                                    _ => ArgumentKind.Text,
                                 }, texts(described.get("choices")), described.get("required") is true,
                                 described.text("default"));
   }

   private static IEnumerable<JsonArray> rows(JsonObject answer, string kind)
   {
      return answer.array(kind)?.OfType<JsonArray>() ?? [];
   }

   private static string text(JsonArray row, int column) => row[column] as string ?? "";

   /// <summary>The endings of a file filter such as "CSV files (*.csv);;All files (*)": those of its first kind.
   /// </summary>
   private static List<string> endings(string filter)
   {
      return ending().Matches(filter.Split(";;")[0]).Select(match => match.Groups["ending"].Value).ToList();
   }

   [GeneratedRegex(@"\*(?<ending>\.[^\s()*;]+)")]
   private static partial Regex ending();

   private static List<string> texts(object? list) => (list as JsonArray)?.OfType<string>().ToList() ?? [];
}
