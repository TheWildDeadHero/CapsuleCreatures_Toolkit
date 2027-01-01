/// @file
/// See bench_form_part.h.
#include "battle_panels/logic/bench_form_part.h"

#include <cstdint>

#include "battle_panels/fields.h"
#include "battle_panels/logic/bench_panel.h"
#include "battles/battle_kinds.h"
#include "battles/bench/choice_texts.h"
#include "battles/bench/scenario_check.h"
#include "battles/bench/scenario_edits.h"
#include "battles/bench/scenario_words.h"
#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using namespace scenario_words;

constexpr const char* kDefault = "(default)";
constexpr const char* kStatedNone = "-";   ///< A cell that says "none" itself.
constexpr float kTextLines = 4;

std::optional<std::string> text_in(const json::Object* data, const char* key)
{
   const std::string* text = data != nullptr ? data->text(key) : nullptr;
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

bool is_on(const json::Object& data, const char* key)
{
   const bool* flag = data.get(key).flag();
   return flag != nullptr && *flag;
}

std::vector<json::Object> objects_of(const json::Array* list)
{
   std::vector<json::Object> found;

   for (size_t i = 0; list != nullptr && i < list->size(); i++)
   {
      const json::Object* one = (*list)[i].object();
      found.push_back(one != nullptr ? *one : json::Object());
   }

   return found;
}

std::vector<std::string> names_for(const BattleProject& battle, const std::string& key)
{
   if (key == "species" || key == "trait")
   {
      return battle.names(key == "trait" ? "traits" : key);
   }

   std::vector<std::string> names;

   if (key == "item" || key == "status")
   {
      names.emplace_back(kStatedNone);
      append(names, battle.names(key == "item" ? "items" : "statuses"));
   }

   return names;
}

/// A list of a scenario that is changed.
json::Array& edit_list(json::Object& data, const char* key)
{
   json::Array* list = data.edit_array(key);

   if (list == nullptr)
   {
      deny("the scenario has no ", key);
   }

   return *list;
}

json::Array& edit_members(json::Object& scenario, int party)
{
   return edit_list(*edit_list(scenario, kParties).edit(static_cast<size_t>(party)).edit_object(), kMembers);
}

} // namespace

BenchFormPart::BenchFormPart(BenchPanel& panel)
   : panel_(panel), parties_(panel, "parties"), members_(panel, "members"), pokes_(panel, "pokes")
{
}

void BenchFormPart::forget()
{
   parties_.pick(0);
   refused_.clear();
}

Node BenchFormPart::node(const BattleProject& battle, const json::Object& scenario)
{
   std::vector<std::string> problems = scenario_check::problems(scenario, &battle);
   const json::Array* choices = scenario.array(kChoices);
   const json::Array* answers = scenario.array(kAnswers);
   return nodes::column({
      problems.empty() ? std::nullopt
                       : std::optional(nodes::label(join(problems, "\n"), TextStyle::Error).with({.key = "problems"})),
      head(battle, scenario),
      parties(battle, scenario),
      members(battle, scenario),
      pokes(battle, scenario),
      text_node("Scripted choices (the last line repeats; none: the first usable move)", kChoices,
                choices != nullptr ? choice_texts::choices(*choices) : "", choice_texts::read_choices,
                "one turn per line: first | run | move 2 | move Strike @1 | switch 1 (several on a line, joined by |, "
                "are one per field position)"),
      text_node("Answers to effect requests", kAnswers, answers != nullptr ? choice_texts::answers(*answers) : "",
                choice_texts::read_answers, "in order: learn_move 0 | switch_target 1 | choice 2"),
      foot(scenario),
   });
}

Node BenchFormPart::head(const BattleProject& battle, const json::Object& scenario)
{
   const json::Object* field = scenario.child(kField);
   json::Value turns = field != nullptr ? field->get(kWeatherTurns) : json::Value();
   auto name_field = [this, &scenario](const std::string& label, const char* key)
   {
      return fields::text(label, scenario.get(key), [this, key, label](const std::optional<std::string>& text)
      {
         put("Scenario " + lowered(label), key, text ? json::Value(trimmed(*text)) : json::Value());
      });
   };
   return nodes::column({
      name_field("Name", "name"),
      name_field("Description", "description"),
      fields::row({
         fields::optional_choice("Format", battle.names("formats"), text_in(&scenario, kFormat),
                                 [this](const std::optional<std::string>& name)
         {
            put("Scenario format", kFormat, name ? json::Value(*name) : json::Value());
         }, kDefault),
         nodes::number("Seed", scenario.integer(kSeed, kDefaultSeed), 0, INT32_MAX,
                       [this](int64_t seed) { put("Scenario seed", kSeed, seed); }),
         nodes::check("No escape", is_on(scenario, kNoEscape), [this](bool ticked)
         {
            put("No escape", kNoEscape, ticked ? json::Value(true) : json::Value());
         }),
      }),
      nodes::check("Owner texts (the effect logic's texts, volatile and side events)", is_on(scenario, kOwnerTexts),
                   [this](bool ticked) { put("Owner texts", kOwnerTexts, ticked ? json::Value(true) : json::Value()); })
         .with({.tip = "The transcript shows the texts of the effect logic (text, volatile and side condition events); "
                       "off: the engine's default transcript"}),
      fields::row({
         fields::optional_choice("Weather", battle.names("weathers"), text_in(field, kWeather),
                                 [this](const std::optional<std::string>& name)
         {
            put_field("Field weather", kWeather, name ? json::Value(*name) : json::Value());
         }),
         fields::optional_number("turns", turns.whole(), {.least = 0, .most = battles::kU8Max, .usual = kDefault},
                                 [this](const std::optional<int64_t>& count)
         {
            put_field("Weather turns", kWeatherTurns, count.value_or(0) != 0 ? json::Value(*count) : json::Value());
         }),
      }),
   });
}

