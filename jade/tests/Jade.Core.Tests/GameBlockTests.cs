using Jade.Core.Documents;
using Jade.Core.Panels;
using Jade.Core.Saves;
using Xunit;

namespace Jade.Core.Tests;

public sealed class GameBlockTests : IDisposable
{
   private readonly string folder = Directory.CreateTempSubdirectory("jade-block-").FullName;
   private readonly Document save;
   private readonly GameBlockForm form;
   private readonly SilentHost host = new();
   private string said = "";

   public GameBlockTests()
   {
      string path = Path.Combine(folder, "save.json");
      File.WriteAllText(path, """{"schema": "capsule.testsave/1"}""");
      save = Document.open(path, "capsule.testsave/1");
      form = new GameBlockForm(() => save) { host = host };
      form.status += text => said = text;
   }

   private string info => form.view().find<Label>("game_info").text;

   public void Dispose() => Directory.Delete(folder, true);

   [Fact]
   public void the_form_writes_and_removes_a_block()
   {
      Assert.Equal("(no game block: the image has no Game section)", info);
      form.view().find<NumberField>("Version").commit(2);
      form.view().find<NumberField>("Size").commit(20);
      form.view().find<TextField>("hex").commit("01 0");
      form.view().press("Apply");
      Assert.Equal("the bytes are hex digits, two per byte", said);
      form.view().find<TextField>("hex").commit("01 02");
      form.view().press("Apply");
      Assert.Equal("game block: version 2, 20 bytes (2 up to the last non-zero byte)", info);
      Assert.Equal("0102", GameBlock.settings(save)!.text("bytes"));
      Assert.Equal(2, form.view().find<TextField>("hex").value.Split('\n').Length);
      form.view().press("Remove");
      Assert.Null(GameBlock.settings(save));
      save.undo();
      Assert.StartsWith("game block: version 2", info);
   }

   [Fact]
   public void a_very_large_block_shows_only_what_is_stated()
   {
      const long SIZE = int.MaxValue;
      long before = GC.GetAllocatedBytesForCurrentThread();
      save.edit("Game block", () => GameBlock.set(save, 1, SIZE, [1, 2]));
      Assert.Equal($"game block: version 1, {SIZE} bytes (2 up to the last non-zero byte)", info);
      Assert.Equal("01 02", form.view().find<TextField>("hex").value);
      Assert.Empty(GameBlock.check(save));
      Assert.InRange(GC.GetAllocatedBytesForCurrentThread() - before, 0, SIZE / 1000);
      Assert.Throws<DocumentError>(() => GameBlock.bytes(save));
   }

   [Fact]
   public void a_block_is_taken_from_the_newest_image_of_a_save_file()
   {
      SaveImage older = new(1, new Dictionary<string, byte[]> { ["bag"] = [1, 2, 3] });
      save.edit("Game block", () => GameBlock.set(save, 7, 4, [9]));
      byte[] newer = GameBlock.with_block((older with { sequence = 2 }).bytes(), save);
      string file = Path.Combine(folder, "game.sav");
      File.WriteAllBytes(file, [.. older.bytes(), 0, .. newer]);
      form.view().press("Remove");
      host.answer(file);
      form.view().press("From a save file...");
      Assert.Equal("game block: version 7, 4 bytes (1 up to the last non-zero byte)", info);
      File.WriteAllBytes(file, older.bytes());
      host.answer(file);
      form.view().press("From a save file...");
      Assert.Equal("game.sav's newest copy has no Game section", said);
   }
}
