using Jade.Core.Battles;
using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Projects;

namespace Jade.Core.Pages.Battles.Structure;

/// <summary>Which code page the battle's texts are encoded with.</summary>
internal sealed class CodePagePanel(BattlePage page) : BattlePanel(page)
{
   private const int SHOWN = 40;

   /// <inheritdoc/>
   public override string id => "text";

   /// <inheritdoc/>
   public override string title => "Text";

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      string? project = GameProject.find(battle.battle.path);
      return new Scroll(Fields.column([
         Fields.note("Every text of the game is encoded with its code page: one 8-bit code per character of its " +
                     "language. The page belongs to the project; it is edited in the project's Code page panel."),
         .. project is null
            ? [new Label("This battle data is not inside a game (no reference/project.json in its folder or above " +
                         "it): its texts use the engine's default code page.")] : state(project),
         Fields.row(new Button("Open the code page", () => page.studio?.show_code_page())
                    { enabled = project is not null && page.studio is not null },
                    new Button("Check again", refresh))]));
   }

   private IEnumerable<Node?> state(string path)
   {
      List<Node?> lines = [];

      try
      {
         Document project = ProjectManifest.open(path);
         string? language = GameTexts.language(project);
         string file = GameTexts.page_path(project) is string own ? Path.GetFileName(own) : "the engine's default page";
         string name = project.data.text("name") ?? Path.GetFileName(ProjectManifest.game_folder(project));
         lines.Add(new Label($"Game: {name}. Language: {language ?? "none named (ASCII)"}. Code page: {file}.")
                   { selectable = true });

         ICollection<string> missing = TextUses.missing(project, GameTexts.page(project)).Keys;
         lines.Add(missing.Count == 0 ? Fields.note("Every character the game's saved texts use has a code.")
            : new Label($"{missing.Count} character(s) the game's saved texts use have no code: " +
                        string.Join(" ", missing.Take(SHOWN)) + (missing.Count > SHOWN ? " ..." : ""),
                        TextStyle.Error)
            { selectable = true });
      }
      catch (DocumentError error)
      {
         lines.Add(new Label($"The project's code page cannot be read: {error.Message}", TextStyle.Error));
      }

      return lines;
   }
}
