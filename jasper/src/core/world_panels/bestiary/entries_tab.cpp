/// @file
/// The Entries tab: what the bestiary numbers, with every parameter's values.
#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "errors.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;
namespace texts = bestiary_texts;
namespace words = bestiaries;

constexpr const char* kNone = "-";
constexpr int kKeyColumn = 1;
constexpr int kSpeciesColumn = 2;
constexpr int kFixedColumns = 3;   ///< Those before the parameters'.

bool is_saved(const json::Object& parameter)
{
   return parameter.get(words::kStorage).is(words::kSave);
}

/// What a parameter's cells choose from (empty: they take a text).
std::vector<std::string> options_of(const Bestiary& bestiary, const json::Object& parameter,
                                    const std::vector<std::string>& species)
{
   std::string kind = parameter.text_or(words::kKind, "");

   if (kind == words::kChoice)
   {
      return parameter.texts("choices");
   }

   if (kind == words::kSpecies)
   {
      return species;
   }

   std::vector<std::string> options;

   if (kind == words::kArea)
   {
      options.push_back(kNone);
      append(options, bestiary.area_names());
   }

   return options;
}

class EntriesTab : public BestiaryTab
{
public:
   explicit EntriesTab(BestiaryPanel& panel) : BestiaryTab(panel, "entries", "Entries")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      std::vector<std::string> keys = bestiary.entry_keys();
      chosen_ = contains(keys, chosen_) ? chosen_ : "";
      TableNode table = table_of(bestiary);
      table.selected = index_of(keys, chosen_);
      table.select = choose_row(keys, chosen_);
      table.commit = [this, keys](int row, int column, const std::string& text)
      {
         if (row >= 0 && row < count_of(keys))
         {
            commit(at(keys, row), column, text);
         }
      };
      std::vector<Node> buttons = {
         nodes::button("Add entry", [this] { add(); }).with({.tip = "A new entry after the chosen one"}),
         nodes::button("Remove", [this] { change_chosen("Remove entry", "entry", chosen_, edits::remove_entry); })
            .with({.tip = "Its values and its places in the dexes go"}),
      };
      append(buttons, movers("entry", [this](int by)
      {
         change_chosen("Move entry", "entry", chosen_, [&](Bestiary& changed, const std::string& key)
         {
            edits::move_entry(changed, key, by);
         });
      }, "Its number in the bestiary's order"));
      buttons.push_back(nodes::button("Fill from species", [this]
      {
         panel().change("Fill entries", [](Bestiary& changed) { edits::fill_entries(changed); });
      }).with({.tip = "An entry for every species of the battle data no entry has"}));

      return nodes::column({
         Node{std::move(table)}.with({.key = "entries",
                                      .tip = "Double-click a cell to edit it. A value in brackets is the parameter's "
                                             "default; save parameters get their values from play",
                                      .fills = true}),
         value_tools(bestiary),
         nodes::row(std::move(buttons)),
      }).with({.fills = true});
   }

