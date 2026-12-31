using Jade.Core.Editing;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Worlds;
using Xunit;

namespace Jade.Core.Tests;

public sealed class StudioTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly Studio studio;
   private readonly string project;

   public StudioTests()
   {
      studio = new Studio(new UserSettings(files.path("settings.json"))) { host = host };
      Directory.CreateDirectory(files.path("reference"));
      project = files.path("reference/project.json");
      File.WriteAllText(project, """{"schema": "capsule.project/1", "name": "Test game", "maps": "world.json"}""");
   }

   public void Dispose() => files.Dispose();

   private WorldPage world_page => (WorldPage)studio.page_of("world");

   private void paint()
   {
      world_page.session!.select_stamp(new Stamp("ground/mixed"));
      world_page.session.apply([new Cell(1, 1)]);
   }

   [Fact]
   public async Task a_game_opens_on_its_pages()
   {
      Assert.True(studio.view().shows<Button>("Open project..."));
      Assert.True(await studio.open(project));
      Assert.Equal("Test game - World - CapsuleCreatures Studio", studio.title);
      Assert.Contains(studio.view().all(), node => node is MapEditor);
      Assert.Empty(host.asked);
   }

   [Fact]
   public async Task a_missing_world_is_reported()
   {
      File.Delete(files.path("world.json"));
      Assert.True(await studio.open(project));
      Assert.Contains("does not exist", Assert.Single(host.asked));
      Assert.Null(world_page.file);
   }

   [Fact]
   public async Task a_change_marks_the_page_and_undoes_from_the_menu()
   {
      await studio.open(project);
      paint();
      Assert.True(studio.dirty);
      Assert.Contains(" *", studio.title);
      MenuEntry undo = studio.menus[1].entries[0];
      Assert.True(undo.enabled);
      undo.click!();
      Assert.False(studio.menus[1].entries[0].enabled);
   }

   [Theory]
   [InlineData(null, false, false)]
   [InlineData(false, true, false)]
   [InlineData(true, true, true)]
   public async Task unsaved_changes_are_asked_about(bool? answer, bool is_opened, bool is_written)
   {
      await studio.open(project);
      string before = File.ReadAllText(files.path("field.json"));
      paint();
      host.answer(answer);
      Assert.Equal(is_opened, await studio.open(project));
      Assert.Equal(is_written, before != File.ReadAllText(files.path("field.json")));
      Assert.Equal(!is_opened, studio.dirty);
   }

   [Fact]
   public async Task pages_share_a_files_document()
   {
      await studio.open(project);
      World second = World.open(files.path("world.json"), studio.workspace);
      Assert.Same(world_page.session!.world.map("field"), second.map("field"));
      paint();
      Assert.True(second.dirty);
   }

   [Fact]
   public async Task recent_games_are_remembered()
   {
      await studio.open(project);
      Assert.Equal([project], new UserSettings(files.path("settings.json")).recent_files);
      File.Delete(project);
      Assert.Empty(new UserSettings(files.path("settings.json")).recent_files);
   }

   [Fact]
   public void damaged_settings_start_empty()
   {
      File.WriteAllText(files.path("settings.json"), "{");
      UserSettings settings = new(files.path("settings.json"));
      settings.set("a", 1L);
      Assert.Equal(1L, JsonText.load(files.path("settings.json")).get("a"));
   }
}
