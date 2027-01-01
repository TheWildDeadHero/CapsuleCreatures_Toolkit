/// @file
/// The Species panel: what a creature is, learns, holds and becomes.
#include <algorithm>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/content/forms_part.h"
#include "battle_panels/content/transforms_part.h"
#include "battle_panels/entry_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/names_part.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/content/growth_edits.h"
#include "battles/content/learnsets.h"
#include "battles/content/unowned_item_edits.h"
#include "battles/previews/growth_values.h"
#include "battles/structure/chart.h"
#include "battles/structure/level_rules.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/passive_slots.h"
#include "battles/structure/record.h"
#include "battles/structure/species_fields.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kBase = "base";
constexpr const char* kTypes = "types";
constexpr const char* kPassives = "passives";
constexpr const char* kGrowth = "growth";
constexpr const char* kCombineMoves = "combine_moves";

/// The ids of the tabs.
constexpr const char* kDetails = "details";
constexpr const char* kMoves = "moves";
constexpr const char* kItems = "items";
constexpr const char* kTransforms = "transforms";
constexpr const char* kForms = "forms";
constexpr const char* kYields = "yields";

constexpr const char* kPercentTip =
   "the chance an unowned creature holds the item: a percentage or a fraction";
constexpr const char* kNewChance = "5%";

/// Inputs of the stat formulas a creature has one of for each stat.
constexpr const char* kGene = "gene";
constexpr const char* kTraining = "training";
constexpr const char* kAwaken = "awaken";

using LearnRows = std::vector<std::pair<int64_t, std::string>>;

std::string label_of(const StatRow& stat)
{
   return stat.shorter && !trimmed(*stat.shorter).empty() ? *stat.shorter : stat.label;
}

json::Array learned(const LearnRows& rows)
{
   json::Array made;

   for (const auto& [level, move] : rows)
   {
      made.add(json::Array{level, move});
   }

   return made;
}

std::string eggs_text(const BattleProject& battle, const std::vector<FieldValue>& values)
{
   std::optional<OrderedMap<std::string>> egg = nurseries::egg_row(battle);

   if (!egg)
   {
      return "no eggs (Structure > Nursery)";
   }

   int64_t cycles = 0;

   for (const FieldValue& one : values)
   {
      if (one.field.name == egg->at("cycles_field"))
      {
         cycles = one.value.whole().value_or(0);
      }
   }

   std::vector<std::pair<std::string, int64_t>> methods = nurseries::egg_methods(battle);
   std::string steps = methods.empty() ? "no method delivers eggs" : names_joined(methods, [&](const auto& one)
   {
      return message(one.first, ": ", one.second * cycles, " steps");
   });
   const std::string& sprite = egg->at("sprite");
   bool has_own_look = !egg->at("sprite_field").empty();
   return message("an egg hatches after ", steps, has_own_look ? "" : "; every egg shows ",
                  has_own_look ? "" : sprite.empty() ? "the game's own egg drawing" : sprite);
}

class SpeciesPanel : public EntryPanel
{
public:
   explicit SpeciesPanel(BattlePage& page)
      : EntryPanel(page, "species", "Species", battle_kinds::kSpecies), learnset_(*this, "learnset"),
        unowned_(*this, "unowned items"), teachable_(*this, "teachable move"), combine_moves_(*this, "combine move"),
        transforms_(*this), forms_(*this)
   {
   }

protected:
   Node form(BattleProject& battle, const std::string& name, const json::Object& entry) override
   {
      std::vector<TabsNode::Tab> tabs = {{kDetails, "Details"},
                                         {kMoves, word("move", true)},
                                         {kItems, "Held items"},
                                         {kTransforms, "Transformations"},
                                         {kForms, "Forms"},
                                         {kYields, "Yields"}};
      return nodes::tabs(std::move(tabs), tab_, shown(battle, name, entry).with({.key = tab_}), keeps(tab_))
         .with({.key = "species tabs", .fills = true});
   }

private:
   Node shown(const BattleProject& battle, const std::string& name, const json::Object& entry)
   {
      if (tab_ == kMoves)
      {
         return moves(battle, name, entry);
      }

      if (tab_ == kItems)
      {
         return held(battle, name);
      }

      if (tab_ == kTransforms)
      {
         return transforms_.node(battle, name);
      }

      if (tab_ == kForms)
      {
         return forms_.node(battle, name);
      }

      return tab_ == kYields ? yields(battle, name) : details(battle, name, entry);
   }

