using Jade.Core.Battles.Logic;
using Jade.Core.Pages.Battles.Logic;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class BattleEffectsTests : IDisposable
{
   private readonly TestBattle battle = new();
   private readonly EffectsPanel panel;

   public BattleEffectsTests() => panel = battle.panel<EffectsPanel>();

   public void Dispose() => battle.Dispose();

   private Node view => panel.view();

   private string text => LogicOwners.text_of(battle.project, "move:Hit");

   private void start()
   {
      Assert.True(panel.pick("move:Hit"));
      view.press("Add logic");
      view.find<Choice>("hook").select(view.find<Choice>("hook").options.ToList().IndexOf("hit"));
      view.press("Add handler");
   }

   private void insert(string id)
   {
      view.find<EntryList>("palette").select(id);
      view.press("insert statement");
   }

   [Fact]
   public void logic_is_added_and_changed_as_blocks()
   {
      start();
      insert("Control/if");
      insert("Actions/damage");
      Assert.Equal("move \"Hit\" {\n   hit {\n      if holder.alive {}\n      damage;\n   }\n}", text);
      view.press("statement Up");
      view.find<EntryList>("statements").drop_into!("handlers/0/body/0", "handlers/0/body/1");
      Assert.Equal("move \"Hit\" {\n   hit {\n      if holder.alive {\n         damage;\n      }\n   }\n}", text);
      Assert.Equal("handlers/0/body/0/then/0", panel.picked!.text);
      view.press("statement Delete");
      Assert.Equal("The logic checks.", view.find<Label>("logic state").text);
   }

   [Fact]
   public void an_expression_that_is_none_stays_in_its_field()
   {
      start();
      insert("Control/if");
      view.find<TextField>("value cond").commit("holder.alive and");
      Assert.NotNull(view.find<TextField>("value cond").problem);
      Assert.Contains("if holder.alive {}", text, StringComparison.Ordinal);
      view.find<TextField>("value cond").commit("target.hp > 3");
      Assert.Null(view.find<TextField>("value cond").problem);
      Assert.Contains("if target.hp > 3 {}", text, StringComparison.Ordinal);
      view.press("Replace by read");
      Assert.Contains("if holder.hp {}", text, StringComparison.Ordinal);
   }

   [Fact]
   public void text_that_does_not_parse_keeps_the_blocks()
   {
      start();
      insert("Actions/damage");
      view.all().OfType<Tabs>().First().select("text");
      CodeField code = view.all().OfType<CodeField>().First();
      code.commit(code.text.Replace("damage;", "damage", StringComparison.Ordinal));
      Assert.Contains(view.all().OfType<Label>(), one => one.text.StartsWith("Does not parse",
                                                                             StringComparison.Ordinal));
      view.all().OfType<Tabs>().First().select("blocks");
      Assert.False(view.find<Button>("Add handler").enabled);
      Assert.Contains("damage", view.find<EntryList>("statements").entries[0].entries[0].text,
                      StringComparison.Ordinal);
      panel.undo_document!.undo();
      Assert.True(view.find<Button>("Add handler").enabled);
   }

   [Fact]
   public void logic_goes_to_another_entry_and_away()
   {
      start();
      battle.host.answer(0);
      view.press("Give to...");
      Assert.Equal(["move:Glare"], LogicOwners.all(battle.project).Select(one => one.id));
      Assert.Equal("move:Glare", panel.owner_id);
      view.press("Remove logic");
      Assert.Empty(LogicOwners.all(battle.project));
   }
}
