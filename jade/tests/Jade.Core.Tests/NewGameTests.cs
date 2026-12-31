using Jade.Core.Documents;
using Jade.Core.Games;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class NewGameTests : IDisposable
{
   private readonly string folder = Directory.CreateTempSubdirectory("jade-games-").FullName;
   private readonly SilentHost host = new();
   private readonly Studio studio;
   private readonly List<string> said = [];

   public NewGameTests()
   {
      studio = new Studio(new UserSettings(path("settings/studio.json"))) { host = host };
      studio.status += said.Add;
   }

   public void Dispose() => Directory.Delete(folder, true);

   private WorldPage world_page => (WorldPage)studio.page_of("world");

   private string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   private Action click(string label)
   {
      return studio.menus.SelectMany(menu => menu.entries).First(entry => entry.label == label).click!;
   }

   private void write(string file, string text)
   {
      Directory.CreateDirectory(Path.GetDirectoryName(path(file))!);
      File.WriteAllText(path(file), text);
   }

   private void fill_new_game(Panel form)
   {
      form.view().find<EntryList>("templates").select("blank");
      form.view().find<TextField>("Folder").commit(path("My game"));
      form.view().find<TextField>("Name").commit("7 Days");
   }

   private void start_game(string manifest)
   {
      write("game/reference/project.json", manifest);
      Assert.True(studio.open(path("game/reference/project.json")).Result);
   }

   [Fact]
   public void a_new_game_opens_on_a_start_map_that_compiles()
   {
      host.answer((Action<Panel>)fill_new_game);
      click("New game...")();
      Assert.Equal("start", world_page.session!.map_name);
      Assert.Null(world_page.session.world.compiled_map("start").error);
      Assert.StartsWith("game_7_Days - World", studio.title);
      Assert.Contains("starts on the map start", said[^1]);
      Assert.False(studio.dirty);
      Assert.True(File.Exists(path("My game/src/game.cpp")));
   }

   [Fact]
   public void a_folder_in_use_is_refused_in_the_form()
   {
      write("My game/x", "");
      string? message = null;
      host.answer((Action<Panel>)fill_new_game);
      host.answer((Action<Panel>)(form =>
      {
         message = form.view().find<Label>("message").text;
         form.view().find<TextField>("Folder").commit(path("other"));
      }));
      click("New game...")();
      Assert.Contains("is not an empty folder", message);
      Assert.True(File.Exists(path("other/reference/project.json")));
   }

   [Fact]
   public void a_game_without_a_world_gets_one()
   {
      start_game("""{"schema": "capsule.project/1", "name": "g"}""");
      studio.show_page("world");
      studio.view().find<Button>("Create a new world").click();
      Assert.NotNull(world_page.session);
      Assert.Equal("data/world.json", JsonText.load(path("game/reference/project.json")).text("maps"));
      Assert.Contains("new empty world data/world.json", said[^1]);
   }

   [Fact]
   public void another_world_of_the_game_is_named_after_a_question()
   {
      const string WORLD = """{"schema": "capsule.world/1", "id": "w", "maps": {}}""";
      write("game/a.json", WORLD);
      write("game/b.json", WORLD);
      start_game("""{"schema": "capsule.project/1", "maps": "a.json"}""");
      host.answer(GameWorlds.sandbox is null ? 0 : 1).answer(path("game/b.json")).answer(true);
      click("Add world to game...")();
      Assert.Contains(host.asked, asked => asked.EndsWith("The game names a.json now. Use b.json instead?"));
      Assert.Equal(path("game/b.json"), world_page.file);
   }

   [Fact]
   public void a_world_outside_the_game_is_imported()
   {
      write("out/world.json", """{"schema": "capsule.world/1", "id": "w", "maps": {"m": "m.json", "n": "n.json"}}""");
      write("out/m.json", """{"schema": "capsule.map/2", "id": "m", "width": 1, "height": 1}""");
      write("out/n.json", """{"schema": "capsule.map/2", "id": "n", "width": 1, "height": 1}""");
      start_game("""{"schema": "capsule.project/1", "name": "g"}""");
      host.answer(GameWorlds.sandbox is null ? 0 : 1).answer(path("out/world.json")).answer((Action<Panel>)(form =>
      {
         EntryList maps = form.view().find<EntryList>("Maps");
         Assert.All(maps.entries, entry => Assert.True(entry.ticked));
         maps.tick!("n", false);
         Assert.Contains("map m: imported", form.view().find<Label>("preview").text);
      }));
      click("Add world to game...")();
      Assert.Equal(path("game/data/world.json"), world_page.file);
      Assert.Equal(["m"], world_page.session!.world.map_names);
      Assert.EndsWith("maps: data/world.json", host.asked[^1]);
      Assert.False(studio.dirty);
   }

   [Fact]
   public void any_json_file_can_be_looked_at()
   {
      write("data.json", """{"schema": "x/1", "list": [5, {"a": "b"}]}""");
      start_game("""{"schema": "capsule.project/1"}""");
      host.answer(path("data.json"));
      click("Open data file (read-only)...")();
      EntryList shown() => studio.view().find<EntryList>("values");
      Assert.Equal(["schema", "▸ list"], shown().entries.Select(entry => entry.text));
      shown().select(shown().entries[1].id);
      Assert.Equal(["5", "{1 keys}"], shown().entries[1].entries.Select(entry => entry.detail));
      studio.view().find<Button>("Close").click();
      Assert.False(studio.view().shows<EntryList>("values"));
   }

   [Fact]
   public void a_recording_becomes_a_report()
   {
      click("Record performance")();
      ViewTimes.show(studio, _ => { });
      Assert.Single(host.timers)();
      click("Record performance")();
      string report = File.ReadAllText(Assert.Single(Directory.GetFiles(path("settings/profiles"))));
      Assert.Contains("Stalls over 50 ms: ", report);
      Assert.Matches("studio +1 ", report);
      Assert.Empty(host.timers);
   }

   [EngineFact]
   public void a_sample_is_copied_and_opened()
   {
      host.answer((Action<Panel>)(form =>
      {
         form.view().find<EntryList>("samples").select("sandbox_map");
         form.view().find<TextField>("Folder").commit(path("copy"));
      }));
      click("Open a sample...")();
      Assert.NotNull(world_page.session);
      Assert.Contains($"copied Map Sandbox into {path("copy")}", said[^1]);
   }
}