   Node details(const BattleProject& battle, const std::string& name, const json::Object& entry)
   {
      auto sprite = [this](const std::string& key)
      {
         return [this, key](const std::optional<std::string>& file)
         {
            set(key, file ? json::Value(trimmed(*file)) : json::Value());
         };
      };
      const std::string* growth = entry.text(kGrowth);
      return nodes::column({
         types(battle, entry),
         bases(battle, name, entry),
         passives(battle, entry),
         species_fields(battle, name),
         fields::row({
            fields::choice(word("growth"), battle.growth_names(),
                           growth != nullptr ? std::optional(*growth) : std::nullopt,
                           [this](const std::string& curve) { set(kGrowth, curve); }),
            nodes::number(word("exp") + " yield", entry.integer("exp_yield", 0), 0, battles::kU16Max,
                          [this](int64_t amount) { set("exp_yield", amount); }),
         }),
         fields::row({
            fields::text("Front sprite", entry.get("front"), sprite("front")),
            fields::text("Back sprite", entry.get("back"), sprite("back")),
         }),
      });
   }

   Node types(const BattleProject& battle, const json::Object& entry)
   {
      std::vector<std::string> names = battle.names(battle_kinds::kTypes);
      std::vector<std::string> own = entry.texts(kTypes);
      int64_t wanted = std::max(chart::options(battle).types_per_species, static_cast<int64_t>(own.size()));
      size_t most = static_cast<size_t>(std::clamp<int64_t>(wanted, 1, chart::kMaxTypes));
      std::vector<Node> choices;

      for (size_t i = 0; i < most; i++)
      {
         auto put = [this, own, i](const std::optional<std::string>& type)
         {
            std::vector<std::string> all = own;
            all.resize(std::max(all.size(), i + 1));
            all[i] = type.value_or("");
            set(kTypes, json::Array::of(kept(all, [](const std::string& one) { return !one.empty(); })), "Set types");
         };
         std::optional<std::string> now = i < own.size() ? std::optional(own[i]) : std::nullopt;
         std::string label = i == 0 ? word("type") : message(word("type"), " ", i + 1);
         choices.push_back(i == 0 ? fields::choice(label, names, now, put)
                                  : fields::optional_choice(label, names, now, put));
      }

      return fields::row(choices);
   }

   Node bases(const BattleProject& battle, const std::string& name, const json::Object& entry)
   {
      std::vector<StatRow> stats = stats::rows(battle);
      const json::Array* stated = entry.array(kBase);
      json::Array values;
      std::vector<Node> numbers;

      for (size_t i = 0; i < stats.size(); i++)
      {
         values.add(stated != nullptr && i < stated->size() ? (*stated)[i] : json::Value(1));
      }

      for (size_t i = 0; i < stats.size(); i++)
      {
         numbers.push_back(nodes::number(label_of(stats[i]), values[i].whole().value_or(1), 1, battles::kU16Max,
                                         [this, values, i](int64_t value)
         {
            json::Array all = values;
            all.edit(i) = value;
            set(kBase, all, "Set base stats");
         }));
      }

      return fields::group("Base " + word("stat", true), {fields::row(numbers), preview(battle, name, stats)});
   }

   Node preview(const BattleProject& battle, const std::string& name, const std::vector<StatRow>& stats)
   {
      int64_t most = level_rules::most(battle);
      int64_t level = std::min(preview_level_.value_or(most), most);
      std::vector<std::pair<std::string, int64_t>> offered = record::stat_inputs(battle);
      std::vector<Node> parts = {
         nodes::number(message(word("stat", true), " at ", word("level")), level, 1, most, [this](int64_t value)
         {
            preview_level_ = value;
            refresh();
         }),
      };

      for (const auto& [input, highest] : offered)
      {
         parts.push_back(nodes::number(input, std::min(inputs_[input], highest), 0, highest,
                                       [this, key = input](int64_t value)
         {
            inputs_[key] = value;
            refresh();
         }));
      }

      parts.push_back(nodes::label(preview_text(battle, name, stats, level)).with({.key = "preview"}));
      return fields::row(parts);
   }

