using Jade.Core.Compilers;
using Jade.Core.Json;
using Jade.Core.Pages;
using Jade.Core.Panels;
using Xunit;

namespace Jade.Core.Tests;

/// <summary>The Bestiary tab, in a game with two species, one of which is met on the field.</summary>
public sealed class BestiaryPanelTests : IDisposable
{
   private readonly TestWorld files = new();
   private readonly SilentHost host = new();
   private readonly WorldPage page;
   private readonly List<string> said = [];

   public BestiaryPanelTests()
   {
      Directory.CreateDirectory(files.path("reference"));
      File.WriteAllText(files.path("reference/project.json"), """
         {"schema": "capsule.project/1", "maps": "world.json", "battle": "battle.json"}
         """);
      File.WriteAllText(files.path("battle.json"), """
         {"schema": "capsule.battle/1", "structure": "structure.json",
          "species": [{"name": "Mossling"}, {"name": "Zip Fly"}], "moves": [{"name": "Strike"}]}
         """);
      File.WriteAllText(files.path("structure.json"), """{"schema": "capsule.structure/1"}""");
      File.WriteAllText(files.path("grass.json"), """
         {"schema": "capsule.encounters/1", "tables": [{"slot": 0, "method": "walk", "rate": "1/10", "entries": [
            {"species": "Mossling", "levels": [2, 4], "weight": 3},
               {"species": "Zip Fly", "levels": [2, 4], "weight": 1}]}]}
         """);
      change("world.json", world => (world["battle"], world["encounter_methods"]) = (
                "battle.json", new JsonArray([new JsonObject { ["name"] = "walk", ["trigger"] = "step" }])));
      change("field.json", map => map["encounters"] = "grass.json");
      page = new WorldPage { host = host };
      page.status += said.Add;
      page.open(files.path("world.json"));
      page.view();
      page.show_panel("bestiary");
   }

   public void Dispose() => files.Dispose();

   private Node view => page.panel.view();

   private JsonObject data => page.session!.world.open_documents.Single(d => d.path.EndsWith("bestiary.json")).data;

   private void change(string file, Action<JsonObject> edit)
   {
      JsonObject read = JsonText.load(files.path(file));
      edit(read);
      File.WriteAllText(files.path(file), JsonText.format_flat(read));
   }

   private void show(string tab) => view.find<Tabs>("bestiary tabs").select(tab);

   private void create() => view.press("New bestiary...");

   [Fact]
   public void a_new_bestiary_has_an_entry_per_species_and_undoes_whole()
   {
      Assert.Contains("the game names no bestiary", view.find<Label>("heading").text);
      create();
      Assert.StartsWith("bestiary.json: 2 entries, 1 dexes, 0 parameters, 0 areas; species from battle.json",
                        view.find<Label>("heading").text);
      Table table = view.find<Table>("entries");
      Assert.Equal(["1", "mossling", "Mossling"], table.rows[0].Select(cell => cell.text));
      Assert.Equal("zip_fly", table.rows[1][1].text);
      page.undo();
      Assert.Contains("the game names no bestiary", view.find<Label>("heading").text);
      page.redo();
      Assert.Equal(2, view.find<Table>("entries").rows.Count);
      page.save();
      Assert.True(File.Exists(files.path("data/bestiary.json")));
      Assert.Equal("data/bestiary.json", JsonText.load(files.path("reference/project.json")).text("bestiary"));
   }

   [Fact]
   public void entries_take_values_by_their_parameters_kind()
   {
      create();
      show("parameters");
      host.answer("height");
      host.answer(0);
      view.press("add parameter");
      view.find<TextField>("max").commit("50");
      view.find<TextField>("default").commit("5");
      view.press("Apply");
      host.answer("marks");
      host.answer(3);
      host.answer("horned, glowing");
      view.press("add parameter");

      show("entries");
      Assert.Equal("height (number)", view.find<Table>("entries").columns[3].title);
      Assert.Equal("(5)", view.find<Table>("entries").rows[0][3].text);
      view.find<Table>("entries").commit!(0, 3, "(12)");
      Assert.Equal("12", view.find<Table>("entries").rows[0][3].text);
      view.find<Table>("entries").commit!(0, 3, "51");
      Assert.Equal("12", view.find<Table>("entries").rows[0][3].text);
      Assert.Contains("50", said[^1]);
      view.find<Table>("entries").select!(0, 4);
      view.find<Check>("flags glowing").set(true);
      Assert.Equal("glowing", view.find<Table>("entries").rows[0][4].text);
      view.press("Clear value");
      Assert.Equal("", view.find<Table>("entries").rows[0][4].text);
      view.find<Table>("entries").commit!(0, 1, "moss");
      Assert.Equal("moss", view.find<Table>("entries").rows[0][1].text);
      Assert.Equal(12L, data.child("values")!.child("moss")!.get("height"));
   }

