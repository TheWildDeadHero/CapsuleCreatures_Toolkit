using Jade.Core.Documents;
using Jade.Core.Engine;
using Jade.Core.Games;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Pages.Projects;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>A game with the engine's sample plugin and one with a command, in a Python editor of its own.</summary>
[Collection(SharedSettings.NAME)]
public sealed class PluginTests : IDisposable
{
   private const string PARTY = "Novice Kit";

   private readonly string folder = Directory.CreateTempSubdirectory("jade-plugins-").FullName;
   private readonly SilentHost host = new();
   private readonly Studio studio;
   private readonly List<string> said = [];

   public PluginTests()
   {
      studio = new Studio(new UserSettings(path("settings/studio.json"))) { host = host };
      studio.status += said.Add;
   }

   private ProjectPage page => (ProjectPage)studio.page_of("project");

   private Node shown
   {
      get
      {
         page.view();
         return page.panel.view();
      }
   }

   private Document battle => studio.workspace.documents.First(document => document.path.EndsWith("battle.json"));

   public void Dispose()
   {
      Environment.SetEnvironmentVariable(PythonEditor.VARIABLE, null);
      Directory.Delete(folder, true);
   }

   private string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   private void write(string file, string text)
   {
      Directory.CreateDirectory(Path.GetDirectoryName(path(file))!);
      File.WriteAllText(path(file), text);
   }

   /// <summary>A launcher that starts the editor's tools with the Python that is there.</summary>
   private void use_python_editor()
   {
      string? place = AppContext.BaseDirectory;

      while (place is not null && !File.Exists(Path.Combine(place, "editor/capsule_studio/__init__.py")))
      {
         place = Path.GetDirectoryName(place);
      }

      Assert.NotNull(place);
      Directory.CreateDirectory(path("python"));
      Directory.CreateSymbolicLink(path("python/editor"), Path.Combine(place, "editor"));
      write("python/toolkit/env.py", """
         import os, subprocess, sys
         os.environ["PYTHONPATH"] = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "editor")
         module = {"capsule-studio": "capsule_studio.cli"}[sys.argv[2]]
         sys.exit(subprocess.call([sys.executable, "-m", module] + sys.argv[3:]))
         """);
      Environment.SetEnvironmentVariable(PythonEditor.VARIABLE, path("python"));
   }

   private void open_game(params string[] plugins)
   {
      use_python_editor();
      GameTemplate starter = GameTemplates.discover().found.First(template => template.id == "starter");
      string made = NewGame.create(path("game"), starter, "Moody");
      JsonObject project = JsonText.load(made);
      project["plugins"] = new JsonArray(plugins);
      JsonText.save(made, project);
      string sample = Path.Combine(EngineFolder.required, "samples/plugins/party_moods");

      foreach (string file in Directory.GetFiles(sample, "*", SearchOption.AllDirectories))
      {
         write(Path.Combine("game/moods", Path.GetRelativePath(sample, file)), File.ReadAllText(file));
      }

      write("game/tools/plugin.json", """
         {
           "schema": "capsule.plugin/1", "id": "sample.tools", "version": "2026.01.01.0000", "api": 4,
           "title": "Tools", "extension": {"module": "tools_plugin"}
         }
         """);
      write("game/tools/tools_plugin/__init__.py", """
         import json

         from capsule_studio.plugins.native import NativePanel, heading
         from capsule_studio.plugins.registry import BestiaryImporter, Diagnostic


         def rename(args):
            data = json.load(open(args.project))
            data["name"] = args.name + ("!" if args.loud else "") * args.times
            json.dump(data, open(args.project, "w"))
            print("renamed to " + data["name"])


         def arguments(parser):
            parser.add_argument("name", help="the new name")
            parser.add_argument("--loud", action="store_true")
            parser.add_argument("--times", type=int, default=1)


         def follow(change):
            world = change.open(change.project_path.parent.parent / "data/world.json", "capsule.world/1")
            if change.new is not None:
               with world.edit(change.label):
                  world.data["ext"] = {"sample.tools": change.new}
            return ["the world's " + change.old]


         class Counts(BestiaryImporter):
            id = "counts"
            title = "Counts from a file..."
            description = "one number"
            file_filter = "Count files (*.count);;All files (*)"

            def run(self, bestiary, data, source, options):
               data["ext"] = {"sample.tools": {"count": int(source.read_text())}}
               return ["counted " + source.name]


         class Page(NativePanel):
            def form(self):
               return heading("title", "a page of Tools")


         def register(ctx):
            ctx.add_rename_hook(follow)
            ctx.add_validator(lambda world, name: [Diagnostic("warning", name + " is dull", map=name)])
            ctx.add_bestiary_validator(lambda found: [Diagnostic("info", found.path.name + " is short")])
            ctx.add_bestiary_importer(Counts())
            ctx.add_bestiary_tab("counts", "Counting", Page)
            ctx.add_native_panel("on_world", "World tool", Page)
            ctx.add_native_panel("on_battle", "Battle tool", Page, hosts=("battle-editor", "scene-editor"))
            ctx.add_command("rename", "gives the game a name", arguments, rename)
         """);
      Assert.True(studio.open(made).Result);
      studio.show_page("project");
   }

