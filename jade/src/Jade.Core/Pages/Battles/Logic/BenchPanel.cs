using Jade.Core.Battles;
using Jade.Core.Battles.Bench;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Panels;

namespace Jade.Core.Pages.Battles.Logic;

/// <summary>Trials of the battle: scenarios, and what the engine's bench does with them.</summary>
internal sealed class BenchPanel : BattlePanel
{
   private const double LIST_WIDTH = 190;

   private readonly BenchFormPart form;
   private readonly BenchRunPart run;
   private string? picked;
   private BattleProject? shown_project;
   private string? problem;

   /// <summary>Makes the panel.</summary>
   public BenchPanel(BattlePage page) : base(page)
   {
      form = new BenchFormPart(this);
      run = new BenchRunPart(this);
   }

   /// <inheritdoc/>
   public override string id => "bench";

   /// <inheritdoc/>
   public override string title => "Bench";

   /// <summary>The runs of the scenarios.</summary>
   public BenchRunPart runs => run;

   /// <summary>The picked scenario, or null.</summary>
   public Document? scenario
   {
      get
      {
         problem = null;

         if (page.project is not BattleProject battle || path_of(battle) is not string path)
         {
            return null;
         }

         try
         {
            return ScenarioFiles.open(battle, path);
         }
         catch (Exception error) when (error is DocumentError or IOException or System.Text.Json.JsonException)
         {
            problem = $"{Path.GetFileName(path)}: {error.Message}";
            return null;
         }
      }
   }

   /// <inheritdoc/>
   protected override Document document => scenario ?? project.battle;

   /// <inheritdoc/>
   public override void documents_changed()
   {
      run.follow_saves();
      base.documents_changed();
   }

   /// <summary>Changes the picked scenario in one step to undo; a refusal is shown.</summary>
   /// <returns>Whether it went through.</returns>
   public bool change(string label, Action<JsonObject> change)
   {
      return scenario is Document found && attempt(() => found.edit(label, () => change(found.data)));
   }

   /// <summary>Picks a scenario by its file.</summary>
   public void pick(string path)
   {
      picked = PathText.real(path);
      form.forget();

      if (scenario is Document found)
      {
         run.generator = ScenarioWords.generator(found.data);
      }

      refresh();
   }

   /// <summary>Shows a line in the status bar once the panel is shown again.</summary>
   public void done(string message)
   {
      refresh();
      say(message);
   }

   /// <inheritdoc/>
   protected override Node build(BattleProject battle)
   {
      if (shown_project != battle)
      {
         shown_project = battle;
         run.forget();
         form.forget();
         picked = null;
      }

      Document? now = scenario;
      return new Column(
         run.banner(),
         new Split(true, list_node(battle, now),
                   now is null ? new Label(problem ?? "There is no scenario yet.", problem is null ? TextStyle.Normal
                                              : TextStyle.Error) { weight = 1 }
                      : new Scroll(form.node(battle, now.data)) { weight = 1, key = "form" },
                   run.node(battle, now) with { weight = 1 }) { weight = 1 });
   }

   private string? path_of(BattleProject battle)
   {
      List<string> all = paths(battle);
      return picked is not null && all.Contains(picked) ? picked : picked = all.FirstOrDefault();
   }

   private static List<string> paths(BattleProject battle)
   {
      return ScenarioFiles.all(battle).Select(PathText.real).Concat(battle.scenarios.Keys.Where(File.Exists)).Distinct()
                          .ToList();
   }

   private Column list_node(BattleProject battle, Document? now)
   {
      return new Column(
         new Label("Scenarios (bench/)", TextStyle.Heading),
         new EntryList(paths(battle).Select(path => new ListEntry(path, ScenarioFiles.relative(battle, path) +
            (battle.scenarios.GetValueOrDefault(path)?.dirty == true ? " *" : ""))).ToList(), picked, pick)
         { key = "scenarios", weight = 1 },
         Fields.row(
            new Button("New...", () => ask_name("New scenario", "", make, "Name (bench/NAME.json):"))
            { tip = "A scenario from the battle data's parties" },
            new Button("Reload", refresh) { tip = "Read the bench folder again" },
            new Button("Save scenario", save) { enabled = now?.dirty == true, tip = "Write the scenario's file" },
            !ScenarioFiles.has_old_keys(battle) ? null : new Button("Migrate scenarios", migrate)
            {
               tip = "Rename the retired poke keys (status_turns -> status_counter, escalation -> status_aux) in " +
                     "every scenario; Save all writes them",
            })) { width = LIST_WIDTH };
   }

   private void make(string name)
   {
      attempt(() => pick(ScenarioEdits.create(project, name).path));
   }

   private void save()
   {
      if (scenario is Document found && attempt(() => found.save()))
      {
         done($"Saved {Path.GetFileName(found.path)}");
      }
   }

   private void migrate()
   {
      int count = 0;

      if (attempt(() => count = ScenarioFiles.migrate(project).Count))
      {
         done($"Migrated {count} poke key(s); Save all writes them");
      }
   }
}
