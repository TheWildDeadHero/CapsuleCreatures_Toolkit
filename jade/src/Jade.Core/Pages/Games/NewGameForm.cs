using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Games;

/// <summary>Makes a new game, or only battle data in a folder, from a template.</summary>
internal sealed class NewGameForm : Panel
{
   private const string FIRST_CHOICE = "starter";
   private const string BATTLE_FILE = "battle.json";
   private const double LIST_WIDTH = 260;
   private const double LIST_HEIGHT = 220;

   private readonly bool is_game;
   private readonly List<GameTemplate> templates;
   private readonly HashSet<string> dropped_parts = [];
   private GameTemplate? template;
   private string folder = "";
   private string name = "";
   private string message;

   /// <summary>Creates the form.</summary>
   /// <param name="is_game">Whether it makes a game; else battle data.</param>
   /// <param name="of_plugins">The templates of the open game's plugins.</param>
   public NewGameForm(bool is_game, IReadOnlyList<PluginTemplate>? of_plugins = null)
   {
      this.is_game = is_game;
      (templates, List<string> problems) = GameTemplates.discover(of_plugins);
      template = templates.FirstOrDefault(t => t.id == FIRST_CHOICE) ?? templates.FirstOrDefault();
      message = string.Join('\n', problems);
   }

   public override string id => "new_game";

   public override string title => is_game ? "New game" : "New battle data";

   /// <summary>Asks for a template and a folder until something is made.</summary>
   /// <returns>The project manifest, or the battle manifest of battle data; null when cancelled.</returns>
   public async Task<string?> ask(IPanelHost window)
   {
      while (await window.show_form(title, this, "Create", () => template is not null))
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
      List<ListEntry> entries = templates.Select(t => new ListEntry(t.id, t.label)
      {
         tip = t.origin == TemplateOrigin.BuiltIn ? null : t.folder,
      }).ToList();
      return new Column(
         new Row(new EntryList(entries, template?.id, choose) { key = "templates", width = LIST_WIDTH },
                 new Scroll(new Column(describe().ToArray())) { weight = 1 })
         {
            height = LIST_HEIGHT,
         },
         parts(),
         new Row(new TextField("Folder", folder, text => change(() => folder = text))
                 {
                    weight = 1, live = true,
                    placeholder = is_game ? "the new game's folder (new or empty)"
                       : "the folder the battle data goes in",
                 },
                 new Button("Browse...", () => attempt(browse)) { tip = "Pick the folder" }),
         is_game
            ? new TextField("Name", name, text => change(() => name = text))
            {
               live = true, placeholder = "default: the folder's name",
            }
            : null,
         message.Length > 0 ? new Label(message, TextStyle.Error) { key = "message" } : null);
   }

   private void choose(string template_id)
   {
      template = templates.First(t => t.id == template_id);
      refresh();
   }

   private void change(Action set)
   {
      set();
      refresh();
   }

   private List<Node> describe()
   {
      if (template is null)
      {
         return [new Label("No templates found.")];
      }

      return
      [
         new Label(template.name, TextStyle.Heading),
         new Label($"{template.origin_text}, version {template.version}", TextStyle.Muted),
         new Label(template.description) { selectable = true },
         .. template.parts.Select(part => new Label($"{part.Key}: {string.Join(", ", part.Value)}")
         {
            selectable = true,
         }),
      ];
   }

   /// <summary>The parts copied. A game gets every part.</summary>
   private Row parts()
   {
      return new Row(
      [
         new Label("Parts"),
         .. GameTemplate.PARTS.Select(part => new Check($"{char.ToUpperInvariant(part[0])}{part[1..]}",
                                                        is_game || !dropped_parts.Contains(part), on => change(() =>
         {
            _ = on ? dropped_parts.Remove(part) : dropped_parts.Add(part);
         }))
         {
            enabled = !is_game && template?.parts.ContainsKey(part) == true,
         }),
      ]);
   }

   private async Task browse()
   {
      string question = is_game ? "Folder for the new game" : "Folder for the new battle data";
      folder = await host.open_folder(question) ?? folder;
   }

   private string make()
   {
      GameTemplate chosen = template ?? throw new DocumentError("no template is chosen");
      string target = folder.Trim();

      if (target.Length == 0)
      {
         throw new DocumentError("name the folder");
      }

      if (is_game)
      {
         return NewGame.create(target, chosen, name.Trim() is { Length: > 0 } given ? given : null);
      }

      List<string> wanted = chosen.parts.Keys.Where(part => !dropped_parts.Contains(part)).ToList();

      if (wanted.Count == 0)
      {
         throw new DocumentError("tick at least one part");
      }

      List<string> written = GameTemplates.apply(chosen, target, wanted);
      string present = Path.Combine(target, BATTLE_FILE);
      return GameTemplates.game_manifests(written).GetValueOrDefault("battle") ??
             (File.Exists(present) ? present : throw new DocumentError(
                $"copied {written.Count} file(s), but the folder has no {BATTLE_FILE} yet: copy the content part " +
                "too to open it"));
   }
}
