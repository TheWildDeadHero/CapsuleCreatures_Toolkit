using Jade.Core.Compilers;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Tests;

/// <summary>A small asset manifest in a folder of its own, open on the Assets page.</summary>
internal sealed class TestAssets : IDisposable
{
   private const string MANIFEST = """
      {"schema": "capsule.assets/1", "id": "test", "includes": ["more.json"], "text_tables": ["text/en/main.json"],
       "language": "en",
       "assets": [
         {"key": "sprite:HERO", "kind": "sprite", "width": 8, "height": 8, "palette": ["#ff0000", "#00ff00"],
          "frames": [{"shapes": [{"shape": "rect", "color": 1, "w": 4}]},
                     {"shapes": [{"shape": "rect", "color": 2, "w": 8}]}],
          "animations": [{"frames": [0, 1], "durations": [8, 4]}]},
         {"key": "text:HELLO", "kind": "text", "text": "Hello"},
         {"key": "text:CREDITS HEAD 01", "kind": "text", "text": "STAFF"},
         {"key": "text:CREDITS NAMES 01", "kind": "text", "text": "Ann\nBob"},
         {"key": "font:SMALL", "kind": "font", "font": "small.json"}]}
      """;

   private const string FONT = """
      {"schema": "capsule.font/2", "name": "small", "cell": [8, 4], "line_height": 5,
       "glyphs": {"A": {"width": 3, "rows": ["01000000", "10100000", "11100000", "10100000"]},
                  "B": {"width": 3, "rows": ["11000000", "11100000", "10100000", "11000000"]}}}
      """;

   private readonly string folder = Directory.CreateTempSubdirectory("jade-assets-").FullName;

   public TestAssets()
   {
      Directory.CreateDirectory(path("reference"));
      Directory.CreateDirectory(path("text/en"));
      Directory.CreateDirectory(path("text/de"));
      File.WriteAllText(path("reference/project.json"),
                        """{"schema": "capsule.project/1", "name": "Test game", "assets": "assets.json"}""");
      File.WriteAllText(path("assets.json"), MANIFEST);
      File.WriteAllText(path("more.json"), """{"schema": "capsule.assets/1", "id": "more", "assets": []}""");
      File.WriteAllText(path("text/en/main.json"), """
         {"schema": "capsule.texts/1", "language": "en", "texts": {"text:A": "One", "text:B": "Two"}}
         """);
      File.WriteAllText(path("text/de/main.json"), """
         {"schema": "capsule.texts/1", "language": "de", "texts": {"text:A": "Eins"}}
         """);
      File.WriteAllText(path("small.json"), FONT);
      studio = new Studio(new UserSettings(path("settings.json"))) { host = host };
      studio.status += text => status = text;
   }

   /// <summary>What the status bar says.</summary>
   public string status { get; private set; } = "";

   public Studio studio { get; }

   public AssetsPage page => (AssetsPage)studio.page_of("assets");

   public SilentHost host { get; } = new();

   /// <summary>Opens the game and shows a panel of the page.</summary>
   public async Task<PagePanel> open(string panel)
   {
      await studio.open(path("reference/project.json"));
      studio.show_page("assets");
      page.view();
      page.show_panel(panel);
      return page.panel;
   }

   public string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   /// <summary>A picture file of one color.</summary>
   public string picture(string file, int w, int h, (byte, byte, byte) color)
   {
      PixelImage image = new(w, h);

      for (int i = 0; i < image.count; i++)
      {
         image.set(i, color);
      }

      PngFile.write(path(file), image);
      return path(file);
   }

   public void Dispose() => Directory.Delete(folder, true);
}
