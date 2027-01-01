using Jade.Core.Documents;
using Jade.Core.Battles;
using Jade.Core.Battles.Content;
using Jade.Core.Battles.Structure;
using Jade.Core.Engine;
using Jade.Core.Games;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Jade.Core.Pages.Scripts;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The pages of one game: what one of them changes is seen, saved and undone on the others.</summary>
public sealed class ConnectionTests : IDisposable
{
   private readonly string folder = Directory.CreateTempSubdirectory("jade-connections-").FullName;
   private readonly SilentHost host = new();
   private readonly Studio studio;

   public ConnectionTests()
   {
      studio = new Studio(new UserSettings(Path.Combine(folder, "studio.json"))) { host = host };
   }

   public void Dispose() => Directory.Delete(folder, true);

   private ScriptsPage scripts => (ScriptsPage)studio.page_of("scripts");

   private BattlePage battle => (BattlePage)studio.page_of("battle");

   private JsonArray actions => battle.project!.structure.data.array("field_actions")!;

   private string saved_scripts =>
      string.Concat(scripts.project!.sources.Select(name => File.ReadAllText(Path.Combine(scripts.project.folder,
                                                                                         name))));

   private void open_sample()
   {
      string made = GameSamples.copy(GameSample.load(Path.Combine(EngineFolder.required, "apps", "sandbox_map")),
                                     Path.Combine(folder, "game"));
      Assert.True(studio.open(made).Result);
      Assert.Empty(host.asked);
   }

   private string all_scripts() => string.Concat(scripts.project!.sources.Select(scripts.project.text_of));

   [EngineFact]
   public void a_script_renamed_on_its_page_is_renamed_in_the_battle_data()
   {
      open_sample();
      string before = all_scripts();
      scripts.project!.rename("field_wade", "wade_across");
      Assert.Equal("wade_across", actions.objects().First(action => action.text("name") == "wade").text("script"));
      Assert.True(battle.dirty);
      Assert.Null(battle.problem);
      Assert.True(scripts.project.check().is_right);

      // One undo, on whichever page it is asked for.
      battle.project!.structure.undo();
      Assert.Equal(before, all_scripts());
      battle.project.structure.redo();
      Assert.True(studio.save_all());
      Assert.Contains("script wade_across", saved_scripts);
      Assert.False(studio.dirty);
   }

   [EngineFact]
   public void a_field_action_renamed_in_the_battle_data_is_renamed_in_the_open_scripts()
   {
      open_sample();
      string source = scripts.project!.sources[0];
      scripts.project.set_text(source, scripts.project.text_of(source) +
                                       "\nscript asks { if field_action available wade { close_msg; } }\n");
      List<string> places = [];
      battle.project!.edit("Rename", () => places = FieldActions.rename(battle.project, "wade", "ford"));
      Assert.StartsWith("scripts: ", Assert.Single(places));
      Assert.Contains("field_action available ford", all_scripts());
      Assert.DoesNotContain("ford", saved_scripts);
      battle.show_panel("field_actions");
      battle.undo();
      Assert.Contains("field_action available wade", all_scripts());
      Assert.Contains("script asks", all_scripts());
   }

   [EngineFact]
   public void a_refused_rename_changes_no_file()
   {
      open_sample();
      scripts.project!.set_text(scripts.project.sources[0], "msgbox \"no end");
      string before = JsonText.format_flat(battle.project!.structure.data);
      Assert.Throws<DocumentError>(() => battle.project.edit("Rename", () => FieldActions.rename(battle.project,
                                                                                               "wade", "ford")));
      Assert.Equal(before, JsonText.format_flat(battle.project.structure.data));
      Assert.False(battle.project.structure.dirty);
   }

   [EngineFact]
   public void a_species_renamed_in_the_battle_data_is_renamed_in_the_bestiary()
   {
      open_starter();
      WorldPage world = (WorldPage)studio.page_of("world");
      world.show_panel("bestiary");
      world.panel.view().press("New bestiary...");
      Document bestiary = studio.workspace.documents.First(document => document.schema == "capsule.bestiary/1");
      string old = battle.project!.names(BattleKinds.SPECIES)[0];
      Assert.Contains(old, species_of(bestiary));
      battle.project.edit("Rename", () => BattleEntries.rename(battle.project, BattleKinds.SPECIES, old, "Newt King"));
      Assert.Contains("Newt King", species_of(bestiary));
      Assert.DoesNotContain(old, species_of(bestiary));
      battle.project.battle.undo();
      Assert.Contains(old, species_of(bestiary));
   }

   [EngineFact]
   public void save_writes_the_file_in_front_and_save_all_the_rest()
   {
      open_starter();
      studio.show_page("battle");
      battle.show_panel("species");
      Document project = studio.project!;
      project.edit("Name", () => project.data["name"] = "Other");
      battle.project!.battle.edit("Note", () => battle.project.battle.data["note"] = "x");
      click("Save");
      Assert.False(battle.project.battle.dirty);
      Assert.True(project.dirty);
      Assert.False(entry("Save").enabled);
      click("Save all");
      Assert.False(studio.dirty);
   }

   [EngineFact]
   public void a_game_without_battle_data_gets_some_from_a_template()
   {
      open_starter();
      string made = Path.Combine(folder, "made");
      studio.show_page("battle");
      host.answer((Action<Panel>)(form => form.view().find<TextField>("Folder").commit(made)));
      click("New battle data...");
      Assert.StartsWith(made, battle.file);
      Assert.Null(battle.problem);
      battle.close();
      host.answer(Path.Combine(folder, "game/data/battle.json"));
      battle.view().press("Open battle data...");
      Assert.NotNull(battle.project);
   }

   [EngineFact]
   public void another_json_file_opened_as_an_asset_manifest_is_only_shown()
   {
      open_starter();
      studio.show_page("assets");
      string? before = studio.page.file;
      string line = "";
      studio.status += text => line = text;
      host.answer(Path.Combine(folder, "game/data/battle.json"));
      click("Open manifest...");
      Assert.Equal("battle.json is no asset manifest: shown read-only in the data view", line);
      Assert.Equal(before, studio.page.file);
      Assert.True(studio.view().find<EntryList>("values").entries.Count > 0);
   }

   private static IEnumerable<string?> species_of(Document bestiary)
   {
      return bestiary.data.array("entries")!.objects().Select(entry => entry.text("species"));
   }

   private MenuEntry entry(string label)
   {
      return studio.menus.SelectMany(menu => menu.entries).First(entry => entry.label == label);
   }

   private void click(string label) => entry(label).click!();

   private void open_starter()
   {
      GameTemplate starter = GameTemplates.discover().found.First(template => template.id == "starter");
      Assert.True(studio.open(NewGame.create(Path.Combine(folder, "game"), starter, "Linked")).Result);
   }
}
