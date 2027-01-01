using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Documents;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles;

/// <summary>A page of the battle's navigator.</summary>
/// <param name="page">The page it is on.</param>
internal abstract class BattlePanel(BattlePage page) : PagePanel
{
   private Document? last_changed;

   /// <summary>The page it is on.</summary>
   public BattlePage page { get; } = page;

   /// <summary>The open battle.</summary>
   public BattleProject project => page.project ?? throw new DocumentError("no battle data is open");

   /// <summary>The file it edits.</summary>
   protected virtual Document document => project.structure;

   /// <summary>The panel's name in the navigator; with the game's own words where it has some.</summary>
   public virtual string shown_title => title;

   /// <summary>The file it edits, or null while nothing is open.</summary>
   public Document? edited => page.project is null ? null : document;

   /// <inheritdoc/>
   public override Document? undo_document
   {
      get => page.project is null ? null : last_changed is Document other && other.undo_label is not null &&
                                           project.edited_documents.Contains(other) ? other : document;
   }

   /// <inheritdoc/>
   public override Node view()
   {
      if (page.project is not BattleProject battle)
      {
         return new Label("No battle data is open.");
      }

      try
      {
         return build(battle);
      }
      catch (Exception error) when (error is DocumentError or Compilers.ManifestError)
      {
         return new Label(error.Message, TextStyle.Error) { selectable = true };
      }
   }

   /// <summary>What the panel shows of the battle.</summary>
   protected abstract Node build(BattleProject battle);

   /// <summary>Changes the battle in one step to undo; a refusal is shown.</summary>
   /// <returns>Whether it went through.</returns>
   public bool edit(string label, Action change)
   {
      BattleProject battle = project;
      List<(Document document, int revision)> before = revisions(battle);
      bool is_done = attempt(() => battle.edit(label, change));

      if (is_done)
      {
         List<Document> changed = revisions(battle).Except(before).Select(one => one.document).ToList();
         last_changed = changed.Contains(document) ? null : changed.FirstOrDefault();
      }

      return is_done;
   }

   /// <summary>Changes the ruleset in one step to undo.</summary>
   protected bool edit_rules(string label, Action change)
   {
      return edit(label, () => project.ruleset.edit(label, change));
   }

   /// <summary>What the game calls a concept.</summary>
   protected string word(string concept, bool many = false) => Terms.word(project, concept, many);

   /// <summary>Asks for a name and does something with it.</summary>
   public void ask_name(string label, string start, Action<string> then, string question = "Name:")
   {
      attempt(async () =>
      {
         if (await host.ask_text(label, question, start) is string name && name.Trim().Length > 0
             && name.Trim() != start)
         {
            then(name.Trim());
         }
      });
   }

   /// <summary>Asks for one of some choices and does something with it.</summary>
   public void ask_one(string label, string question, IReadOnlyList<string> choices, Action<string> then)
   {
      attempt(async () =>
      {
         if (choices.Count == 0)
         {
            say($"{label}: nothing to choose from");
         }
         else if (await host.ask_choice(label, question, choices) is int index)
         {
            then(choices[index]);
         }
      });
   }

   /// <summary>Runs something that asks first; a refusal is shown.</summary>
   public void start(Func<Task> work) => attempt(work);

   /// <summary>Shows a line in the status bar.</summary>
   public void report(string message) => say(message);

   private static List<(Document document, int revision)> revisions(BattleProject battle)
   {
      return battle.edited_documents.Select(one => (one, one.revision)).ToList();
   }
}

/// <summary>A panel on the battle's content.</summary>
/// <param name="page">The page it is on.</param>
internal abstract class ContentPanel(BattlePage page) : BattlePanel(page)
{
   /// <inheritdoc/>
   protected override Document document => project.battle;
}