   std::string preview_text(const BattleProject& battle, const std::string& name, const std::vector<StatRow>& stats,
                            int64_t level) const
   {
      std::map<std::string, std::vector<int64_t>> given;

      for (const auto& [input, highest] : record::stat_inputs(battle))
      {
         given[input] = std::vector<int64_t>(stats.size(), std::min(inputs_.at(input), highest));
      }

      try
      {
         std::vector<int64_t> values = growth_values::stats_of(*battle.compiled(), {
            .species = name, .level = level, .genes = given[kGene], .training = given[kTraining],
            .awaken = given[kAwaken],
         });
         std::vector<std::string> texts;

         for (size_t i = 0; i < std::min(stats.size(), values.size()); i++)
         {
            texts.push_back(message(label_of(stats[i]), " ", values[i]));
         }

         return join(texts, "  ");
      }
      catch (const StudioError& error)
      {
         return message("(", error.what(), ")");
      }
   }

   Node passives(const BattleProject& battle, const json::Object& entry)
   {
      std::vector<std::string> slots = passive_slots::names(battle);
      std::vector<std::string> names = battle.names(battle_kinds::kPassives);
      const json::Array* stated = entry.array(kPassives);
      std::vector<json::Value> own(slots.size());
      std::vector<Node> choices;

      for (size_t i = 0; stated != nullptr && i < std::min(own.size(), stated->size()); i++)
      {
         own[i] = (*stated)[i];
      }

      for (size_t i = 0; i < slots.size(); i++)
      {
         std::string label = slots.size() == 1 ? word("passive") : message(word("passive"), ": ", slots[i]);
         std::optional<std::string> now = own[i].text() != nullptr ? std::optional(*own[i].text()) : std::nullopt;
         choices.push_back(fields::optional_choice(label, names, now,
                                                   [this, own, i](const std::optional<std::string>& passive)
         {
            std::vector<json::Value> all = own;
            all[i] = passive ? json::Value(*passive) : json::Value();

            while (!all.empty() && all.back().is_null())
            {
               all.pop_back();
            }

            set(kPassives, json::Array(all), "Set " + word("passive", true));
         }).with({.tip = message("the passive of the slot ", json::repr(slots[i]), " (Structure > Passive slots)")}));
      }

      return fields::row(choices);
   }

   Node species_fields(const BattleProject& battle, const std::string& name)
   {
      std::vector<FieldValue> values = battle_edits::species_fields::values_of(battle, name);
      return fields::group("Species fields", {
         values.empty() ? fields::note("none (Structure > Species fields)")
                        : fields::row(mapped(values, [&](const FieldValue& one) { return field(name, one); })),
         fields::note(eggs_text(battle, values)),
      });
   }

   Node field(const std::string& name, const FieldValue& one)
   {
      std::string tip = message("species.", one.field.name, ": 0-", one.field.max());

      if (!one.is_own)
      {
         tip += message(" (the field's default ", fields::shown(one.field.usual), ")");
      }

      auto put = [this, name, key = one.field.name](const json::Value& value)
      {
         edit("Set species field", [&] { battle_edits::species_fields::set_value(project(), name, key, value); });
      };
      std::optional<int64_t> number = one.value.whole();

      if (one.field.values.empty())
      {
         return nodes::number(one.field.name, number.value_or(0), 0, one.field.max(),
                              [put](int64_t value) { put(value); }).with({.tip = tip});
      }

      std::optional<std::string> now = one.value.text() != nullptr ? std::optional(*one.value.text()) : std::nullopt;

      if (number && *number >= 0 && *number < static_cast<int64_t>(one.field.values.size()))
      {
         now = one.field.values[static_cast<size_t>(*number)];
      }

      return fields::choice(one.field.name, one.field.values, now, [put](const std::string& value) { put(value); })
         .with({.tip = tip});
   }

