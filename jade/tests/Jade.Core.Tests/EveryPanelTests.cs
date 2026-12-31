using Jade.Core.Assets.Texts;
using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>Opens the engine's sample games as a user does and looks at every tab of every page.</summary>
[Collection(SharedSettings.NAME)]
public sealed class EveryPanelTests : IDisposable
{
   private static readonly string[] folders = ["apps", "samples"];
   private readonly string folder = Directory.CreateTempSubdirectory("jade-panels-").FullName;

   public void Dispose() => Directory.Delete(folder, true);

   private static IEnumerable<string> games()
   {
      return folders.Select(name => Path.Combine(EngineFolder.required, name)).Where(Directory.Exists)
                    .SelectMany(place => Directory.EnumerateFiles(place, "project.json", SearchOption.AllDirectories))
                    .Where(path => JsonText.load(path).text("schema") == ProjectManifest.SCHEMA)
                    .Order(StringComparer.Ordinal);
   }

   [Fact]
   public void a_font_file_that_is_missing_is_refused()
   {
      Assert.Throws<DocumentError>(() => CellFont.parse(Path.Combine(folder, "fonts/none.txt")));
   }

   [EngineFact]
   public async Task every_tab_shows_every_sample_and_changes_nothing()
   {
      List<string> problems = [];
      int shown = 0;

      foreach (string game in games())
      {
         SilentHost host = new();
         Studio studio = new(new UserSettings(Path.Combine(folder, "settings.json"))) { host = host };
         Assert.True(await studio.open(game), string.Join('\n', host.asked));
         problems.AddRange(host.asked.Select(text => $"{game}: {text}"));

         foreach (StudioPage page in studio.pages)
         {
            studio.show_page(page.id);

            foreach (PagePanel panel in (page as TabbedPage)?.panels.ToList() ?? [])
            {
               try
               {
                  ((TabbedPage)page).show_panel(panel.id);
                  string text = studio.view().describe();
                  _ = studio.menus;
                  shown += text.Length > 0 ? 1 : 0;
               }
               catch (Exception e)
               {
                  problems.Add($"{game} {page.id}/{panel.id}: {e}");
               }
            }
         }

         problems.AddRange(studio.workspace.unsaved.Select(document => $"{game}: {document.path} changed"));
         studio.stop();
      }

      Assert.True(problems.Count == 0, string.Join('\n', problems));
      Assert.True(shown > 0);
   }
}