   [EngineFact]
   public void a_block_is_added_edited_and_undone()
   {
      open_game("moods");
      page.show_panel("plugin-data");
      Assert.Equal(PARTY, shown.find<EntryList>("records").selected);
      Assert.True(shown.shows<Label>("has no block yet"));
      shown.press("Add block");
      Assert.Equal("Set Party moods (sample plugin) on party Novice Kit", page.undo_label);
      shown.find<Choice>("mood").select(1);
      shown.find<NumberField>("bonus").commit(3);
      Assert.Equal("""{"mood": "angry", "bonus": 3}""", block());
      Assert.True(shown.shows<Label>("No problems"));
      Assert.StartsWith("Novice Kit fights angry.\nThe AI adds 3", shown.find<Label>("preview_text").text);

      shown.find<TextField>("rival").commit(PARTY);
      Assert.True(shown.describe().Contains("an opponent cannot be its own rival"), shown.describe());
      page.undo();
      shown.press("Remove block");
      Assert.Null(block());
      page.undo();
      page.undo();
      page.undo();
      page.undo();
      Assert.False(battle.dirty && battle.undo_label is not null);
   }

   [EngineFact]
   public void a_cell_is_chosen_by_its_place()
   {
      open_game("moods");
      page.show_panel("plugin-data");
      shown.find<Choice>("Attach point").select(2);
      shown.find<NumberField>("x").commit(2);
      shown.find<NumberField>("y").commit(-1);
      shown.press("Go");
      string cell = shown.find<EntryList>("records").selected!;
      Assert.EndsWith("@2,-1", cell);
      shown.press("Add block");
      Assert.Contains(shown.find<EntryList>("records").entries, entry => entry.text == $"● {cell}");
      Assert.Equal($"Standing at {cell} feels calm.", shown.find<Label>("preview_text").text);
   }

   [EngineFact]
   public void a_plugins_file_is_exported_and_imported_as_one_step()
   {
      open_game("moods");
      page.show_panel("plugin-data");
      host.answer(path("moods.csv"));
      shown.press("Export...");
      Assert.DoesNotContain(host.asked, line => line.StartsWith("Export:"));
      Assert.Equal("Exported moods.csv", said[^1]);
      string text = File.ReadAllText(path("moods.csv"));
      Assert.StartsWith("party,mood,bonus,rival\nNovice Kit,,,\n", text);

      write("moods.csv", text.Replace("Kit,,,", "Kit,angry,5,").Replace("Wen,,,", "Wen,calm,,Novice Kit"));
      host.answer(path("moods.csv"));
      shown.press("Import...");
      Assert.Equal("Imported moods.csv: 2 record(s) changed", said[^1]);
      Assert.Equal("""{"mood": "angry", "bonus": 5}""", block());
      page.undo();
      Assert.Null(block());

      write("moods.csv", text.Replace("Kit,,,", "Kit,furious,5,"));
      host.answer(path("moods.csv"));
      shown.press("Import...");
      Assert.Contains("one of calm, angry, cheerful is needed, not 'furious'", host.asked[^1]);
   }

   [EngineFact]
   public void a_command_runs_and_its_changes_are_shown()
   {
      open_game("moods", "tools");
      page.show_panel("plugins");
      shown.find<EntryList>("plugins").select(path("game/tools"));
      host.answer((Action<Panel>)(form =>
      {
         form.view().find<TextField>("name *").commit("Brave New");
         form.view().find<Check>("--loud").set(true);
         form.view().find<TextField>("times").commit("2");
      }));
      shown.press("rename...");
      DateTime end = DateTime.Now.AddSeconds(30);

      while (host.timers.Count > 0 && !said.Any(line => line.Contains("opened again")) && DateTime.Now < end)
      {
         host.timers.ToList().ForEach(tick => tick());
         Thread.Sleep(20);
      }

      Assert.Contains("renamed to Brave New!!", shown.find<CodeField>("output").text);
      Assert.Equal("sample.tools rename changed 1 file(s); the game was opened again", said[^1]);
      Assert.Equal("Brave New!!", studio.project!.data.text("name"));
      Assert.Equal("plugins", page.panel.id);
   }