   Node moves(const BattleProject& battle, const std::string& name, const json::Object& entry)
   {
      LearnRows rows = learnsets::of(entry);
      std::vector<std::string> all = battle.names(battle_kinds::kMoves);
      int64_t most = level_rules::most(battle);

      RowActions actions;
      actions.commit = [this, rows](int row, int column, const std::string& text)
      {
         change_learned(rows, row, column, text);
      };
      actions.add = [this, name, all, level = std::clamp<int64_t>(rows.empty() ? 1 : rows.back().first, 1, most)]
      {
         ask_one("Learn move", word("move"), all, [this, name, level](const std::string& move)
         {
            edit("Learn move", [&] { learnsets::learn(project(), name, level, move); });
         });
      };
      actions.remove = [this, rows](int row)
      {
         LearnRows now = rows;
         now.erase(now.begin() + row);
         set(learnsets::kKey, learned(now), "Remove learnset rows");
      };

      std::vector<std::string> teachable = learnsets::teachable(battle, name).value_or(std::vector<std::string>{});
      return nodes::column({
         nodes::label("Learnset"),
         learnset_.node({{.title = word("level"), .is_text = true}, {.title = word("move"), .options = all}},
                        mapped(rows, [](const auto& one)
         {
            return Cells{{std::to_string(one.first)}, {one.second}};
         }), actions),
         nodes::row({
            nodes::column({
               teachable_.node("Teachable", teachable, all, [this, name](const std::vector<std::string>& wanted)
               {
                  change_teachable(name, wanted);
               }, {.is_ordered = false}),
               teachable.empty() ? std::optional(fields::note("(none listed: any move while no species lists any)"))
                                 : std::nullopt,
            }).with({.fills = true}),
            nodes::column({
               combine_moves_.node("Combine moves", entry.texts(kCombineMoves), all,
                                   [this](const std::vector<std::string>& wanted)
               {
                  set(kCombineMoves, wanted.empty() ? json::Value() : json::Value(json::Array::of(wanted)),
                      "Set combine moves");
               }),
               fields::note("Moves a combination may teach a result of this species (Structure > Combination: a "
                            "method's combine_moves source)."),
            }).with({.fills = true}),
         }),
      });
   }

   void change_teachable(const std::string& name, const std::vector<std::string>& wanted)
   {
      std::vector<std::string> had = learnsets::teachable(project(), name).value_or(std::vector<std::string>{});
      edit("Teachable", [&]
      {
         for (const std::string& move : without(had, wanted))
         {
            learnsets::set_teachable(project(), name, move, false);
         }

         for (const std::string& move : without(wanted, had))
         {
            learnsets::set_teachable(project(), name, move, true);
         }
      });
   }

   void change_learned(LearnRows rows, int row, int column, const std::string& text)
   {
      auto& [level, move] = rows.at(static_cast<size_t>(row));
      int64_t most = level_rules::most(project());
      std::optional<int64_t> wanted = column == 0 ? fields::typed(text) : level;

      if (!wanted || *wanted < 1 || *wanted > most)
      {
         report(message("a level is 1 to ", most));
         refresh();
         return;
      }

      level = *wanted;
      move = column == 0 ? move : text;
      std::ranges::stable_sort(rows, {}, &LearnRows::value_type::first);
      set(learnsets::kKey, learned(rows), "Learn move");
   }