Node BenchFormPart::parties(const BattleProject& battle, const json::Object& scenario)
{
   RowActions actions;
   actions.add_text = "Add party";
   actions.add = [this]
   {
      panel_.change("Add party", [&](json::Object& data) { scenario_edits::add_party(panel_.project(), data); });
   };
   actions.remove = [this](int row)
   {
      panel_.change("Remove party", [&](json::Object& data)
      {
         edit_list(data, kParties).remove_at(static_cast<size_t>(row));
      });
   };
   return fields::group("Parties (a party of the data, or its own members)", {table(parties_, {
      .label = "Scenario parties",
      .columns = scenario_cells::parties(),
      .rows = objects_of(scenario.array(kParties)),
      .offers = [&battle](const ScenarioColumn& column)
      {
         if (column.key == "flags")
         {
            std::vector<std::string> flags = party_flags();
            flags.push_back(join(party_flags(), ", "));
            return flags;
         }

         return column.key == "controller" ? controllers()
            : column.key == kPartyData ? battle.names(battle_kinds::kParties) : std::vector<std::string>();
      },
      .put = [this](json::Object& data, int row, const json::Object& made)
      {
         scenario_edits::set_party(panel_.project(), data, row, made);
      },
   }, actions)});
}

Node BenchFormPart::members(const BattleProject& battle, const json::Object& scenario)
{
   const json::Array* all = scenario.array(kParties);
   std::optional<int> now = parties_.picked(all != nullptr ? count_of(*all) : 0);
   const json::Object* party = now ? scenario_edits::party_at(scenario, *now) : nullptr;

   if (party == nullptr)
   {
      return nodes::label("Members: pick a party");
   }

   bool is_own = !party->contains(kPartyData);
   int at = *now;
   std::string heading = is_own ? message("Members of party ", at, " (their own records)")
      : message("Members of party ", at, ": the data's ", battles::quote(party->get(kPartyData)),
                " (read only; clear \"Party of the data\" to give it its own)");
   RowActions actions;
   Put put;

   if (is_own)
   {
      actions.add_text = "Add member";
      actions.add = [this, at]
      {
         panel_.change("Add member", [&](json::Object& data)
         {
            scenario_edits::add_member(panel_.project(), data, at);
         });
      };
      actions.remove = [this, at](int row)
      {
         panel_.change("Remove member", [&](json::Object& data)
         {
            edit_members(data, at).remove_at(static_cast<size_t>(row));
         });
      };
      put = [at](json::Object& data, int row, const json::Object& made)
      {
         edit_members(data, at).edit(static_cast<size_t>(row)) = made;
      };
   }

   return fields::group(heading, {table(members_, {
      .label = "Party members",
      .columns = scenario_cells::members(),
      .rows = scenario_edits::members(battle, party),
      .offers = [&battle](const ScenarioColumn& column) { return names_for(battle, column.key); },
      .put = put,
   }, actions)}).with({.key = "party members"});
}

Node BenchFormPart::pokes(const BattleProject& battle, const json::Object& scenario)
{
   RowActions actions;
   actions.add_text = "Add poke";
   actions.add = [this]
   {
      panel_.change("Add poke", [](json::Object& data)
      {
         json::Object made;
         made.set("party", 0);
         made.set("member", 0);
         data.array_or_new(kPokes).add(made);
      });
   };
   actions.remove = [this](int row)
   {
      panel_.change("Remove poke", [&](json::Object& data)
      {
         json::Array& all = edit_list(data, kPokes);
         all.remove_at(static_cast<size_t>(row));

         if (all.empty())
         {
            data.remove(kPokes);
         }
      });
   };
   return fields::group("State pokes (battler values right after the start; empty: as it is)", {table(pokes_, {
      .label = "Battler pokes",
      .columns = scenario_cells::pokes(),
      .rows = objects_of(scenario.array(kPokes)),
      .offers = [&battle](const ScenarioColumn& column) { return names_for(battle, column.key); },
      .put = [](json::Object& data, int row, const json::Object& made)
      {
         edit_list(data, kPokes).edit(static_cast<size_t>(row)) = made;
      },
   }, actions)});
}

