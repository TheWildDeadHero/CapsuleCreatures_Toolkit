using Jade.Core.Documents;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

public sealed class ProjectPageTests : IDisposable
{
   private const string PAGE = """
      {"schema": "capsule.codepage/1", "id": "de", "ranges": [{"first": "0x20", "chars": " ABCDEF"}, {"first": "0x30", "chars": "0123456789"}]}
      """;

   private readonly string folder = Directory.CreateTempSubdirectory("jade-project-").FullName;
   private readonly SilentHost host = new();
   private readonly ProjectPage page = new();
   private readonly List<string> said = [];

   public ProjectPageTests()
   {
      Directory.CreateDirectory(path("reference"));
      File.WriteAllText(path("reference/project.json"), """
         {"schema": "capsule.project/1", "name": "test"}
         """);
      page.host = host;
      page.status += said.Add;
      page.workspace.changed += page.documents_changed;
   }

   public void Dispose() => Directory.Delete(folder, true);

   private JsonObject data => page.project!.data;

   private string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   private void open(string panel)
   {
      page.open(path("reference/project.json"));
      page.show_panel(panel);
   }

   [Fact]
   public void a_ticked_setting_is_stored_and_remembered()
   {
      open("build");
      page.view().find<Check>("gba_waitcnt").set(true);
      page.view().find<Choice>("Prefetch buffer").select(1);
      Assert.Equal("0x4014", data.child("build")!.text("gba_waitcnt"));
      page.view().find<Choice>("SRAM wait states").select(1);
      Assert.Equal("0x4015", data.child("build")!.text("gba_waitcnt"));
      page.view().find<Check>("gba_waitcnt").set(false);
      Assert.False(data.ContainsKey("build"));
      page.view().find<Check>("gba_waitcnt").set(true);
      Assert.Equal("0x4015", data.child("build")!.text("gba_waitcnt"));
      Assert.True(page.dirty);
      page.undo();
      Assert.False(data.ContainsKey("build"));
   }

   [EngineFact]
   public void effect_items_are_filtered_sorted_and_left_out()
   {
      const int EXCLUDED = 4;
      open("build_usage");
      string build = path("usage build");
      Directory.CreateDirectory(Path.Combine(build, "usage"));
      page.project!.edit("Name", () => page.project.data["name"] = "game");
      File.WriteAllText(Path.Combine(build, "usage", "game.json"), """
         {"schema": "capsule.usage-report/1", "game": "game", "modules": {},
          "used": {"effect.op": {"Damage": 2, "End": 5}}}
         """);
      page.build_folder.use(build);
      PagePanel panel = page.panels.Single(one => one.id == "build_usage");
      Table shown() => panel.view().find<Table>("effects");
      int all = shown().rows.Count;
      Assert.True(all > 100);
      panel.view().find<Choice>("effect order").select(3);
      Assert.Equal(["End", "op", "5", "core"], shown().rows[0].Take(EXCLUDED).Select(cell => cell.text));
      panel.view().find<TextField>("effect name").commit("map_");
      Assert.Equal($"{shown().rows.Count} of {all}", panel.view().find<Label>("effect count").text);
      Assert.Equal("map_kind", Assert.Single(shown().rows)[0].text);
      shown().commit!(0, EXCLUDED, "true");
      panel.view().press("Save");
      panel.view().find<TextField>("effect name").commit("");
      panel.view().find<Choice>("effect state").select(3);
      Assert.Equal("map_kind", Assert.Single(shown().rows)[0].text);
   }

   [Fact]
   public void a_build_folder_is_found_and_changed()
   {
      Directory.CreateDirectory(path("build/gba"));
      File.WriteAllText(path("build/gba/CMakeCache.txt"), "CAPSULE_GBAFIX:FILEPATH=x\n");
      open("gba_memory");
      Assert.Equal(path("build/gba"), page.view().find<TextField>("Build folder").value);
      page.view().find<NumberField>("Stack reserve (CAPSULE_GBA_STACK_RESERVE)").commit(4096);
      Assert.Contains("CAPSULE_GBA_STACK_RESERVE:STRING=4096\n", File.ReadAllText(path("build/gba/CMakeCache.txt")));
      Assert.Contains("read at the next build", said[^1]);
   }

