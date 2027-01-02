using Jade.Core.Audio;
using Jade.Core.Audio.Editors;
using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages;

/// <summary>The page of a game's audio manifest: songs, instruments, samples and sound effects.</summary>
public sealed class AudioPage : TabbedPage
{
   private const string DEFAULT_NAME = "audio.json";
   private const double PROBLEMS_HEIGHT = 64;

   private int checks;
   private int checked_revision = -1;

   /// <summary>Makes the page with its panels.</summary>
   public AudioPage()
   {
      panels =
      [
         new SongPanel(this),
         new InstrumentPanel(this),
         new SamplePanel(this),
         new MidiPanel(this),
         new SoundPanel(this),
      ];
   }

   /// <inheritdoc/>
   public override string id => "audio";

   /// <inheritdoc/>
   public override string title => "Audio";

   /// <inheritdoc/>
   public override string file_key => "audio";

   /// <inheritdoc/>
   public override IReadOnlyList<PagePanel> panels { get; }

   /// <summary>The open manifest, or null.</summary>
   public Document? document { get; private set; }

   /// <summary>What is wrong with the manifest.</summary>
   public IReadOnlyList<string> problems { get; private set; } = [];

   /// <inheritdoc/>
   public override IReadOnlyList<Document> documents => document is null ? [] : [document];

   /// <inheritdoc/>
   public override IReadOnlyList<Menu> menus =>
   [
      new Menu("Audio",
      [
         new MenuEntry("New audio manifest...", () => attempt(new_file)),
         new MenuEntry("Open audio manifest...", () => attempt(choose_file)),
         new MenuEntry("Save audio manifest as...", () => attempt(save_as)) { enabled = document is not null },
         new MenuEntry("Check manifest", check_now) { enabled = document is not null },
         new MenuEntry("Show the render folder", show_render_folder),
      ]),
   ];

   /// <inheritdoc/>
   public override IReadOnlyList<Node> front_remarks
   {
      get
      {
         return document is null ? []
            : problems.Count == 0
               ? [new Label("No problems: the build's audio compiler takes this manifest", TextStyle.Muted)]
               : problems.Select(Node (p) => new Label(p, TextStyle.Error) { selectable = true }).ToList();
      }
   }

   /// <inheritdoc/>
   public override Node view()
   {
      if (document is null)
      {
         return base.view();
      }

      return new Split(false, base.view() with { weight = 1 },
                       new Scroll(new Column([.. front_remarks]))
                       {
                          key = "problems", height = PROBLEMS_HEIGHT,
                          tip = "What the audio compiler finds in the manifest (the build refuses these)",
                       });
   }

   /// <inheritdoc/>
   public override void documents_changed()
   {
      base.documents_changed();
      check();
   }

   /// <inheritdoc/>
   protected override void open_file(string path)
   {
      document = workspace.open(path, AudioRules.SCHEMA, this, Document.open_keeping_layout);
      checked_revision = -1;

      forget();
      check();
   }

   private void forget()
   {
      foreach (AudioPanel panel in panels.OfType<AudioPanel>())
      {
         panel.manifest_opened();
      }
   }

   /// <inheritdoc/>
   protected override void close_file()
   {
      document = null;
      problems = [];
      checks++;
      forget();
   }

   /// <inheritdoc/>
   protected override Node closed_view()
   {
      return new Column(new Label("This game has no audio yet", TextStyle.Heading),
                        new Label("An audio manifest holds the game's songs, instruments, samples and sounds. The " +
                                  "Audio menu makes or opens one."));
   }

   /// <summary>Checks a copy of the manifest while the page stays usable.</summary>
   private async void check()
   {
      if (document is not Document current || current.revision == checked_revision)
      {
         return;
      }

      checked_revision = current.revision;
      int number = ++checks;
      JsonObject copy = JsonValues.copy_object(current.data);
      Dictionary<string, byte[]> unsaved = new(current.pending_files);
      string folder = current.folder;
      IReadOnlyList<string> found = await host.background(() => problems_of(copy, folder, unsaved));

      // A newer check or another manifest came meanwhile.
      if (number == checks)
      {
         problems = found;
         refresh();
      }
   }

   private static IReadOnlyList<string> problems_of(JsonObject data, string folder, Dictionary<string, byte[]> unsaved)
   {
      try
      {
         return AudioManifest.check(data, folder, unsaved).problems;
      }
      catch (Exception e) when (e is IOException or UnauthorizedAccessException)
      {
         return [$"check failed: {e.Message}"];
      }
   }

   private void check_now()
   {
      checks++;
      problems = AudioEntries.validate(document!);
      refresh();
      say(problems.Count > 0 ? $"{problems.Count} problems" : "No problems");
   }

   private void show_render_folder()
   {
      attempt(() =>
      {
         Directory.CreateDirectory(RenderBar.folder);
         host.open_outside(RenderBar.folder);
         say($"Render folder: {RenderBar.folder}");
      });
   }

   private async Task new_file()
   {
      if (await can_leave() &&
          await host.save_file(new FileQuestion("New audio manifest", ".json") { name = DEFAULT_NAME }) is string path)
      {
         Document.create(path, AudioRules.SCHEMA).save();
         open(path);
      }
   }

   private async Task choose_file()
   {
      if (await can_leave() && await host.open_file(new FileQuestion("Open audio manifest", ".json")) is string path)
      {
         open(path);
      }
   }

   private async Task<bool> can_leave() => studio is null || await studio.settle_changes();

   /// <summary>Writes the manifest under another name and goes on with that file; its data files go with it.</summary>
   private async Task save_as()
   {
      if (document is not Document old || await host.save_file(
             new FileQuestion("Save audio manifest as", ".json") { name = DEFAULT_NAME }) is not string path)
      {
         return;
      }

      if (PathText.real(path) == PathText.real(old.path))
      {
         old.save();
         return;
      }

      Document copy = new(JsonValues.copy_object(old.data), path, old.schema);

      foreach (string file in AudioEntries.files(old))
      {
         if (old.pending_files.TryGetValue(file, out byte[]? bytes))
         {
            copy.pending_files[file] = bytes;
         }
         else if (copy.folder != old.folder && File.Exists(Path.Combine(old.folder, file)))
         {
            copy.pending_files[file] = File.ReadAllBytes(Path.Combine(old.folder, file));
         }
      }

      copy.save();
      old.restore(false);
      open(path);
      say($"Saved {path}");
   }
}