Node BenchFormPart::table(RowPart& part, const Table& table, RowActions actions)
{
   std::vector<std::vector<std::string>> texts = mapped(table.rows, [&](const json::Object& row)
   {
      return scenario_cells::texts(row, table.columns);
   });
   Columns columns;

   for (size_t i = 0; i < table.columns.size(); i++)
   {
      TableNode::Column column = {.title = table.columns[i].title};
      std::vector<std::string> offers = table.put ? table.offers(table.columns[i]) : std::vector<std::string>();

      if (!offers.empty())
      {
         // What a file says that the battle doesn't know can stay.
         append(offers, mapped(texts, [i](const std::vector<std::string>& row) { return row[i]; }));
         column.options = {""};
         append(column.options, without(distinct(offers), {""}));
      }

      column.is_text = table.put && offers.empty();
      columns.push_back(std::move(column));
   }

   if (table.put)
   {
      actions.commit = [this, label = table.label, rows = table.rows, &names = table.columns, put = table.put](
                          int row, int column, const std::string& text)
      {
         panel_.change(label, [&](json::Object& data)
         {
            const json::Object& old = at(rows, row);
            std::vector<std::string> cells = scenario_cells::texts(old, names);
            cells.at(static_cast<size_t>(column)) = text;
            put(data, row, scenario_cells::row(cells, names, old));
         });
      };
   }

   return part.node(std::move(columns), mapped(texts, [](const std::vector<std::string>& row)
   {
      return mapped(row, [](const std::string& text) { return TableNode::Cell{.text = text}; });
   }), actions);
}

Node BenchFormPart::foot(const json::Object& scenario)
{
   const json::Object* stop = scenario.child(kStop);
   std::vector<std::string> kinds = stop != nullptr ? stop->keys() : std::vector<std::string>();
   std::string kind = kinds.size() == 1 ? kinds.front() : kStopEnd;
   json::Value count = kinds.size() == 1 ? stop->get(kind) : json::Value(1);
   auto put_stop = [this](const std::string& name, const json::Value& number)
   {
      json::Object made;
      made.set(name, number);
      put("Stop condition", kStop, name == kStopEnd ? json::Value() : json::Value(made));
   };
   std::vector<Node> ticks = {nodes::label("Traces")};
   std::vector<std::string> ticked = traces_of(scenario);

   for (const std::string& name : traces())
   {
      ticks.push_back(nodes::check(name, contains(ticked, name), [this, name](bool is_on)
      {
         panel_.change("Scenario traces", [&](json::Object& data)
         {
            std::vector<std::string> before = traces_of(data);
            json::Object made;

            for (const std::string& one : traces())
            {
               if (one == name ? is_on : contains(before, one))
               {
                  made.set(one, true);
               }
            }

            data.remove(kTrace);

            if (!made.empty())
            {
               data.set(kTrace, made);
            }
         });
      }));
   }

   return nodes::column({
      fields::row({
         fields::choice("Stop", stop_kinds(), kind,
                        [put_stop, count](const std::string& name) { put_stop(name, count); }),
         kind == kStopEnd ? std::nullopt
            : std::optional(nodes::number("after", count.whole().value_or(1), 1, battles::kU16Max,
                                          [put_stop, kind](int64_t number) { put_stop(kind, number); })),
      }),
      fields::row(ticks),
   });
}

Node BenchFormPart::text_node(const std::string& heading, const std::string& key, const std::string& text, Reader read,
                              const std::string& hint)
{
   auto refused = refused_.find(key);
   bool is_refused = refused != refused_.end();
   return nodes::column({
      nodes::label(heading, TextStyle::Heading),
      fields::note(hint),
      nodes::lines(is_refused ? refused->second.first : text, [this, key, read](const std::string& given)
      {
         commit(key, given, read);
      }).with({.key = key, .height = kTextLines}),
      is_refused ? std::optional(nodes::label(refused->second.second, TextStyle::Error).with({.key = key + " problem"}))
                 : std::nullopt,
   });
}

void BenchFormPart::commit(const std::string& key, const std::string& text, Reader read)
{
   json::Array made;

   try
   {
      made = read(text);
      refused_.erase(key);
   }
   catch (const DocumentError& error)
   {
      refused_[key] = {text, error.what()};
      panel_.refresh();
      return;
   }

   put("Choices and answers", key, made.empty() ? json::Value() : json::Value(made));
}

void BenchFormPart::put(const std::string& label, const std::string& key, const json::Value& value)
{
   panel_.change(label, [&](json::Object& data) { battle_edits::put(data, key, value); });
}

void BenchFormPart::put_field(const std::string& label, const std::string& key, const json::Value& value)
{
   panel_.change(label, [&](json::Object& data)
   {
      json::Object& field = data.child_or_new(kField);
      battle_edits::put(field, key, value);

      if (field.empty())
      {
         data.remove(kField);
      }
   });
}

} // namespace jasper::battle_edits::views
