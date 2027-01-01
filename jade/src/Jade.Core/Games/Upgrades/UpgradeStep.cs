using Jade.Core.Json;

namespace Jade.Core.Games.Upgrades;

/// <summary>What a step may do besides changing its document.</summary>
/// <param name="path">The document's path in the game.</param>
internal sealed class UpgradeContext(string path)
{
   /// <summary>Files the upgrade adds: the path in the game and the content.</summary>
   public List<(string path, JsonObject data)> files { get; } = [];

   /// <summary>Lines for the user: what a step could not decide.</summary>
   public List<string> notes { get; } = [];

   /// <summary>Adds a file beside the document.</summary>
   public void add_file(string relative, JsonObject data)
   {
      int slash = path.LastIndexOf('/');
      files.Add((slash < 0 ? relative : $"{path[..slash]}/{relative}", data));
   }

   /// <summary>Tells the user something about the document.</summary>
   public void note(string text) => notes.Add($"{path}: {text}");
}

/// <summary>Brings documents of one kind from one version to the next.</summary>
/// <param name="kind">The kind, such as "capsule.map".</param>
/// <param name="from">The version it starts from.</param>
/// <param name="release">The release that brought the new version.</param>
/// <param name="summary">What changes, in one sentence for the user.</param>
/// <param name="upgrade">Gives the new document; it may change the one it gets.</param>
internal sealed record UpgradeStep(string kind, long from, string release, string summary,
                                   Func<JsonObject, UpgradeContext, JsonObject> upgrade)
{
   /// <summary>
   /// Every step there is. No format has changed since the first release; the first change that needs one adds it here
   /// and to the engine's tools/migrations.
   /// </summary>
   public static IReadOnlyList<UpgradeStep> all { get; } = [];

   /// <summary>The version it leads to.</summary>
   public long to => from + 1;
}
