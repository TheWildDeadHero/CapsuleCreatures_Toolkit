using Jade.Core.Battles;
using Jade.Core.Battles.Structure;
using Jade.Core.Battles.TestSaves;
using Jade.Core.Documents;
using Jade.Core.Pages.Battles.Content;
using Jade.Core.Assets.Extensions.Editors;
using Jade.Core.Panels;
using Jade.Core.Saves;
using Xunit;

namespace Jade.Core.Tests;

public sealed class BattleSaveTests : IDisposable
{
   private readonly TestBattle battle = new();

   public void Dispose() => battle.Dispose();

   [Fact]
   public void a_new_save_is_filled_and_exported()
   {
      battle.project.edit("Boxes", () => Storage.enable(battle.project, 2, 3));
      TestSavePanel panel = battle.panel<TestSavePanel>();
      battle.host.answer("run");
      panel.view().press("New...");
      Assert.Equal(battle.path("testsaves/run.json"), panel.save?.path);
      panel.view().press("Box");
      panel.view().press("Box");
      Assert.Equal([0L, 1L], SaveBoxes.of(panel.save!).Select(one => one["slot"]));
      panel.view().press("Unbox");
      Assert.Single(SaveBoxes.of(TestSaveFiles.open(panel.save!.path)));

      string image = battle.path("run.sav");
      battle.host.answer(image);
      panel.view().press("Export...");
      Assert.Contains("boxes", SaveImage.read(File.ReadAllBytes(image))!.sections.Keys);
   }

   [Fact]
   public void the_games_own_block_is_written_with_the_save()
   {
      TestSavePanel panel = battle.panel<TestSavePanel>();
      battle.host.answer("block");
      panel.view().press("New...");
      panel.view().find<NumberField>("Size").commit(2);
      panel.view().find<TextField>("hex").commit("0a 0b");
      panel.view().press("Apply");
      Document written = TestSaveFiles.open(panel.save!.path);
      Assert.NotNull(GameBlock.settings(panel.save!));
      Assert.NotNull(GameBlock.settings(written));
   }

   [Fact]
   public void a_save_that_does_not_fit_is_told()
   {
      Document save = TestSaveFiles.create(battle.project, "odd");
      Assert.Throws<DocumentError>(() => SaveBoxes.put(save, battle.project, "Nobody", 5));
      Assert.Throws<DocumentError>(() => TestSaveFiles.create(battle.project, "odd"));
      Assert.Throws<DocumentError>(() => TestSaveFiles.create(battle.project, "a/b"));
   }

   [Fact]
   public void commands_are_listed_by_table_and_kind()
   {
      string manifest = battle.path("ops.json");
      File.WriteAllText(manifest, """
         {
           "schema": "capsule.vm-ext/1", "vm": "battle", "name": "ops",
           "ops": [
             {"id": 1, "name": "wait", "kind": "alias", "operands": ["u8"], "expands": [{"op": "hold", "args": {}}]},
             {"id": 2, "name": "glow", "kind": "native", "symbol": "cmd_glow", "reason": "stand-in: no light yet"}
           ]
         }
         """);
      VmExtPanel panel = new VmExtPanel();
      Assert.True(panel.load([manifest], [], null));
      Assert.Equal(2, panel.view().find<Table>("ops").rows.Count);
      panel.view().find<Choice>("kind").select(1);
      Assert.Equal("glow", panel.view().find<Table>("ops").rows.Single()[2].text);
      Assert.Contains("stand-in", panel.view().find<Label>("op").text, StringComparison.Ordinal);
      Assert.False(panel.load([battle.path("battle.json")], [], null));
   }
}