   [Fact]
   public void a_build_log_shows_what_does_not_fit()
   {
      File.WriteAllText(path("build.log"),
                        "GBA memory (game): EWRAM 1000 of 262144 B (261144 B free); IWRAM code + data 32000 of " +
                        "32768 B, stack 500 B (reserve 2048 B) - DOES NOT FIT\n");
      open("gba_memory");
      host.answer(path("build.log"));
      page.view().press("Open build log...");
      Assert.Equal("NO", page.view().find<Table>("programs").rows[0][^1].text);
      Assert.Contains(page.view().all().OfType<Label>(), label => label.text.Contains("leaves 500 B of stack"));
   }

   [EngineFact]
   public void what_a_build_did_not_use_can_be_left_out()
   {
      Directory.CreateDirectory(path("build/usage"));
      File.WriteAllText(path("build/CMakeCache.txt"), "");
      File.WriteAllText(path("build/usage/test.json"), """
         {"schema": "capsule.usage-report/1", "used": {},
          "modules": {"seq": {"used": false, "by": []}, "text": {"used": true, "by": ["script"]}}}
         """);
      File.WriteAllText(path("build/usage/test.exclude.json"), """
         {"schema": "capsule.exclude/1", "modules": [{"name": "seq", "reason": "unused"}]}
         """);
      open("build_usage");
      Table modules = page.view().find<Table>("modules");
      Assert.Equal("false", modules.rows[0][^1].text);
      Assert.False(modules.rows[1][^1].enabled);
      page.view().press("Exclude all suggested");
      page.view().press("Save");
      Assert.Contains("1 modules", said[^1]);
      Assert.Equal("reference/exclude.json", data.text("exclude"));
      Assert.Contains("unused", File.ReadAllText(path("reference/exclude.json")));
   }

   [EngineFact]
   public void the_code_page_is_edited()
   {
      Directory.CreateDirectory(path("data"));
      File.WriteAllText(path("data/de.codepage.json"), PAGE);
      File.WriteAllText(path("data/scripts.json"), """{"schema": "capsule.scripts/1", "sources": ["a.cscript"]}""");
      File.WriteAllText(path("data/a.cscript"), "script a { msgbox \"AÄ\"; }");
      File.WriteAllText(path("reference/project.json"), """
         {"schema": "capsule.project/1", "scripts": "data/scripts.json",
          "text": {"language": "de", "code_pages": {"de": "data/de.codepage.json"}}}
         """);
      open("codepage");
      Assert.Equal("Ä", page.view().find<EntryList>("missing").entries.Single().id);
      page.view().find<EntryList>("missing").select("Ä");
      page.view().find<Table>("grid").select!(4, 1);
      page.view().press("Give it the selected code");
      Assert.Equal("Ä", page.view().find<Table>("grid").rows[4][1].text);
      Assert.False(page.view().find<EntryList>("missing").entries.Single().selectable);
      host.answer("x").answer("A");
      page.view().press("Add...");
      Assert.Equal("x", page.view().find<Table>("aliases").rows[0][0].text);
      page.save();
      Assert.Contains("\"0x40\": \"Ä\"", File.ReadAllText(path("data/de.codepage.json")));
      page.undo();
      Assert.Empty(page.view().find<Table>("aliases").rows);
   }

   [EngineFact]
   public void a_game_gets_its_own_code_page()
   {
      open("codepage");
      page.view().press("Give the game its own code page");
      Assert.Equal(2, page.documents.Count);
      Assert.True(File.Exists(path(data.child("text")!.child("code_pages")!.Values.OfType<string>().Single())));
   }
}
