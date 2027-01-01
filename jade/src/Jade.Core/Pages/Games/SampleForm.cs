using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Games;

/// <summary>Copies a sample project of the engine into a game of the user's own.</summary>
internal sealed class SampleForm : Panel
{
   /// <summary>The form's title.</summary>
   public const string TITLE = "Open a sample";

   private const double LIST_WIDTH = 260;
   private const double LIST_HEIGHT = 220;

   private readonly List<GameSample> samples;
   private string folder = "";
   private string name = "";
   private string message;

   /// <summary>Creates the form.</summary>
   public SampleForm()
   {
      (samples, List<string> problems) = GameSamples.discover();
      sample = samples.FirstOrDefault();
      message = string.Join('\n', problems);
   }

   public override string id => "sample";

   public override string title => TITLE;

   /// <summary>The sample chosen, or null when there is none.</summary>
   public GameSample? sample { get; private set; }

   /// <summary>Asks for a sample and a folder until the sample is copied.</summary>
   /// <returns>The copy's project manifest, or null when cancelled.</returns>
   public async Task<string?> ask(IPanelHost window)
   {
      while (await window.show_form(TITLE, this, "Copy and open", () => sample is not null))
      {
         try
         {
            return make();
         }
         catch (Exception e) when (e is DocumentError or IOException or UnauthorizedAccessException)
         {
            message = e.Message;
         }
      }

      return null;
   }

   public override Node view()
   {
      List<ListEntry> entries = samples.Select(s => new ListEntry(s.id, s.name)
      {
         detail = s.description, tip = s.folder,
      }).ToList();
      return new Column(
         new Row(new EntryList(entries, sample?.id, choose) { key = "samples", width = LIST_WIDTH },
                 new Scroll(new Column(describe().ToArray())) { weight = 1 })
         {
            height = LIST_HEIGHT,
         },
         new Row(new TextField("Folder", folder, text => change(() => folder = text))
                 {
                    weight = 1, live = true,
                    placeholder = "the new game's folder (new or empty), e.g. in your home folder",
                 },
                 new Button("Browse...", () => attempt(browse)) { tip = "Pick the new game's folder" }),
         new TextField("Name", name, text => change(() => name = text))
         {
            live = true, placeholder = "default: the folder's name",
         },
         message.Length > 0 ? new Label(message, TextStyle.Error) { key = "message" } : null);
   }

   private void choose(string sample_id)
   {
      sample = samples.First(s => s.id == sample_id);
      refresh();
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   private List<Node?> describe()
   {
      if (sample is null)
      {
         return [new Label("No sample projects found in the engine.")];
      }

      string copied = string.Join(", ", sample.shared.Select(share => share.to));
      return
      [
         new Label(sample.name, TextStyle.Heading),
         new Label($"{sample.id}, version {sample.version}", TextStyle.Muted),
         new Label(sample.description) { selectable = true },
         new Label("The copy is a game of your own in the folder below: the sample's files, its own copy of the " +
                   "engine data it uses (data/starter) and a build-safe name. Build it with ./build gba-release " +
                   "--game FOLDER."),
         copied.Length > 0 ? new Label($"engine data copied along: {copied}") : null,
      ];
   }

   private async Task browse()
   {
      folder = await host.open_folder("Folder for the copy") ?? folder;
   }

   private string make()
   {
      GameSample chosen = sample ?? throw new DocumentError("no sample is chosen");
      string target = folder.Trim();
      return target.Length > 0
         ? GameSamples.copy(chosen, target, name.Trim() is { Length: > 0 } given ? given : null)
         : throw new DocumentError("name the new game's folder");
   }
}
