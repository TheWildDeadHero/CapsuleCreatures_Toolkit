using Jade.Core.Builds;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Projects;

/// <summary>The build folder whose files the panels read. It is remembered for each project.</summary>
/// <param name="page">The Project page.</param>
internal sealed class BuildFolderChoice(ProjectPage page)
{
   private const string REMEMBERED = "gba_memory/build_folder/";

   private string? chosen;

   /// <summary>Raised when another folder was chosen.</summary>
   public event Action? changed;

   /// <summary>The folder, or null.</summary>
   public BuildFolder? folder => shown is { Length: > 0 } path ? new BuildFolder(path) : null;

   private string shown => chosen ??= page.studio?.settings.get(key) as string ?? found().FirstOrDefault() ?? "";

   private string key => REMEMBERED + (page.project?.path ?? "none");

   /// <summary>Forgets the choice of the project that was open.</summary>
   public void close() => chosen = null;

   public Row view(string tip, Func<Task> browse, params IReadOnlyList<Node> more)
   {
      return new Row(
      [
         new TextField("Build folder", shown, use) { weight = 1, suggestions = found(), tip = tip },
         new Button("Browse...", () => _ = browse()),
         .. more,
      ]);
   }

   /// <summary>Reads another folder.</summary>
   public void use(string path)
   {
      if (path.Trim() != shown)
      {
         chosen = path.Trim();
         page.studio?.settings.set(key, chosen);
      }

      changed?.Invoke();
   }

   private List<string> found()
   {
      try
      {
         return page.project is Document project
            ? BuildFolder.of_game(ProjectManifest.game_folder(project)).Select(build => build.path).ToList()
            : [];
      }
      catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
      {
         return [];
      }
   }
}