   Node held(const BattleProject& battle, const std::string& name)
   {
      constexpr const char* kLabel = "Unowned held item";
      std::vector<std::string> all = battle.names(battle_kinds::kItems);
      std::vector<json::Object> rows = mapped(unowned_item_edits::of(battle, name),
                                              [](const json::Object* one) { return *one; });
      std::string draw = unowned_item_edits::draw_text(battle);
      std::vector<std::string> items = mapped(rows, [](const json::Object& one)
      {
         return fields::shown(one.get(unowned_item_edits::kItem));
      });

      RowActions actions;
      actions.commit = [this, name, rows](int row, int column, const std::string& text)
      {
         change_held(name, at(rows, row), column, trimmed(text));
      };
      actions.add = [this, name, all]
      {
         ask_one(kLabel, word("item"), all, [this, name](const std::string& item)
         {
            edit(kLabel, [&] { unowned_item_edits::set(project(), name, item, kNewChance); });
         });
      };
      actions.remove = [this, name, items](int row)
      {
         edit("Remove unowned held item", [&] { unowned_item_edits::remove(project(), name, at(items, row)); });
      };
      actions.move = [this, name, items](int row, int by)
      {
         edit("Move unowned held item", [&] { unowned_item_edits::move(project(), name, at(items, row), by); });
      };
      return nodes::column({
         nodes::label("Held items (unowned)"),
         unowned_.node({{.title = word("item"), .options = all},
                        {.title = "Chance", .is_text = true, .tip = kPercentTip}},
                       mapped(rows, [](const json::Object& one)
         {
            return Cells{{fields::shown(one.get(unowned_item_edits::kItem))},
                         {unowned_item_edits::chance_text(one.get(unowned_item_edits::kChance))}};
         }), actions),
         fields::note(rows.empty() ? "(none: an unowned creature holds nothing)"
                                   : unowned_item_edits::describe(battle, name)),
         fields::note(draw.empty() ? "no species lists items: a battle draws nothing"
                                   : draw + " at the start of a battle"),
      });
   }

   void change_held(const std::string& name, const json::Object& row, int column, const std::string& text)
   {
      std::string item = fields::shown(row.get(unowned_item_edits::kItem));
      edit("Unowned held item", [&]
      {
         if (column == 0)
         {
            unowned_item_edits::set(project(), name, text, row.get(unowned_item_edits::kChance, json::Value(0)));
            unowned_item_edits::remove(project(), name, item);
         }
         else
         {
            unowned_item_edits::set(project(), name, item, text);
         }
      });
   }

   Node yields(const BattleProject& battle, const std::string& name)
   {
      std::vector<YieldRow> rows = growth_edits::yields(battle, name);
      int64_t most = level_rules::most(battle);
      defeated_level_ = std::min(defeated_level_, most);
      std::vector<Node> numbers = mapped(rows, [&](const YieldRow& one)
      {
         return nodes::number(one.stat, one.value, 0, one.max, [this, name, stat = one.stat](int64_t value)
         {
            edit("Set yield", [&] { growth_edits::set_yield(project(), name, stat, value); });
         }).with({.tip = message("species field ", one.field, one.is_own ? "" : " (the field's default)")});
      });
      return nodes::column({
         fields::note("What defeating this species gives each stat of everyone sharing its experience (Structure > "
                      "Growth & training: the gain formula, the caps, the yield fields)."),
         rows.empty() ? nodes::label("no yields (Structure > Growth & training)") : fields::row(numbers),
         fields::row({
            nodes::number("Defeated by a creature of level", defeated_level_, 1, most, keeps(defeated_level_)),
            nodes::label(trained(battle, name)).with({.key = "trained"}),
         }),
      });
   }

   std::string trained(const BattleProject& battle, const std::string& name) const
   {
      try
      {
         std::vector<StatRow> stats = stats::rows(battle);
         std::vector<int64_t> gained = growth_edits::trained(battle, name, defeated_level_);
         std::vector<std::string> gains;

         for (size_t i = 0; i < std::min(stats.size(), gained.size()); i++)
         {
            if (gained[i] != 0)
            {
               gains.push_back(message(stats[i].name, " +", gained[i]));
            }
         }

         return gains.empty() ? "nothing" : join(gains, ", ");
      }
      catch (const StudioError& error)
      {
         return message("(", error.what(), ")");
      }
   }

   RowPart learnset_;
   RowPart unowned_;
   NamesPart teachable_;
   NamesPart combine_moves_;
   TransformsPart transforms_;
   FormsPart forms_;
   std::string tab_ = kDetails;

   /// What the previews are given.
   std::map<std::string, int64_t> inputs_;
   std::optional<int64_t> preview_level_;
   int64_t defeated_level_ = 1;
};

} // namespace

std::unique_ptr<BattlePanel> species_panel(BattlePage& page)
{
   return std::make_unique<SpeciesPanel>(page);
}

} // namespace jasper::battle_edits::views
