/// @file
/// The tables of the Encounters tab and their entries: see encounters_panel.h.
#include <algorithm>
#include <format>
#include <set>

#include "compilers/encounter_compiler.h"
#include "documents/document.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "world_edits/encounter_words.h"
#include "world_panels/encounters_panel.h"

namespace jasper
{

namespace
{

/// @name Widths, in characters
///@{
constexpr float kNumberWidth = 8;
constexpr float kShareWidth = 8;
///@}

constexpr size_t kMostProblems = 8;
constexpr double kPercent = 100;

/// @name A new entry's fields
///@{
constexpr int kNewLevel = 5;
constexpr int kNewWeight = 10;
///@}

/// A column of the entries, with the field it shows.
struct EntryColumn
{
   const char* title;
   const char* field;   ///< Empty: it can't be changed.
};

constexpr std::array<EntryColumn, 7> kColumns = {{{"Species", "species"}, {"Levels", "levels"}, {"Weight", "weight"},
                                                  {"Requires", "requires"}, {"Excludes", "excludes"},
                                                  {"Modifiers", "modifiers"}, {"Share", ""}}};

constexpr const char* kRateTip =
   "Odds that a step (or a script's roll) starts an encounter: \"1/10\", \"12.5%\", 1 = always. Empty on a table that "
   "uses a shared one: the shared table's";
constexpr const char* kEntriesTip =
   "Levels: 5 or 3-5. Requires and Excludes: conditions (a, b). Modifiers: \"rain x0, night x2\". Share: how often the "
   "entry comes up under the conditions ticked below";

/// A field's value from the text typed into its cell.
json::Value typed_field(std::string_view field, const std::string& text)
{
   if (field == "species")
   {
      return text;
   }

   if (field == "levels")
   {
      return encounter_words::typed_levels(text);
   }

   if (field == "weight")
   {
      return encounter_words::typed_weight(text);
   }

   if (field == "modifiers")
   {
      return encounter_words::typed_modifiers(text);
   }

   json::Array names;

   for (const std::string& part : split(text, ','))
   {
      if (std::string name = trimmed(part); !name.empty())
      {
         names.add(name);
      }
   }

   return names;
}

/// A label in a column of a table with a fixed width where it holds numbers.
TableNode::Column plain_column(const std::string& title, bool is_number)
{
   return {.title = title, .width = is_number ? kNumberWidth : 0};
}

} // namespace

// -- tables -----------------------------------------------------------------------------------------------------------

Node EncountersPanel::tables_view()
{
   std::string title = shows_shared_ ? "Shared tables" : "Map " + (map_name().empty() ? "-" : map_name());
   std::string none = shows_shared_ ? "none yet; Add shared table... creates their file"
                                    : "no encounter file yet; Add table creates one";
   const Document* shown = file();

   return nodes::column({
      nodes::label(title + ": " + (shown != nullptr ? shown->path().filename().string() : none)),
      table_list(),
      shows_shared_ ? shared_buttons() : map_buttons(),
      properties(),
   });
}

std::vector<TableNode::Cell> EncountersPanel::table_row(const json::Object& table, int cell_count) const
{
   encounter_edits::Rolled rolled = encounter_edits::resolved(world(), table);
   std::string odds = encounter_words::describe_rate(rolled.rate);
   std::string count = to_text(rolled.entries.size());

   if (shows_shared_)
   {
      return {{json::words(table.get("name"))}, {odds}, {count}};
   }

   bool is_linked = table.contains(encounter_edits::kTable);
   std::string shared = is_linked ? " (shared " + json::words(table.get(encounter_edits::kTable)) + ")" : "";
   return {{json::words(table.get("slot"))}, {json::words(table.get("method"))}, {encounter_edits::label(table)},
           {odds}, {count + shared}, {to_text(cell_count)}};
}

Node EncountersPanel::table_list()
{
   const Document* shown = map();
   auto cells = shows_shared_ || shown == nullptr ? std::map<int, std::vector<Cell>>()
                                                  : encounter_words::cells(shown->data());
   TableNode list;
   list.selected = chosen() ? table_ : -1;
   list.columns = shows_shared_ ? std::vector{plain_column("Name", false), plain_column("Rate", false),
                                              plain_column("Entries", false)}
                                : std::vector{plain_column("Slot", true), plain_column("Method", false),
                                              plain_column("Label", false), plain_column("Rate", false),
                                              plain_column("Entries", false), plain_column("Cells", true)};

   for (const json::Object* table : tables())
   {
      auto here = cells.find(static_cast<int>(table->integer("slot", -1)));
      list.rows.push_back(table_row(*table, here != cells.end() ? static_cast<int>(here->second.size()) : 0));
   }

   list.select = [this](int row)
   {
      if (row >= 0)
      {
         table_ = row;
         entry_ = -1;
         refresh();
      }
   };

   return Node{std::move(list)}.with({.key = kTables, .fills = true});
}

Node EncountersPanel::map_buttons()
{
   std::optional<json::Object> table = chosen();
   bool has_map = map() != nullptr;

   auto unlink = [this]
   {
      change_table("Copy shared table", [this](json::Object& file, int index)
      {
         encounter_edits::unlink(world(), file, index);
      });
   };

   auto show_on_map = [this]
   {
      if (on_show_map)
      {
         on_show_map(map_name());
      }
   };

   return nodes::column({
      nodes::row({
         nodes::button("Add table", [this] { add_table(); })
            .with({.tip = "A table for the first slot without one", .enabled = has_map}),
         nodes::button("Remove", [this] { remove_table(); })
            .with({.key = kRemoveTable, .enabled = table.has_value()}),
         nodes::button("Show on map", show_on_map)
            .with({.tip = "Open this map in the Map tab", .enabled = has_map}),
      }),
      nodes::row({
         nodes::button("Use shared...", [this] { link(); })
            .with({.tip = "Roll a shared table's entries instead", .enabled = table.has_value()}),
         nodes::button("Copy shared here", unlink)
            .with({.tip = "Copy the shared table's entries into this table, to change them here",
                   .enabled = table && table->contains(encounter_edits::kTable)}),
      }),
   });
}

Node EncountersPanel::shared_buttons()
{
   bool has_table = chosen().has_value();

   return nodes::row({
      nodes::button("Add shared table...", [this] { add_shared(); }),
      nodes::button("Rename...", [this] { rename_shared(); })
         .with({.tip = "Renames it in every map using it", .enabled = has_table}),
      nodes::button("Remove", [this] { remove_shared(); })
         .with({.key = kRemoveTable, .tip = "Only when no map uses it", .enabled = has_table}),
   });
}

Node EncountersPanel::properties()
{
   constexpr const char* kLabel = "Encounter table";
   std::optional<json::Object> picked = chosen();
   json::Object table = picked.value_or(json::Object());
   bool is_own = picked && !shows_shared_;
   std::vector<Node> fields;

   auto change = [this](const encounter_edits::TableChange& changed)
   {
      change_table(kLabel, [&](json::Object& file, int index) { encounter_edits::set_table(file, index, changed); });
   };

   if (!shows_shared_)
   {
      fields.push_back(nodes::number("Slot", table.integer("slot", 0), 0, encounter_compiler::kMaxSlots - 1,
                                     [change](int64_t slot) { change({.slot = slot}); })
         .with({.tip = "Encounter cells of this slot use this table (paint them with the Encounters tool of the Map "
                       "tab)", .enabled = is_own}));
      fields.push_back(nodes::choice("Method", encounter_edits::method_names(data()), table.text_or("method", ""),
                                     [change](const std::string& name) { change({.method = name}); })
         .with({.enabled = is_own}));
      fields.push_back(nodes::text("Label", encounter_edits::label(table),
                                   [change](const std::string& text) { change({.label = trimmed(text)}); })
         .with({.tip = "Only shown here", .enabled = is_own}));
   }

   std::string odds = picked ? encounter_words::describe_rate(encounter_edits::resolved(world(), table).rate) : "";
   fields.push_back(nodes::row({
      nodes::text("Rate", encounter_words::rate_text(table.get("rate")),
                  [this](const std::string& text) { set_rate(trimmed(text)); })
         .with({.tip = kRateTip, .enabled = picked.has_value(), .fills = true}),
      nodes::label(odds, TextStyle::Muted),
   }));

   if (table.contains(encounter_edits::kTable))
   {
      fields.push_back(nodes::label(message("Its entries are the shared table ",
                                            json::words(table.get(encounter_edits::kTable)), "'s."),
                                    TextStyle::Muted));
   }

   return nodes::column(std::move(fields));
}

bool EncountersPanel::change_table(const std::string& label, const TableWork& work)
{
   Document* shown = file();
   int index = table_;
   return shown != nullptr && change(label, *shown, [&](json::Object& file) { work(file, index); });
}

void EncountersPanel::set_rate(const std::string& text)
{
   change_table("Encounter table", [&](json::Object& file, int index)
   {
      if (shows_shared_)
      {
         encounter_edits::set_shared_rate(file, index, text);
      }
      else
      {
         encounter_edits::set_table(file, index, {.rate = text.empty() ? json::Value() : json::Value(text)});
      }
   });
}

void EncountersPanel::add_table()
{
   std::string name = map_name();
   Document* shown = map();
   std::vector<std::string> methods = encounter_edits::method_names(data());

   if (shown == nullptr)
   {
      return;
   }

   std::string first = methods.empty() ? encounter_compiler::kStep : methods.front();
   std::string method = chosen().value_or(json::Object()).text_or("method", first);
   std::set<int64_t> used;
   std::vector<int> slots;

   for (const json::Object* table : tables())
   {
      if (table->get("method").is(method))
      {
         used.insert(table->integer("slot", -1));
      }
   }

   // Slots that have encounter cells first.
   for (const auto& [slot, cells] : encounter_words::cells(shown->data()))
   {
      slots.push_back(slot);
   }

   for (int slot = 0; slot < encounter_compiler::kMaxSlots; slot++)
   {
      slots.push_back(slot);
   }

   auto slot = std::ranges::find_if(slots, [&](int one) { return !used.contains(one); });

   if (slot == slots.end())
   {
      say(message("Every slot has a ", method, " table"));
      return;
   }

   add_to_file("Add table", [&]() -> Document& { return encounter_edits::file_or_new(world(), name); },
               [&](json::Object& file) { return encounter_edits::add_table(file, *slot, method); });
}

void EncountersPanel::add_to_file(const std::string& label, const std::function<Document&()>& find,
                                  const AddTable& add)
{
   Document* changed = nullptr;
   int added = 0;

   bool is_done = attempt(label, [&]
   {
      EditGroup::run([&]
      {
         Document& file = find();
         file.edit(label, [&] { added = add(file.edit_data()); });
         changed = &file;
      });
   });

   if (is_done)
   {
      table_ = added;
      entry_ = -1;

      // Undo takes this step back from here on.
      edit(label, *changed, [] {});
      refresh();
   }
}

void EncountersPanel::remove_table()
{
   if (change_table("Remove table", encounter_edits::remove_table))
   {
      entry_ = -1;
      refresh();
   }
}

void EncountersPanel::link()
{
   std::vector<std::string> names;

   if (!attempt("Use shared table", [&] { names = encounter_edits::shared_names(world()); }))
   {
      return;
   }

   if (names.empty())
   {
      say("Add shared tables first: choose Shared tables in the list");
      return;
   }

   auto name = std::make_shared<std::string>(names.front());
   bool has_entries = !chosen().value_or(json::Object()).objects(encounter_edits::kEntries).empty();

   auto form = std::make_shared<FormPanel>([name, names, has_entries](const FormPanel& panel)
   {
      return nodes::column({
         nodes::choice("Shared table", names, *name, [name, &panel](const std::string& picked)
         {
            *name = picked;
            panel.refresh();
         }),
         has_entries ? std::optional(nodes::label("It replaces this table's own entries. Undo brings them back.",
                                                  TextStyle::Warning))
                     : std::nullopt,
      });
   });

   show_form("Use shared table", form, "Use", [this, name]
   {
      entry_ = -1;
      change_table("Use shared table", [&](json::Object& file, int index)
      {
         encounter_edits::link(file, index, *name);
      });
   });
}

void EncountersPanel::add_shared()
{
   ask_text("Add shared table", "Name, by which maps use it", "", [this](const std::string& name)
   {
      add_to_file("Add shared table", [&]() -> Document& { return encounter_edits::shared_file_or_new(world()); },
                  [&](json::Object& file) { return encounter_edits::add_shared(file, name); });
   });
}

void EncountersPanel::rename_shared()
{
   std::string old_name = chosen().value_or(json::Object()).text_or("name", "");

   ask_text("Rename shared table", "New name for " + old_name, old_name, [this, old_name](const std::string& name)
   {
      if (Document* shown = file(); shown != nullptr && name != old_name)
      {
         edit("Rename shared table", *shown, [&]
         {
            encounter_edits::rename(world(), Named::Shared, old_name, name);
         });
      }
   });
}

void EncountersPanel::remove_shared()
{
   std::string name = chosen().value_or(json::Object()).text_or("name", "");

   if (Document* shown = file())
   {
      edit("Remove shared table", *shown, [&] { encounter_edits::remove(world(), Named::Shared, name); });
   }
}

// -- entries ----------------------------------------------------------------------------------------------------------

Node EncountersPanel::entries_view(const std::vector<std::string>& conditions)
{
   std::optional<json::Object> table = chosen();
   bool can_change = table && !table->contains(encounter_edits::kTable);
   int count = can_change ? static_cast<int>(table->objects(encounter_edits::kEntries).size()) : 0;
   entry_ = entry_ < count ? entry_ : -1;
   std::vector<Node> checks = {nodes::label("Shares with:")};

   for (const std::string& name : conditions)
   {
      checks.push_back(nodes::check(name, active_.contains(name), [this, name](bool is_on)
      {
         active_.erase(name);

         if (is_on)
         {
            active_.insert(name);
         }

         refresh();
      }).with({.key = "preview " + name}));
   }

   std::vector<std::string> found = found_problems();
   size_t more = found.size() - std::min(found.size(), kMostProblems);
   found.resize(found.size() - more);

   return nodes::column({
      nodes::label("Entries"),
      entry_list(can_change),
      nodes::row({
         nodes::button("Add entry", [this] { add_entry(); }).with({.enabled = can_change}),
         nodes::button("Remove", [this] { remove_entry(); }).with({.key = kRemoveEntry, .enabled = entry_ >= 0}),
         nodes::button("Up", [this] { move_entry(-1); }).with({.enabled = entry_ > 0}),
         nodes::button("Down", [this] { move_entry(1); }).with({.enabled = entry_ >= 0 && entry_ + 1 < count}),
      }),
      conditions.empty() ? std::nullopt : std::optional(nodes::row(std::move(checks))),
      problem_list(found, "No encounter problems."),
      more > 0 ? std::optional(nodes::label(message("... and ", more, " more"), TextStyle::Muted)) : std::nullopt,
   });
}

Node EncountersPanel::entry_list(bool can_change)
{
   std::optional<json::Object> table = chosen();
   std::vector<json::Object> entries;

   if (table)
   {
      entries = encounter_edits::resolved(world(), *table).entries;
   }

   std::vector<double> shares = encounter_words::shares(entries, active_);
   std::vector<std::string> offered = species().known.names;
   TableNode list;

   for (size_t i = 0; i < entries.size(); i++)
   {
      const json::Object& entry = entries[i];
      std::string name = json::words(entry.get("species"));

      // Species the battle data does not have stay in the list, so an entry shows its own.
      if (!offered.empty() && !contains(offered, name))
      {
         offered.push_back(name);
      }

      list.rows.push_back({{name}, {encounter_words::levels_text(entry.get("levels"))},
                           {json::words(entry.get("weight"))}, {join(entry.texts("requires"), ", ")},
                           {join(entry.texts("excludes"), ", ")},
                           {encounter_words::modifiers_text(entry.get("modifiers"))},
                           {std::format("{:.1f}%", shares[i] * kPercent)}});
   }

   for (const EntryColumn& column : kColumns)
   {
      std::string_view field = column.field;
      bool is_fixed = !can_change || field.empty();
      bool is_picked = !is_fixed && field == "species" && !offered.empty();
      bool is_number = field == "levels" || field == "weight";
      list.columns.push_back({.title = column.title, .is_text = !is_fixed && !is_picked,
                              .options = is_picked ? offered : std::vector<std::string>(),
                              .width = is_number ? kNumberWidth : field.empty() ? kShareWidth : 0});
   }

   list.selected = entry_;

   list.select = [this, can_change](int row)
   {
      entry_ = can_change ? row : -1;
      refresh();
   };

   list.commit = [this](int row, int column, const std::string& text) { set_entry(row, column, trimmed(text)); };
   return Node{std::move(list)}.with({.key = kEntries, .tip = kEntriesTip, .fills = true});
}

void EncountersPanel::set_entry(int row, int column, const std::string& text)
{
   const EntryColumn& changed = kColumns.at(static_cast<size_t>(column));

   change_table(changed.title, [&](json::Object& file, int index)
   {
      encounter_edits::set_entry(file, index, row, {{changed.field, typed_field(changed.field, text)}});
   });
}

void EncountersPanel::add_entry()
{
   const std::vector<std::string>& names = species().known.names;

   if (names.empty())
   {
      say("Name the world's battle data first (Battle data...): entries name its species");
      return;
   }

   std::string first = names.front();

   if (change_table("Add entry", [&](json::Object& file, int index)
   {
      entry_ = encounter_edits::add_entry(file, index, first, kNewLevel, kNewWeight);
   }))
   {
      refresh();
   }
}

void EncountersPanel::remove_entry()
{
   int number = entry_;
   change_table("Remove entry", [&](json::Object& file, int index)
   {
      encounter_edits::remove_entry(file, index, number);
   });
}

void EncountersPanel::move_entry(int delta)
{
   int number = entry_;

   if (change_table("Move entry", [&](json::Object& file, int index)
   {
      entry_ = encounter_edits::move_entry(file, index, number, delta);
   }))
   {
      refresh();
   }
}

// -- problems ---------------------------------------------------------------------------------------------------------

std::vector<std::string> EncountersPanel::found_problems()
{
   std::optional<std::string> name = shows_shared_ || map_name().empty() ? std::nullopt : std::optional(map_name());
   std::string state = name.value_or(kShared) + "|" + world().state();
   std::vector<std::string> found;

   if (checked_ != state)
   {
      checked_ = state;
      error_ = encounter_words::error(world(), name);
   }

   if (error_)
   {
      found.push_back("error: " + *error_);
   }

   // Files that can't be read are told by the compiler's words.
   std::vector<std::string> odd;

   try
   {
      odd = name ? encounter_words::problems(world(), *name) : encounter_words::shared_problems(world());
   }
   catch (const StudioError&)
   {
   }

   found.insert(found.end(), odd.begin(), odd.end());
   return found;
}

} // namespace jasper
