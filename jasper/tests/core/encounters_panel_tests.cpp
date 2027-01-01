/// @file
/// Fills in encounter tables on the Encounters tab and paints their cells on the map, as a person does.
#include "checks.h"
#include "json/json_text.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"
#include "world_edits/encounter_edits.h"
#include "world_edits/encounter_words.h"
#include "world_panels/encounters_panel.h"

using namespace jasper;

namespace
{

constexpr std::string_view kWorld = R"({"schema": "capsule.world/1", "id": "test", "tilesets": {},
   "maps": {"town": "maps/town.json"}, "encounter_conditions": ["night"], "vehicle_classes": ["foot", "surf"]})";

/// The columns of the entries.
enum Column : int
{
   kLevels = 1,
   kWeight = 2,
   kExcludes = 4,
};

using Fill = SilentHost::Fill;

/// The Studio on the Encounters tab, with a world of one map that has one painted chunk.
struct Open
{
   tests::TestWorld files;
   SilentHost host;
   Studio studio{&host};

   Open()
   {
      json::Array row = json::Array::repeat(0, kChunk);
      json::Array cells = json::Array::repeat(row, kChunk);
      json::Object chunk = {{"at", json::Array{0, 0}}, {"cells", cells}};
      files.write("world.json", kWorld);
      files.write("maps/town.json", json::format(json::Object{{"schema", kMapSchema}, {"id", "town"},
                                                              {"chunks", json::Array{chunk}}}));
      studio.open(files.world());
      show_tab(view(), WorldPage::kEncounters);
   }

   Node view() const
   {
      return studio.page().view();
   }

   World& world() const
   {
      return *studio.world().world();
   }

   std::vector<const json::Object*> tables() const
   {
      return encounter_edits::tables(encounter_edits::file(world(), "town"));
   }

   /// The last cell of each row of a table: the cells of a map's table, the share of an entry.
   std::vector<std::string> last_cells(const char* key) const
   {
      TableNode table = table_of(view(), key);
      std::vector<std::string> texts;

      for (const std::vector<TableNode::Cell>& row : table.rows)
      {
         texts.push_back(row.back().text);
      }

      return texts;
   }
};

using Texts = std::vector<std::string>;

} // namespace

TEST(painted_cells_get_a_table_and_one_undo_takes_the_new_file_back)
{
   constexpr int kSlot = 3;
   Open open;
   MapSession& session = *open.studio.world().session();
   session.select_extra("encounters");
   enter_number(session.extra()->settings([] {}), "Slot", kSlot);
   session.apply({{1, 1}, {2, 1}, {40, 40}});
   MapMarks marks = session.marked()->marks(session);
   CHECK_EQUAL(size_t{2}, marks.size());
   CHECK_EQUAL("3", marks.at({1, 1}).text);
   CHECK(session.describe({1, 1}).find("slot 3: no encounter table") != std::string::npos);

   press(open.view(), "Add table");
   CHECK_EQUAL("3", json::words(open.tables().front()->get("slot")));
   CHECK_EQUAL("../encounters/town.json", open.world().map("town").data().text_or("encounters", ""));
   CHECK_EQUAL("2", open.last_cells(EncountersPanel::kTables).front());

   open.studio.page().undo();
   CHECK(!open.world().map("town").data().contains("encounters"));
   press(open.view(), "Add table");
   CHECK_EQUAL("../encounters/town.json", open.world().map("town").data().text_or("encounters", ""));
}

TEST(an_entry_is_typed_into_the_table)
{
   constexpr int kLevel = 5;
   constexpr int kOften = 3;
   Open open;
   press(open.view(), "Add table");
   enter(open.view(), "Rate", "1/4");
   Document& file = *encounter_edits::file(open.world(), "town");

   file.edit("Entry", [&]
   {
      encounter_edits::add_entry(file.edit_data(), 0, "FISH", kLevel, 1);
      encounter_edits::add_entry(file.edit_data(), 0, "CRAB", kLevel, kOften);
   });

   auto entries = [&] { return table_of(open.view(), EncountersPanel::kEntries); };
   entries().commit(0, kLevels, "3 - 5");
   entries().commit(1, kExcludes, "night");
   CHECK(open.last_cells(EncountersPanel::kEntries) == Texts({"25.0%", "75.0%"}));
   tick(open.view(), "night", true);
   CHECK(open.last_cells(EncountersPanel::kEntries) == Texts({"100.0%", "0.0%"}));
   CHECK_EQUAL("[3, 5]", json::format_flat(open.tables().front()->objects("entries").front()->get("levels")));

   entries().commit(0, kWeight, "many");
   CHECK_EQUAL(size_t{1}, open.host.asked().size());
   CHECK(open.host.asked().back().find("a weight is a whole number, got 'many'") != std::string::npos);

   entries().select(1);
   press(open.view(), "Up");
   CHECK_EQUAL("CRAB", entries().rows.front().front().text);
   CHECK_EQUAL(0, entries().selected);
}

TEST(a_table_uses_a_shared_one_and_follows_its_name)
{
   Open open;
   press(open.view(), "Add table");
   list_of(open.view(), EncountersPanel::kFiles).select(EncountersPanel::kShared);
   open.host.answer("pond");
   press(open.view(), "Add shared table...");
   list_of(open.view(), EncountersPanel::kFiles).select("town");
   open.host.answer(Fill([](Panel&) {}));
   press(open.view(), "Use shared...");
   CHECK_EQUAL("pond", open.tables().front()->text_or("table", ""));

   list_of(open.view(), EncountersPanel::kFiles).select(EncountersPanel::kShared);
   open.host.answer("lake");
   press(open.view(), "Rename...");
   CHECK_EQUAL("lake", open.tables().front()->text_or("table", ""));
   press(open.view(), EncountersPanel::kRemoveTable);
   CHECK(!open.host.asked().empty() && open.host.asked().back().find("is used by map town") != std::string::npos);

   list_of(open.view(), EncountersPanel::kFiles).select("town");
   press(open.view(), "Copy shared here");
   CHECK_EQUAL("1/10", open.tables().front()->text_or("rate", ""));
   CHECK(!open.tables().front()->contains("table"));
}

TEST(a_method_is_added_and_limited_to_a_movement_mode)
{
   Open open;
   open.host.answer(Fill([](Panel& form) { enter(form.view(), "Name", "swim"); }));
   press(open.view(), "Add method");
   open.host.answer(Fill([](Panel& form) { tick(form.view(), "foot", false); }));
   press(open.view(), "Edit method");
   std::vector<json::Object> methods = encounter_edits::methods(open.world().file().data());
   CHECK(methods.back().texts("vehicles") == Texts({"surf"}));
   CHECK(contains(labels_of(open.view()), "Battle data: none yet (species can't be checked)"));
}

TEST(the_map_of_the_encounters_opens_in_the_map_tab)
{
   Open open;
   press(open.view(), "Show on map");
   CHECK_EQUAL(WorldPage::kMap, open.studio.world().tab());
}
