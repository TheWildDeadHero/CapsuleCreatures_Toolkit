using System.Globalization;
using System.Text.RegularExpressions;
using Jade.Core.Compilers;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Projects;

namespace Jade.Core.Games.Upgrades;

/// <summary>A file an upgrade changes.</summary>
/// <param name="path">Its path in the game.</param>
/// <param name="data">Its new content.</param>
/// <param name="steps">The steps it took.</param>
/// <param name="context">What the steps added.</param>
internal sealed record UpgradedFile(string path, JsonObject data, IReadOnlyList<UpgradeStep> steps,
                                    UpgradeContext context);

/// <summary>The upgrade of a game made with an older release: which files change, and writing them.</summary>
internal sealed partial class GameUpgrade
{
   private const string BACKUPS = "upgrade-backups";
   private const int SHOWN_LINES = 12;

   private static readonly IReadOnlyCollection<string> skipped =
      [BACKUPS, "build", ".venv", "node_modules", "__pycache__"];

   private readonly string game;

   private GameUpgrade(string game)
   {
      this.game = game;
   }

   /// <summary>The files that change.</summary>
   public List<UpgradedFile> files { get; } = [];

   /// <summary>Why files cannot be read or upgraded, a line for each.</summary>
   public List<string> refused { get; } = [];

   /// <summary>What changes, a line for each step and new file.</summary>
   public List<string> lines => files.SelectMany(file => file.steps
      .Select(step => $"{file.path}: {step.kind}/{step.from} -> {step.to} ({step.release}): {step.summary}")
      .Concat(file.context.files.Select(added => $"{added.path}: new file"))).ToList();

   /// <summary>What the steps have to say to the user.</summary>
   public List<string> notes => files.SelectMany(file => file.context.notes).ToList();

   /// <summary>Works out what an upgrade changes; nothing is written.</summary>
   /// <param name="path">The game's folder, or its project manifest.</param>
   /// <param name="steps">The steps known, or null for all there are.</param>
   public static GameUpgrade plan(string path, IReadOnlyList<UpgradeStep>? steps = null)
   {
      GameUpgrade made = new(folder_of(Path.GetFullPath(path)));

      if (!Directory.Exists(made.game))
      {
         return made;
      }

      foreach (string file in PlainPath.files_below(made.game, skipped).Where(is_data))
      {
         made.add(file, steps ?? UpgradeStep.all);
      }

      return made;
   }

   /// <summary>Writes the changed files, the originals having been copied first.</summary>
   /// <returns>The folder the originals are in, or null when nothing changed.</returns>
   /// <exception cref="DocumentError">A file cannot be upgraded or written.</exception>
   public string? apply()
   {
      if (refused.Count > 0)
      {
         throw new DocumentError($"refused files: {string.Join("; ", refused)}");
      }

      // The added files first: when writing stops half way, the old documents still upgrade again.
      List<(string path, JsonObject data)> writes = [];

      foreach (UpgradedFile file in files)
      {
         foreach ((string path, JsonObject data) in file.context.files)
         {
            string target = PlainPath.below(game, path);
            writes.Add(!Path.Exists(target) ? (target, data) : throw new DocumentError(
               $"{file.path}: the upgrade adds {path}, which exists already; nothing written"));
         }
      }

      writes.AddRange(files.Select(file => (PlainPath.below(game, file.path), file.data)));

      if (writes.Count == 0)
      {
         return null;
      }

      string time = DateTime.UtcNow.ToString("yyyyMMdd'T'HHmmss'Z'", CultureInfo.InvariantCulture);
      string backup = Path.Combine(game, BACKUPS, time);

      foreach (UpgradedFile file in files)
      {
         string copy = PlainPath.below(backup, file.path);
         Directory.CreateDirectory(Path.GetDirectoryName(copy)!);
         File.Copy(PlainPath.below(game, file.path), copy, true);
      }

      write_all(writes);
      return backup;
   }

   /// <summary>The question whether to upgrade.</summary>
   public string describe()
   {
      bool is_one = files.Count == 1;
      return $"This game was made with an older release: {files.Count} of its files {(is_one ? "is" : "are")} in an " +
             $"older format.\n\nUpgrade {(is_one ? "it" : "them")} now? The originals are copied to {BACKUPS}/ in " +
             $"the game folder first.\n\n{shown([.. lines, .. notes.Select(note => $"note: {note}")])}";
   }

   /// <summary>The first lines of a long list.</summary>
   public static string shown(IReadOnlyList<string> lines)
   {
      IEnumerable<string> more = lines.Count > SHOWN_LINES ? [$"... and {lines.Count - SHOWN_LINES} more"] : [];
      return string.Join('\n', lines.Take(SHOWN_LINES).Concat(more));
   }

   private static string folder_of(string path)
   {
      string folder = File.Exists(path) ? Path.GetDirectoryName(path)! : path;
      return Path.GetFileName(folder) == GameProject.REFERENCE_FOLDER &&
             File.Exists(Path.Combine(folder, GameProject.FILE))
         ? Path.GetDirectoryName(folder)!
         : folder;
   }

   private static bool is_data(string file)
   {
      return file.EndsWith(".json") && !file.Split('/')[..^1].Any(folder => folder.StartsWith('.'));
   }

   private void add(string file, IReadOnlyList<UpgradeStep> steps)
   {
      JsonObject data;

      try
      {
         if (JsonText.parse(ManifestFiles.text(PlainPath.below(game, file))) is not JsonObject found)
         {
            return;
         }

         data = found;
      }
      catch (UnreadableFile e)
      {
         refused.Add($"{file}: cannot read ({e.Message})");
         return;
      }
      catch (System.Text.Json.JsonException)
      {
         // Not every file with this ending is one of ours.
         return;
      }

      if (schema().Match(data.text("schema") ?? "") is not { Success: true } name ||
          !long.TryParse(name.Groups["version"].Value, out long version))
      {
         return;
      }

      string kind = name.Groups["kind"].Value;
      List<UpgradeStep> taken = [];
      UpgradeContext context = new(file);

      while (steps.FirstOrDefault(s => s.kind == kind && s.from == version) is UpgradeStep step)
      {
         data = step.upgrade(data, context);

         if (data.text("schema") != $"{kind}/{step.to}")
         {
            refused.Add($"{file}: {file}: the step from {kind}/{step.from} did not produce {kind}/{step.to}");
            return;
         }

         taken.Add(step);
         version = step.to;
      }

      if (taken.Count > 0)
      {
         files.Add(new UpgradedFile(file, data, taken, context));
      }
   }

   private static void write_all(List<(string path, JsonObject data)> writes)
   {
      static string temporary(string path) =>
         Path.Combine(Path.GetDirectoryName(path)!, $".{Path.GetFileName(path)}.tmp");
      JsonLayout layout = new(1, false);

      try
      {
         foreach ((string path, JsonObject data) in writes)
         {
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(temporary(path), layout.format(data) + "\n");
         }
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         writes.ForEach(write => File.Delete(temporary(write.path)));
         throw new DocumentError($"cannot write ({e.Message}); nothing written");
      }

      foreach ((string path, _) in writes)
      {
         File.Move(temporary(path), path, true);
      }
   }

   [GeneratedRegex(@"\A(?<kind>capsule\.[a-z_-]+)/(?<version>[0-9]+)\z")]
   private static partial Regex schema();
}
