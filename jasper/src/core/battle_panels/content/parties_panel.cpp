/// @file
/// The Parties panel: who is in each party, and how it fights.
#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/entry_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/names_part.h"
#include "battle_panels/row_part.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/content/ai_edits.h"
#include "battles/content/party_edits.h"
#include "battles/previews/presenter_preview.h"
#include "battles/structure/level_rules.h"
#include "battles/structure/passive_slots.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/party_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kReward = "reward";
constexpr const char* kRank = "rank";
constexpr const char* kEscape = "escape";
constexpr const char* kItem = "item";
constexpr const char* kPassive = "passive";
constexpr const char* kGenes = "genes";
constexpr const char* kTrait = "trait";
constexpr const char* kMoves = "moves";
constexpr const char* kGene = "gene";

std::optional<std::string> text_of(const json::Object& entry, const char* key)
{
   const std::string* text = entry.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

int64_t gene_max(const BattleProject& battle)
{
   for (const auto& [input, most] : record::stat_inputs(battle))
   {
      if (input == kGene)
      {
         return most;
      }
   }

   return record::role_max(battle, kGenes);
}

/// The level of a new member: that of the last one.
int64_t next_level(const BattleProject& battle, const std::vector<json::Object>& all)
{
   int64_t last = all.empty() ? 1 : all.back().integer(party_edits::kLevel, 1);
   return last >= 1 && last <= level_rules::most(battle) ? last : 1;
}

std::string intro_of(const BattleProject& battle, const std::string& name)
{
   try
   {
      return join(presenter_previews::intro(battle, name), "\n");
   }
   catch (const StudioError& error)
   {
      return message("(no intro: ", error.what(), ")");
   }
}

class PartiesPanel : public EntryPanel
{
public:
   explicit PartiesPanel(BattlePage& page)
      : EntryPanel(page, "parties", "Parties", battle_kinds::kParties), presenters_(*this, "presenter"),
        members_(*this, "members")
   {
   }

protected:
   Node form(BattleProject& battle, const std::string& name, const json::Object& entry) override
   {
      std::vector<json::Object> all = mapped(entry.objects(party_edits::kMembers),
                                             [](const json::Object* one) { return *one; });
      const bool* escape = entry.get(kEscape).flag();
      std::string presenters = word("presenter", true);
      std::optional<int> now = members_.picked(count_of(all));
      return nodes::column({
         fields::row({
            nodes::number(word("reward") + " (base)", entry.integer(kReward, 0), 0, battles::kU16Max,
                          [this](int64_t value) { set(kReward, value); }),
            nodes::number("Rank", entry.integer(kRank, 1), 0, level_rules::most_rank(battle),
                          [this](int64_t value) { set(kRank, value); }),
            fields::optional_choice("AI", ai_edits::names(battle), text_of(entry, ai_edits::kParty),
                                    [this](const std::optional<std::string>& profile)
            {
               set(ai_edits::kParty, profile ? json::Value(*profile) : json::Value(), "Set AI profile");
            }, message("(default) (", ai_edits::default_name(battle).value_or(""), ")")),
            nodes::check("the player may escape", escape == nullptr || *escape, [this](bool is_on)
            {
               set(kEscape, is_on ? json::Value() : json::Value(false), "Set escape");
            }),
         }),
         presenters_.node(presenters + " (the first enters first)", entry.texts(party_edits::kPresenters),
                          battle.names(battle_kinds::kPresenters),
                          [this, presenters](const std::vector<std::string>& wanted)
         {
            set(party_edits::kPresenters, wanted.empty() ? json::Value() : json::Value(json::Array::of(wanted)),
                "Set " + presenters);
         }, {.most = battles::party_compiler::kMaxPresenters}),
         nodes::label("Members"),
         table(battle, name, all),
         now ? std::optional(member(battle, name, at(all, *now), *now)) : std::nullopt,
         fields::group(message("Intro (first ", word("format"), ", foe side)"),
                       {nodes::label(intro_of(battle, name)).with({.key = "intro"})}),
      });
   }

private:
   Node table(const BattleProject& battle, const std::string& name, const std::vector<json::Object>& all)
   {
      std::vector<std::string> species = battle.names(battle_kinds::kSpecies);
      int64_t most = record::party_size(battle);
      RowActions actions;
      actions.commit = [this, name](int row, int column, const std::string& text)
      {
         if (column == 0)
         {
            put(name, row, party_edits::kSpecies, text);
         }
         else if (std::optional<int64_t> level = fields::typed(text))
         {
            put(name, row, party_edits::kLevel, *level);
         }
      };
      actions.add_text = "Add " + word("creature");

      if (species.empty())
      {
         actions.full = message("there are no ", word("species", true));
      }
      else if (static_cast<int64_t>(all.size()) >= most)
      {
         actions.full = message("a party has at most ", most);
      }

      actions.add = [this, name, species, level = next_level(battle, all)]
      {
         edit("Add member", [&] { party_edits::add(project(), name, species.front(), level); });
      };
      actions.remove = [this, name](int row)
      {
         edit("Remove member", [&] { party_edits::remove(project(), name, row); });
      };
      actions.move = [this, name](int row, int by)
      {
         edit("Move member", [&]
         {
            json::Object& party = battle_entries::edit_entry(project(), battle_kinds::kParties, name);
            move_entry(party.array_or_new(party_edits::kMembers), row, by);
         });
      };
      return members_.node(
         {{.title = word("species"), .options = species},
          {.title = word("level"), .is_text = true},
          {.title = word("item")},
          {.title = word("move", true)}},
         mapped(all, [](const json::Object& one)
         {
            std::vector<std::string> moves = one.texts(kMoves);
            return Cells{{fields::shown(one.get(party_edits::kSpecies))}, {fields::shown(one.get(party_edits::kLevel))},
                         {fields::shown(one.get(kItem))}, {moves.empty() ? "(learnset)" : join(moves, ", ")}};
         }), actions);
   }

   Node member(const BattleProject& battle, const std::string& party, const json::Object& one, int place)
   {
      auto give = [this, party, place](const char* key)
      {
         return [this, party, place, key](const std::optional<std::string>& value)
         {
            put(party, place, key, value ? json::Value(*value) : json::Value());
         };
      };
      std::vector<std::string> slots = passive_slots::names(battle);
      json::Value passive = one.get(kPassive, json::Value(0));
      std::optional<std::string> slot = fields::shown(passive);

      if (std::optional<int64_t> number = passive.whole();
          number && *number >= 0 && *number < static_cast<int64_t>(slots.size()))
      {
         slot = slots[static_cast<size_t>(*number)];
      }

      return fields::group(message(fields::shown(one.get(party_edits::kSpecies)), ", ", word("level"), " ",
                                   fields::shown(one.get(party_edits::kLevel))), {
         fields::row({
            fields::optional_choice(word("item"), battle.names(battle_kinds::kItems), text_of(one, kItem), give(kItem)),
            fields::choice(word("passive") + " slot", slots, slot, give(kPassive)),
            nodes::number(word("genes"), one.integer(kGenes, 0), 0, gene_max(battle),
                          [this, party, place](int64_t value) { put(party, place, kGenes, value); }),
            fields::optional_choice(word("trait"), battle.names(battle_kinds::kTraits), text_of(one, kTrait),
                                    give(kTrait)),
         }),
         nodes::label(word("move", true) + " (none: learnset)"),
         moves(battle, party, one.texts(kMoves), place),
      });
   }

   Node moves(const BattleProject& battle, const std::string& party, const std::vector<std::string>& own, int place)
   {
      size_t count = std::max(static_cast<size_t>(record::move_slots(battle)), own.size());
      std::vector<std::string> names = battle.names(battle_kinds::kMoves);
      std::vector<Node> choices;

      for (size_t i = 0; i < count; i++)
      {
         std::optional<std::string> now = i < own.size() ? std::optional(own[i]) : std::nullopt;
         choices.push_back(fields::optional_choice("", names, now, [this, party, own, place, count, i](
                                                                      const std::optional<std::string>& move)
         {
            std::vector<std::string> all = own;
            all.resize(count);
            all[i] = move.value_or("");
            std::vector<std::string> left = kept(all, [](const std::string& name) { return !name.empty(); });
            put(party, place, kMoves, left.empty() ? json::Value() : json::Value(json::Array::of(left)));
         }).with({.key = message("move ", i)}));
      }

      return fields::row(choices);
   }

   void put(const std::string& party, int member, const std::string& key, const json::Value& value)
   {
      edit("Edit members", [&]
      {
         json::Object& entry = battle_entries::edit_entry(project(), battle_kinds::kParties, party);
         std::vector<json::Object*> members = edit_objects(entry, party_edits::kMembers);
         battle_edits::put(*at(members, member), key, value);
      });
   }

   NamesPart presenters_;
   RowPart members_;
};

} // namespace

std::unique_ptr<BattlePanel> parties_panel(BattlePage& page)
{
   return std::make_unique<PartiesPanel>(page);
}

} // namespace jasper::battle_edits::views
