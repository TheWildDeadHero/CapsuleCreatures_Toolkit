using Jade.Core.Battles.Content;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Pages.Battles.Logic;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class BattlePageTests : IDisposable
{
   private readonly TestBattle battle = new();

   public void Dispose() => battle.Dispose();

   [Fact]
   public void every_panel_shows_new_battle_data()
   {
      foreach (PagePanel panel in battle.page.panels)
      {
         battle.page.show_panel(panel.id);
         Assert.NotEmpty(battle.page.view().describe());
         Assert.DoesNotContain(panel.view().all().OfType<Label>(),
                               one => one.style == TextStyle.Error
                                  && one.text.StartsWith("compile", StringComparison.Ordinal));
      }

      Assert.Null(battle.page.problem);
   }

   [Fact]
   public void pages_without_battle_data_show_nothing()
   {
      BattlePage page = new();
      Assert.All(page.panels, panel => Assert.Contains(
         "No battle data", panel.view().describe(),
         StringComparison.Ordinal));
      Assert.Contains("no battle data", page.view().describe(), StringComparison.Ordinal);
   }

   [Fact]
   public void a_chart_of_an_older_version_is_migrated()
   {
      battle.project.edit("Old chart", () => battle.project.data_of("chart")["chart"] = new Json.JsonObject
      {
         ["Fire"] = new Json.JsonObject { ["Water"] = 0.5, ["Fire"] = 1L },
      });
      battle.page.view().press("Migrate stages and chart");
      Json.JsonObject chart = battle.project.data_of("chart").child("chart")!;
      Assert.Equal("half", chart.child("matchups")!.child("Fire")!["Water"]);
      Assert.DoesNotContain("Migrate stages and chart", battle.page.view().describe(), StringComparison.Ordinal);
   }

   [Fact]
   public void changes_are_undone_and_saved()
   {
      string before = File.ReadAllText(battle.path("battle.json"));
      Assert.True(battle.page.dirty);
      battle.page.undo();
      Assert.Empty(battle.project.names("species"));
      battle.page.redo();
      Assert.Equal(["Sprig"], battle.project.names("species"));
      battle.page.save();
      Assert.False(battle.page.dirty);
      Assert.NotEqual(before, File.ReadAllText(battle.path("battle.json")));
   }

   [Fact]
   public void a_pipeline_step_is_added_changed_and_removed()
   {
      PipelinesPanel panel = battle.panel<PipelinesPanel>();
      panel.view().find<Choice>("pipeline").select(0);
      int count = panel.view().find<Table>("steps").rows.Count;
      panel.view().press("Add let");
      Assert.Equal(count + 1, panel.view().find<Table>("steps").rows.Count);
      string shown = panel.view().find<TextField>("Expression").value;
      panel.view().find<TextField>("Expression").commit("missing + 1");
      Assert.Contains("missing", battle.page.problem ?? panel.view().describe(), StringComparison.Ordinal);
      battle.page.undo();
      Assert.NotEqual("missing + 1", shown);
      panel.view().press("Remove");
      Assert.Equal(count, panel.view().find<Table>("steps").rows.Count);
      Assert.Null(battle.page.problem);
   }

   [Fact]
   public void formula_changes_are_undone_and_mark_the_ruleset()
   {
      const int EXPRESSION = 1;
      FormulasPanel panel = battle.panel<FormulasPanel>();
      Document ruleset = battle.project.ruleset;
      string before = JsonText.format_flat(ruleset.data);
      battle.page.show_panel(panel.id);
      Assert.False(ruleset.dirty);

      panel.view().find<Table>("formulas").commit!(0, EXPRESSION, "1 + 1");
      Assert.Equal("1 + 1", panel.view().find<Table>("formulas").rows[0][EXPRESSION].text);
      Assert.True(ruleset.dirty);
      battle.page.undo();
      Assert.Equal(before, JsonText.format_flat(ruleset.data));

      battle.host.answer("extra");
      battle.host.answer("level");
      panel.view().press("Add named formula...");
      Assert.Contains("extra", JsonText.format_flat(ruleset.data));
      battle.page.undo();
      Assert.Equal(before, JsonText.format_flat(ruleset.data));
   }

   [Fact]
   public void an_ai_profile_is_added_and_made_the_default()
   {
      AiPanel panel = battle.panel<AiPanel>();
      battle.host.answer("Careful");
      panel.view().press("New");
      Assert.Contains("Careful", AiEdits.names(battle.project));
      panel.view().press("Default");
      Assert.Equal("Careful", AiEdits.default_name(battle.project));
      Assert.Null(battle.page.problem);
   }
}
