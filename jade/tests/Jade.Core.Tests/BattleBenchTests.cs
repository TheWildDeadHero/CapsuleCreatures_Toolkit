using Jade.Core.Battles;
using Jade.Core.Battles.Bench;
using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages.Battles.Logic;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class BattleBenchTests : IDisposable
{
   private const string OUTPUT = """
      {"t": "bench", "manifest": "battle.json", "rng": "default", "scenario": "duel"}
      {"t": "rng", "n": 1, "value": 7, "phase": "hit"}
      {"t": "vm", "op": "damage", "owner": "move Hit", "hook": "hit", "pc": 2, "file": "battle.effects", "line": 2}
      {"t": "line", "text": "Sprig used Hit!"}
      """;

   private readonly TestBattle battle = new();
   private readonly BenchPanel panel;

   public BattleBenchTests()
   {
      panel = battle.panel<BenchPanel>();
      panel.runs.look_for_tools = () => [];
      panel.runs.work = (_, job) => new BenchRun(0, OUTPUT, "", job.generator);
   }

   public void Dispose() => battle.Dispose();

   private Node view => panel.view();

   private JsonObject scenario => panel.scenario!.data;

   private void start()
   {
      battle.host.answer("duel");
      view.press("New...");
   }

   [Fact]
   public void a_new_scenario_checks()
   {
      start();
      Assert.True(File.Exists(battle.path("bench/duel.json")));
      Assert.False(view.shows<Label>("problems"));
      Assert.Equal(2, scenario.array("parties")!.Count);
      Assert.Empty(ScenarioCheck.problems(scenario, battle.project));
   }

   [Fact]
   public void rows_are_changed_as_texts()
   {
      start();
      view.press("Add member");
      view.find<Table>("members").commit!(1, 4, "Hit, -, Glare");
      view.find<Table>("members").commit!(1, 2, "-");
      JsonObject member = scenario.array("parties")!.objects().First().array("members")!.objects().Last();
      Assert.Equal(["Hit", null, "Glare"], member.array("moves")!);
      Assert.Null(member["item"]);
      Assert.True(member.ContainsKey("item"));
      view.find<Table>("members").commit!(1, 1, "many");
      Assert.IsType<long>(scenario.array("parties")!.objects().First().array("members")!.objects().Last()["level"]);
      panel.undo_document!.undo();
      Assert.DoesNotContain("item", scenario.array("parties")!.objects().First().array("members")!
                                          .objects().Last().Keys);
   }

   [Fact]
   public void choices_that_are_none_stay_in_their_field()
   {
      start();
      view.find<TextField>("choices").commit("first\nmove Hit @");
      Assert.Contains("choices line 2", view.find<TextField>("choices").problem, StringComparison.Ordinal);
      Assert.False(scenario.ContainsKey("choices"));
      view.find<TextField>("choices").commit("first\nmove Hit @1 | run");
      Assert.Null(view.find<TextField>("choices").problem);
      Assert.Equal("first\nmove Hit @1 | run", ChoiceTexts.choices(scenario.array("choices")!));
   }

   [Fact]
   public void a_run_is_shown_kept_and_checked()
   {
      start();
      view.press("Run");
      Assert.StartsWith("Ran with the default generator: 1 transcript lines, 1 draws, 1 VM steps",
                        view.find<Label>("progress").text, StringComparison.Ordinal);
      Table events = view.find<Table>("events");
      Assert.Equal(["rng", "vm", "line"], events.rows.Select(row => row[3].text));
      Assert.Equal("1", events.rows[2][2].text);
      view.press("Save as expected");
      Assert.Equal("Sprig used Hit!\n", File.ReadAllText(battle.path("bench/duel.expected.txt")));
      Assert.False(panel.scenario!.dirty);
      Assert.StartsWith("PASS", view.find<Label>("check").text, StringComparison.Ordinal);
      File.WriteAllText(battle.path("bench/duel.expected.txt"), "Sprig fled!\n");
      view.press("Check");
      Assert.Contains("expected: Sprig fled!", view.find<Label>("check").text, StringComparison.Ordinal);
      view.find<Table>("events").activate!(1, 0);
      Assert.Equal("effects", battle.page.panel.id);
   }

   [Fact]
   public void a_failed_run_says_why()
   {
      start();
      panel.runs.work = (_, _) => throw new DocumentError("no compiler");
      view.press("Run");
      Assert.Equal("Failed: no compiler", view.find<Label>("progress").text);
      Assert.True(view.find<Button>("Run").enabled);
   }

   [Fact]
   public void a_rename_is_followed()
   {
      start();
      BattleEntries.rename(battle.project, "species", "Sprig", "Sprout");
      Assert.Equal("Sprout", scenario.array("parties")!.objects().First().array("members")!
                                    .objects().First()["species"]);
   }
}
