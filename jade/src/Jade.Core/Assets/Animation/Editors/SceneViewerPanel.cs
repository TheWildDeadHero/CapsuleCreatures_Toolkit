using Jade.Core.Assets.Editors;
using Jade.Core.Compilers;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Assets.Animation.Editors;

/// <summary>Shows the engine's animation sandbox frame by frame, drawn by its viewer program.</summary>
public sealed class SceneViewerPanel : AssetPanel
{
   private const string SETTING = "anim_scene/viewer";
   private const int ZOOM = 2;
   private const int LEFT_WEIGHT = 1;
   private const int RIGHT_WEIGHT = 3;

   private readonly FrameBar bar;
   private List<AnimScene> scenes = [];
   private bool is_started;
   private bool is_reading;
   private SceneViewer? viewer;
   private string report = "";
   private PixelImage? picture;
   private int pictured;

   /// <summary>Makes the panel.</summary>
   public SceneViewerPanel(AssetsPage page) : base(page)
   {
      bar = new FrameBar(this, show_frame);
   }

   /// <inheritdoc/>
   public override string id => "anim_scene";

   /// <inheritdoc/>
   public override string title => "Anim scenes";

   /// <inheritdoc/>
   public override void stop() => bar.stop();

   /// <inheritdoc/>
   public override void documents_changed()
   {
      if (!is_started && page.session is not null)
      {
         start();
      }

      refresh();
   }

   /// <inheritdoc/>
   protected override Node content()
   {
      AnimScene? scene = scenes.FirstOrDefault(s => bar.frame >= s.first && bar.frame < s.first + s.frames);
      string where = viewer is null ? "No viewer yet: build the engine's tests (capsule_anim_view), then Find."
         : $"Frame {bar.frame}" + (scene is null ? ""
                                      : $": scene {scene.index} {scene.name}, its frame {bar.frame - scene.first}");
      return new Split(
         true, controls(scene),
         new Column(
            picture is null ? new Label("") { weight = 1 }
               : new Scroll(show(picture, ZOOM, (viewer!.program, pictured), "picture")) { weight = 1 },
            new Label(where) { key = "where" }, bar.view()) { weight = RIGHT_WEIGHT });
   }

   private Column controls(AnimScene? scene)
   {
      return new Column(
         new Label("The engine's viewer (capsule_anim_view):"),
         new TextField(null, viewer?.program ?? "", text => use(text))
         {
            key = "viewer", placeholder = "not found: Find or Browse...",
         },
         new Row(
            new Button("Find", find) { tip = "Looks in the engine's build folders and CAPSULE_ANIM_VIEW" },
            new Button("Browse...", () => attempt(browse)),
            new Button("Check", () => attempt(check)) { tip = "Two rounds of every scene; the sandbox's report" })
         {
            wraps = true,
         },
         new Label(report) { key = "report" },
         new EntryList(scenes.Select(s => new ListEntry(
                                        $"{s.index}", $"{s.index} {s.name}: frames {s.first} to {s.first + s.frames - 1}"))
                             .ToList(), scene is null ? null : $"{scene.index}",
                       chosen => bar.go_to(scenes[int.Parse(chosen)].first)) { key = "scenes", weight = 1 })
      {
         weight = LEFT_WEIGHT,
      };
   }

   private void start()
   {
      is_started = true;
      scenes = SceneViewer.scenes();
      bar.set_range(1, scenes.Sum(scene => scene.frames));
      string? saved = page.studio?.settings.get(SETTING) as string;

      if ((File.Exists(saved) ? saved : SceneViewer.find()) is string program)
      {
         use(program, false);
      }
   }

   private void find()
   {
      if (SceneViewer.find() is string program)
      {
         use(program);
      }
      else
      {
         say("No capsule_anim_view found: build the engine's tests, or Browse... for it");
      }
   }

   private async Task browse()
   {
      if (await host.open_file(new FileQuestion("The engine's capsule_anim_view", ".exe", "*")) is string program)
      {
         use(program);
      }
   }

   private void use(string program, bool is_remembered = true)
   {
      if (string.IsNullOrWhiteSpace(program))
      {
         return;
      }

      try
      {
         viewer = new SceneViewer(program.Trim());
      }
      catch (ViewerError e)
      {
         (viewer, picture) = (null, null);
         refresh();
         say($"Viewer: {e.Message}");
         return;
      }

      if (is_remembered)
      {
         page.studio?.settings.set(SETTING, viewer.program);
      }

      picture = null;
      show_frame();
   }

   private async Task check()
   {
      if (viewer is not SceneViewer asked)
      {
         say("Check: no viewer is chosen");
         return;
      }

      report = await host.background(() =>
      {
         try
         {
            (bool is_passed, string text) = asked.check();
            return (is_passed ? "Passed: " : "Failed: ") + text;
         }
         catch (ViewerError e)
         {
            return e.Message;
         }
      });
   }

   /// <summary>Shows the bar's frame. The program runs beside the window; frames asked for meanwhile come after it.
   /// </summary>
   private async void show_frame()
   {
      if (viewer is null || is_reading)
      {
         refresh();
         return;
      }

      is_reading = true;

      while (viewer is SceneViewer asked && (picture is null || pictured != bar.frame))
      {
         int number = bar.frame;
         (PixelImage? image, string? problem) = asked.has(number) ? (asked.frame(number), null)
            : await host.background(() => read(asked, number));

         if (problem is not null)
         {
            bar.stop();
            picture = null;
            refresh();
            say($"Viewer: {problem}");
            break;
         }

         (picture, pictured) = (image, number);
      }

      is_reading = false;
      refresh();
   }

   private static (PixelImage? image, string? problem) read(SceneViewer viewer, int number)
   {
      try
      {
         return (viewer.frame(number), null);
      }
      catch (Exception e) when (e is ViewerError or IOException or UnauthorizedAccessException)
      {
         return (null, e.Message);
      }
   }
}