   [EngineFact]
   public void a_rename_is_followed_into_blocks_and_by_a_plugins_code()
   {
      open_game("moods", "tools");
      studio.workspace.open(path("game/data/battle.json"), "capsule.battle/1", this);
      battle.edit("set", () => battle.data.array("parties")!.objects().First()["ext"] = JsonText.parse(
                     """{"sample.party_moods": {"rival": "Scholar Wen"}}"""));
      IReadOnlyList<string> places = page.plugins.follow_battle_rename("parties", "Scholar Wen", "Sage", "Rename");
      Assert.Empty(page.plugins.failures);
      Assert.Equal(["sample.party_moods party Novice Kit: rival", "sample.tools: the world's Scholar Wen"], places);
      Assert.Equal("""{"rival": "Sage"}""", block());
      Document world = studio.workspace.documents.First(document => document.path.EndsWith("world.json"));
      Assert.Equal("Sage", world.data.child("ext")!.text("sample.tools"));
      battle.undo();
      Assert.Null(world.data.get("ext"));
   }

   [EngineFact]
   public void plugins_add_tabs_and_checks_to_the_other_pages()
   {
      open_game("moods", "tools");
      WorldPage world = (WorldPage)studio.page_of("world");
      Assert.Contains("on_world", world.panels.Select(panel => panel.id));
      Assert.Contains("on_battle", ((AssetsPage)studio.page_of("assets")).panels.Select(panel => panel.id));
      Assert.Contains($"warning: {world.session!.map_name} is dull", world.session.notice_text(100));
      studio.show_page("battle");
      BattlePage battles = (BattlePage)studio.page;
      Assert.Contains(battles.view().find<EntryList>("navigator").entries, entry => entry.text == "Plugins");
      battles.show_panel("on_battle");
      Assert.Contains("belongs to the plugin Tools", battles.panel.view().describe());
   }

   [EngineFact]
   public void a_plugin_fills_and_checks_the_bestiary()
   {
      open_game("tools");
      WorldPage world = (WorldPage)studio.page_of("world");
      world.show_panel("bestiary");
      world.view();

      if (world.panel.view().describe().Contains("New bestiary..."))
      {
         world.panel.view().press("New bestiary...");
      }

      Assert.Contains("is short [sample.tools]", world.panel.view().describe());
      Document bestiary = studio.workspace.documents.First(document => document.schema == "capsule.bestiary/1");
      write("some.count", "12");
      host.answer(path("some.count"));
      world.panel.view().press("Counts from a file...");
      Assert.Equal("counted some.count", said[^1]);
      Assert.Equal(12L, bestiary.data.child("ext")!.child("sample.tools")!.get("count"));
      Assert.Equal("Counts from a file...", world.undo_label);
      world.undo();
      Assert.Null(bestiary.data.get("ext"));
      world.panel.view().find<Tabs>("bestiary tabs").select("sample.tools/Counting");
      Assert.Contains("belongs to the plugin sample.tools", world.panel.view().describe());
   }

   [Fact]
   public async Task plugins_that_cannot_be_used_say_why()
   {
      use_python_editor();
      write("game/a/plugin.json", """
         {"schema": "capsule.plugin/1", "id": "sample.a", "version": "2026.01.01.0000", "api": 3,
          "requires": {"plugins": ["sample.b"]}, "extension": {"module": "a"}}
         """);
      write("game/reference/project.json", """
         {"schema": "capsule.project/1", "plugins": ["a", "gone"]}
         """);
      Assert.True(await studio.open(path("game/reference/project.json")));
      Assert.Equal(["build", "gba_memory", "build_usage", "codepage", "field_frame", "plugins"],
                   page.panels.Select(panel => panel.id));
      page.show_panel("plugins");
      Assert.True(shown.shows<Label>("plugin sample.a: needs plugin(s) sample.b (list them first)"));
      shown.find<EntryList>("plugins").select(path("game/gone"));
      Assert.Contains("cannot read", shown.describe());
   }

   private string? block()
   {
      return battle.data.array("parties")!.objects().First(party => party.text("name") == PARTY).child("ext")
                   ?.get("sample.party_moods") is JsonObject found ? JsonText.format_flat(found) : null;
   }
}
