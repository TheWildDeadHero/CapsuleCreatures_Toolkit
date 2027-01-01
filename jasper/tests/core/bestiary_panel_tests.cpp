/// @file
/// Uses the Bestiary tab as a person does, in a game with two species, one of which is met often on its only map.
#include "checks.h"
#include "json/json_text.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"(
{"schema": "capsule.world/1", "id": "test", "behaviors": [{"name": "normal"}],
 "tilesets": {"ground": "ground.json"}, "maps": {"field": "field.json"}, "battle": "battle.json",
 "encounter_methods": [{"name": "walk", "trigger": "step"}]})";

constexpr std::string_view kField = R"(
{"schema": "capsule.map/2", "id": "field", "tilesets": ["ground"], "layers": [{"bg": 3, "priority": 3}],
 "metatiles": [], "chunks": [], "border": {"size": [1, 1], "layers": [[null]]}, "encounters": "grass.json"})";

constexpr std::string_view kGrass = R"(
{"schema": "capsule.encounters/1", "tables": [{"slot": 0, "method": "walk", "rate": "1/10", "entries": [
   {"species": "Mossling", "levels": [2, 4], "weight": 3}, {"species": "Zip Fly", "levels": [2, 4], "weight": 1}]}]})";

constexpr std::string_view kBattle = R"(
{"schema": "capsule.battle/1", "structure": "structure.json",
 "species": [{"name": "Mossling"}, {"name": "Zip Fly"}], "moves": [{"name": "Strike"}]})";

constexpr std::string_view kProject = R"(
{"schema": "capsule.project/1", "maps": "world.json", "battle": "battle.json"})";

constexpr std::string_view kPage = R"(
{"schema": "capsule.codepage/1", "id": "tiny", "name": "Tiny", "ranges": [{"first": "0x20", "chars": " "},
 {"first": "0x30", "chars": "0123456789"}, {"first": "0x41", "chars": "ABCDEFGHIJKLMNOPQRSTUVWXYZ"}],
 "map": {}, "aliases": {}})";

using Fill = SilentHost::Fill;
using Texts = std::vector<std::string>;

/// Shows a tab of the tabs with a key.
void show(const Node& view, const std::string& key, const std::string& tab)
{
   if (const TabsNode* tabs = std::get_if<TabsNode>(&view.kind); tabs != nullptr && view.key == key)
   {
      tabs->select(tab);
      return;
   }

   for (const Node& child : view.children())
   {
      show(child, key, tab);
   }
}

/// The text of the label with a key, or nothing.
std::string label(const Node& view, const std::string& key)
{
   if (const LabelNode* label = std::get_if<LabelNode>(&view.kind); label != nullptr && view.key == key)
   {
      return label->text;
   }

   std::string found;

   for (const Node& child : view.children())
   {
      found = found.empty() ? label(child, key) : found;
   }

   return found;
}

std::string tip_of(const Node& view, const std::string& key)
{
   std::string found = view.key == key ? view.tip : "";

   for (const Node& child : view.children())
   {
      found = found.empty() ? tip_of(child, key) : found;
   }

   return found;
}

struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};
   Texts said;

   Open()
   {
      files.write("world.json", kWorld);
      files.write("field.json", kField);
      files.write("grass.json", kGrass);
      files.write("battle.json", kBattle);
      files.write("structure.json", R"({"schema": "capsule.structure/1"})");
      files.write("reference/project.json", kProject);
      files.write("engine/src/script/script_vm.json", "{}");
      files.write("engine/assets/text/ascii.codepage.json", kPage);
      studio.on_status = [this](const std::string& line) { said.push_back(line); };
      studio.open(files.world());
      show_tab(studio.page().view(), WorldPage::kBestiary);
   }

   Node view() const
   {
      return studio.page().view();
   }

   void show(const std::string& tab) const
   {
      ::show(view(), BestiaryPanel::kTabs, tab);
   }

   void show_habitat(const std::string& tab) const
   {
      ::show(view(), "habitat views", tab);
   }

   void create() const
   {
      press(view(), BestiaryPanel::kNew);
   }

   /// The texts of a table's row.
   Texts row(const std::string& table, size_t row) const
   {
      TableNode shown = table_of(view(), table);
      Texts texts;

      for (const TableNode::Cell& cell : shown.rows.at(row))
      {
         texts.push_back(cell.text);
      }

      return texts;
   }

   void commit(const std::string& table, int row, int column, const std::string& text) const
   {
      table_of(view(), table).commit(row, column, text);
   }

   /// Adds the area "plains" with the world's map.
   void add_area()
   {
      show("areas");
      host.answer("plains");
      press(view(), "add area");
      list_of(view(), "area maps").tick("field", true);
   }

   void add_tier(const std::string& name, const std::string& least)
   {
      host.answer(Fill([&](Panel& form)
      {
         enter(form.view(), "Tier name", name);
         enter(form.view(), "least", least);
      }));
      press(view(), "Add tier...");
   }
};

} // namespace