   [Fact]
   public void the_habitat_shows_tiers_on_the_maps()
   {
      create();
      show("areas");
      Assert.Contains("in no area", view.find<EntryList>("area maps").entries[0].text);
      host.answer("plains");
      view.press("add area");
      view.find<EntryList>("area maps").tick!("field", true);
      Assert.False(view.shows<Label>("unplaced"));

      show("habitat");
      host.answer("common");
      host.answer("50%");
      view.find<Tabs>("habitat views").select("tiers");
      view.press("Add tier...");
      host.answer("rare");
      host.answer("0");
      view.press("Add tier...");
      Assert.Equal("#28aa46", view.find<Table>("tiers").rows[0][0].background);

      view.find<Tabs>("habitat views").select("areas");
      Assert.Equal(["plains", "walk", "-", "yes", "walk: common 75%"],
                   view.find<Table>("habitat").rows[0].Select(cell => cell.text));
      Assert.Equal("Habitat: plains (walk: common)\nMaps: field", view.find<Label>("result").text);
      view.find<Tabs>("habitat views").select("map");
      Canvas map = view.find<Canvas>("map field");
      Assert.Equal("field: tier common", map.tip);
      PixelImage picture = map.paint();
      Assert.Equal([40, 170, 70, 255], picture.rgba[..4]);

      view.find<Tabs>("habitat views").select("areas");
      view.find<Table>("habitat").commit!(0, 2, "take out");
      Assert.Equal("Habitat: none", view.find<Label>("result").text);
      view.find<Check>("hidden").set(true);
      Assert.Equal("Habitat: hidden", view.find<Label>("result").text);
      view.find<Tabs>("habitat views").select("map");
      Assert.Equal("field: not in the habitat", view.find<Canvas>("map field").tip);
   }

   [Fact]
   public void the_habitat_rolls_up_the_worlds_tree()
   {
      create();
      show("areas");
      host.answer("plains");
      view.press("add area");
      view.find<EntryList>("area maps").tick!("field", true);
      show("habitat");
      view.find<Tabs>("habitat views").select("levels");
      Assert.True(view.shows<Label>("levels note"));
      page.session!.world.file.edit("Tree", () => page.session.world.file.data["worlds"] = JsonText.parse("""
         [{"name": "land", "regions": [{"name": "north", "subregions": [{"name": "coast", "maps": ["field"]},
                                                                        {"name": "hills"}]}]}]
         """));
      Assert.False(view.shows<Label>("levels note"));
      Assert.Equal(["world land yes plains", "region north yes plains", "subregion coast yes plains",
                    "subregion hills  "],
                   view.find<Table>("habitat levels").rows.Select(row => string.Join(' ', row.Select(c => c.text))));
   }

   [Fact]
   public void rules_and_tasks_are_applied_as_typed()
   {
      create();
      show("parameters");
      host.answer("met");
      host.answer(0);
      view.press("add parameter");
      view.find<Choice>("storage").select(1);
      view.press("Apply");
      Assert.Equal("save", data.array("parameters")!.objects().Single().text("storage"));

      show("reveal");
      view.press("Add reveal function");
      view.press("Add rule");
      view.find<Check>("subjects habitat").set(true);
      view.find<TextField>("When").commit("caught, met>=2");
      view.press("Apply");
      Assert.Equal(["1", "met, habitat", "caught, met>=2"],
                   view.find<Table>("rules").rows[0].Select(cell => cell.text));
      Assert.Equal("Shows: -\nHides: met, habitat", view.find<Label>("reveal preview").text);
      view.find<Choice>("Preview: an entry").select(2);
      view.find<TextField>("Counters").commit("met=2");
      Assert.Equal("Shows: met, habitat\nHides: -", view.find<Label>("reveal preview").text);

      show("research");
      view.press("Add research function");
      view.press("Add task");
      view.find<TextField>("Steps").commit("1, 5");
      view.find<TextField>("Name").commit("sightings");
      view.press("Apply");
      view.find<TextField>("Levels").commit("10, 20");
      view.press("Apply levels");
      view.find<TextField>("Counters").commit("met=5");
      Assert.Equal("sightings: met 5, steps 2 of 2, 20 points\n20 points: level 2 of 2",
                   view.find<Label>("research preview").text);
      view.press("Add task");
      Assert.StartsWith("Add task: every counter has a task", said[^1]);
   }

   [Fact]
   public void a_dex_numbers_its_own_entries()
   {
      create();
      show("dexes");
      host.answer("valley");
      view.press("add dex");
      Check all = view.find<Check>("Numbers every entry, in the bestiary's order");
      Assert.True(all.value);
      all.set(false);
      view.find<EntryList>("dex entries").select("mossling");
      view.press("dex entry down");
      Assert.Equal(["1. zip_fly  (Zip Fly)", "2. mossling  (Mossling)"],
                   view.find<EntryList>("dex entries").entries.Select(entry => entry.text));
      view.press("Take out");
      view.press("Add to dex");
      Assert.Equal(2, view.find<EntryList>("dex entries").entries.Count);
   }
}