private:
   static TableNode table_of(const Bestiary& bestiary)
   {
      std::vector<std::string> species = {kNone};

      try
      {
         append(species, bestiary.species_names());
      }
      catch (const StudioError&)
      {
         // The line under the tabs says what is wrong with the battle data.
      }

      TableNode table = {};
      table.columns = {{"#"}, {"Key", true}, {"Species", false, species}};
      std::vector<const json::Object*> parameters = bestiary.parameters();

      for (const json::Object* parameter : parameters)
      {
         std::vector<std::string> options = options_of(bestiary, *parameter, species);
         table.columns.push_back({message(parameter->text_or(words::kName, ""), " (",
                                          parameter->text_or(words::kKind, ""), ")"), options.empty(), options});
      }

      for (const json::Object* entry : bestiary.entries())
      {
         std::string key = entry->text_or(words::kKey, "");
         std::string named = entry->text_or(words::kSpecies, "");
         std::vector<TableNode::Cell>& row = table.rows.emplace_back();
         row = {{to_text(table.rows.size())}, {key}, {named.empty() ? kNone : named}};

         for (const json::Object* parameter : parameters)
         {
            std::string shown = texts::shown_value(bestiary, key, parameter->text_or(words::kName, ""));
            row.push_back(is_saved(*parameter) ? TableNode::Cell{.text = trimmed("(save) " + shown),
                                                                 .style = TextStyle::Muted, .is_fixed = true}
                                               : TableNode::Cell{.text = shown});
         }
      }

      return table;
   }

   /// What is done with one value of the chosen entry: a parameter, its flags, and the way back to its default.
   Node value_tools(const Bestiary& bestiary)
   {
      std::vector<std::string> names =
         names_in(kept(bestiary.parameters(), [](const json::Object* one) { return !is_saved(*one); }));

      if (chosen_.empty() || names.empty())
      {
         return nodes::row({nodes::label(names.empty() ? "" : "Choose an entry to change its flags or clear a value.",
                                         TextStyle::Muted)});
      }

      parameter_ = kept_choice(parameter_, names);
      const json::Object& parameter = bestiary.parameter(parameter_);
      std::optional<Node> flags;

      if (parameter.get(words::kKind).is(words::kFlags))
      {
         json::Value value = bestiary.value(chosen_, parameter_);
         value = value.is_null() ? parameter.get(words::kDefault) : value;
         flags = checks("flags", parameter.texts("flags"),
                        value.array() != nullptr ? value.array()->texts() : std::vector<std::string>(),
                        [this, key = chosen_, name = parameter_](const std::vector<std::string>& ticked)
         {
            set_value(key, name, json::Array::of(ticked));
         });
      }

      return nodes::row({
         nodes::choice(message("Value of ", chosen_), names, parameter_, [this](const std::string& name)
         {
            parameter_ = name;
            panel().refresh();
         }).with({.key = "value of"}),
         flags,
         nodes::button("Clear value", [this, key = chosen_, name = parameter_] { set_value(key, name, {}); })
            .with({.tip = "The chosen entry takes the parameter's default"}),
      });
   }

   void commit(const std::string& key, int column, const std::string& text)
   {
      if (column == kKeyColumn)
      {
         bool is_done = text != key && panel().change("Rename entry", [&](Bestiary& bestiary)
         {
            edits::set_entry(bestiary, key, text, {});
         });

         if (is_done && chosen_ == key)
         {
            chosen_ = trimmed(text);
            panel().refresh();
         }
      }
      else if (column == kSpeciesColumn)
      {
         bool is_none = text == kNone;
         panel().change("Entry species", [&](Bestiary& bestiary)
         {
            edits::set_entry(bestiary, key, {}, is_none ? edits::OptionalText() : text, is_none);
         });
      }
      else
      {
         commit_value(key, column - kFixedColumns, text);
      }
   }

   void commit_value(const std::string& key, int place, std::string text)
   {
      const Bestiary* bestiary = panel().current();
      std::vector<const json::Object*> parameters =
         bestiary != nullptr ? bestiary->parameters() : std::vector<const json::Object*>();

      if (place < 0 || place >= count_of(parameters))
      {
         return;
      }

      json::Object parameter = *at(parameters, place);
      std::string name = parameter.text_or(words::kName, "");
      std::string kind = parameter.text_or(words::kKind, "");

      // A default is shown in brackets; typing inside them means the value.
      bool shows_default = bestiary->value(key, name).is_null() && !parameter.get(words::kDefault).is_null();

      if (shows_default && text.size() > 1 && text.starts_with('(') && text.ends_with(')'))
      {
         text = text.substr(1, text.size() - std::string("()").size());
      }

      if ((kind == words::kSpecies || kind == words::kArea) && text == kNone)
      {
         set_value(key, name, {});
         return;
      }

      panel().change(message(key, " ", name), [&](Bestiary& changed)
      {
         edits::set_value(changed, key, name, texts::parse_value(parameter, text));
      });
   }

   void set_value(const std::string& key, const std::string& parameter, const json::Value& value)
   {
      panel().change(message(key, " ", parameter),
                     [&](Bestiary& bestiary) { edits::set_value(bestiary, key, parameter, value); });
   }

   void add()
   {
      panel().ask("Add entry", "Key of the new entry", "", [this](const std::string& key)
      {
         panel().change("Add entry", [&](Bestiary& bestiary)
         {
            int after = index_of(bestiary.entry_keys(), chosen_);
            edits::add_entry(bestiary, key, {}, after < 0 ? edits::Place() : after + 1);
         });
      });
   }

   std::string chosen_;
   std::string parameter_;   ///< The one whose value is changed below the table.
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::entries(BestiaryPanel& panel)
{
   return std::make_unique<EntriesTab>(panel);
}

} // namespace jasper