TEST(a_new_bestiary_has_an_entry_per_species_and_undoes_whole)
{
   Open open;
   CHECK(label(open.view(), "heading").find("the game names no bestiary") == 0);
   open.create();
   CHECK_EQUAL(join(open.host.asked(), "|"), "");
   CHECK_EQUAL(label(open.view(), "heading"),
               "bestiary.json: 2 entries, 1 dexes, 0 parameters, 0 areas; species from battle.json");
   CHECK(open.row("entries", 0) == Texts({"1", "mossling", "Mossling"}));
   CHECK_EQUAL(open.row("entries", 1)[1], "zip_fly");
   open.studio.page().undo();
   CHECK(label(open.view(), "heading").find("the game names no bestiary") == 0);
   open.studio.page().redo();
   CHECK_EQUAL(table_of(open.view(), "entries").rows.size(), size_t{2});
   open.studio.page().save();
   CHECK(std::filesystem::exists(open.files.path("data/bestiary.json")));
   json::Value project = json::load(open.files.path("reference/project.json"));
   CHECK_EQUAL(project.object()->text_or("bestiary", ""), "data/bestiary.json");
}

TEST(entries_take_values_by_their_parameters_kind)
{
   Open open;
   open.create();
   open.show("parameters");
   open.host.answer(Fill([](Panel& form) { enter(form.view(), "Name", "height"); }));
   press(open.view(), "add parameter");
   enter(open.view(), "max", "50");
   enter(open.view(), "default", "5");
   press(open.view(), "Apply");
   open.host.answer(Fill([](Panel& form)
   {
      enter(form.view(), "Name", "marks");
      pick(form.view(), "Kind", "flags");
      enter(form.view(), "names", "horned, glowing");
   }));
   press(open.view(), "add parameter");

   open.show("entries");
   CHECK_EQUAL(table_of(open.view(), "entries").columns.at(3).title, "height (number)");
   CHECK_EQUAL(open.row("entries", 0).at(3), "(5)");
   open.commit("entries", 0, 3, "(12)");
   CHECK_EQUAL(open.row("entries", 0).at(3), "12");
   open.commit("entries", 0, 3, "51");
   CHECK_EQUAL(open.row("entries", 0).at(3), "12");
   CHECK(open.host.asked().back().find("50") != std::string::npos);
   table_of(open.view(), "entries").select(0);
   pick(open.view(), "value of", "marks");
   tick(open.view(), "flags glowing", true);
   CHECK_EQUAL(open.row("entries", 0).at(4), "glowing");
   press(open.view(), "Clear value");
   CHECK_EQUAL(open.row("entries", 0).at(4), "");
   open.commit("entries", 0, 1, "moss");
   CHECK_EQUAL(open.row("entries", 0).at(1), "moss");
   CHECK_EQUAL(open.row("entries", 0).at(3), "12");
}

TEST(the_habitat_shows_tiers_on_the_maps)
{
   Open open;
   open.create();
   open.show("areas");
   CHECK(label(open.view(), "unplaced").ends_with("field"));
   open.add_area();
   CHECK_EQUAL(label(open.view(), "unplaced"), "");

   open.show("habitat");
   open.show_habitat("tiers");
   open.add_tier("common", "50%");
   open.add_tier("rare", "0");
   CHECK(open.row("tiers", 0) == Texts({"common", "50%"}));

   open.show_habitat("areas");
   CHECK(open.row("habitat", 0) == Texts({"plains", "walk", "-", "yes", "walk: common 75%"}));
   CHECK_EQUAL(label(open.view(), "result"), "Habitat: plains (walk: common)\nMaps: field");
   open.show_habitat("map");
   CHECK_EQUAL(tip_of(open.view(), "map field"), "field: tier common");
   PictureNode picture = picture_of(open.view(), "map field");
   CHECK(std::vector(picture.image->rgba.begin(), picture.image->rgba.begin() + 4) ==
         std::vector<uint8_t>({40, 170, 70, 255}));

   open.show_habitat("areas");
   open.commit("habitat", 0, 2, "take out");
   CHECK_EQUAL(label(open.view(), "result"), "Habitat: none");
   tick(open.view(), "hidden", true);
   CHECK_EQUAL(label(open.view(), "result"), "Habitat: hidden");
   open.show_habitat("map");
   CHECK_EQUAL(tip_of(open.view(), "map field"), "field: not in the habitat");
}

TEST(the_habitat_rolls_up_the_worlds_tree)
{
   Open open;
   open.create();
   open.add_area();
   open.show("habitat");
   open.show_habitat("levels");
   CHECK(!label(open.view(), "levels note").empty());
   Document& world = open.studio.world().world()->file();
   world.edit("Tree", [&]
   {
      world.edit_data().set("worlds", json::parse(R"(
         [{"name": "land", "regions": [{"name": "north", "subregions": [{"name": "coast", "maps": ["field"]},
                                                                        {"name": "hills"}]}]}])"));
   });
   CHECK_EQUAL(label(open.view(), "levels note"), "");
   CHECK(open.row("habitat levels", 0) == Texts({"world", "land", "yes", "plains"}));
   CHECK(open.row("habitat levels", 2) == Texts({"subregion", "coast", "yes", "plains"}));
   CHECK(open.row("habitat levels", 3) == Texts({"subregion", "hills", "", ""}));
}

TEST(rules_and_tasks_are_applied_as_typed)
{
   Open open;
   open.create();
   open.show("parameters");
   open.host.answer(Fill([](Panel& form) { enter(form.view(), "Name", "met"); }));
   press(open.view(), "add parameter");
   pick(open.view(), "storage", "save");
   press(open.view(), "Apply");

   open.show("reveal");
   press(open.view(), "Add reveal function");
   press(open.view(), "Add rule");
   tick(open.view(), "subjects habitat", true);
   enter(open.view(), "When", "caught, met>=2");
   press(open.view(), "Apply");
   CHECK(open.row("rules", 0) == Texts({"1", "met, habitat", "caught, met>=2"}));
   CHECK_EQUAL(label(open.view(), "reveal preview"), "Shows: -\nHides: met, habitat");
   pick(open.view(), "Preview: an entry", "caught");
   enter(open.view(), "Counters", "met=2");
   CHECK_EQUAL(label(open.view(), "reveal preview"), "Shows: met, habitat\nHides: -");

   open.show("research");
   press(open.view(), "Add research function");
   press(open.view(), "Add task");
   enter(open.view(), "steps", "1, 5");
   enter(open.view(), "task name", "sightings");
   press(open.view(), "Apply");
   enter(open.view(), "Levels", "10, 20");
   press(open.view(), "Apply levels");
   enter(open.view(), "counters", "met=5");
   CHECK_EQUAL(label(open.view(), "research preview"),
               "sightings: met 5, steps 2 of 2, 20 points\n20 points: level 2 of 2");
   press(open.view(), "Add task");
   CHECK(open.said.back().starts_with("Add task: every counter has a task"));
}

TEST(a_dex_numbers_its_own_entries)
{
   Open open;
   open.create();
   open.show("dexes");
   open.host.answer("valley");
   press(open.view(), "add dex");
   tick(open.view(), "numbers all", false);
   list_of(open.view(), "dex entries").select("mossling");
   press(open.view(), "dex entry down");
   std::vector<ListEntry> entries = list_of(open.view(), "dex entries").entries;
   CHECK_EQUAL(entries.at(0).text, "1. zip_fly  (Zip Fly)");
   CHECK_EQUAL(entries.at(1).text, "2. mossling  (Mossling)");
   press(open.view(), "Take out");
   CHECK_EQUAL(list_of(open.view(), "dex entries").entries.size(), size_t{1});
   press(open.view(), "Add to dex");
   CHECK_EQUAL(list_of(open.view(), "dex entries").entries.size(), size_t{2});
}
