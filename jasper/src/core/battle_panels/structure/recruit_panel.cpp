/// @file
/// The Recruit panel: how wild creatures join.
#include <algorithm>
#include <iomanip>
#include <map>
#include <memory>
#include <optional>
#include <sstream>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/battle_kinds.h"
#include "battles/structure/messages.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/record.h"
#include "battles/structure/recruit.h"
#include "battles/structure/species_fields.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/recruit_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

namespace rules = battles::recruit_compiler;

constexpr const char* kEggs = "recruit";
constexpr int64_t kPercent = 100;
constexpr int64_t kHighestLevel = UINT8_MAX;
constexpr int64_t kUsualHp = 50;
constexpr int64_t kUsualLevel = 10;
constexpr const char* kNote =
   "An item recruits with `recruit holder BONUS;` in its use_battle logic (Content > Items: Recruit). The engine then "
   "makes the checks, each a draw against the ruleset's recruit_odds; every check passed and the creature joins the "
   "party, else the storage boxes (Structure > Storage), and the battle ends.";

std::string described(const BattleProject& battle, const std::string& item)
{
   std::optional<RecruitCall> call = recruit::call_of(battle, item);
   return !call ? item : message(item, " (bonus ", call->bonus, call->rate ? ", rate " + *call->rate : "", ")");
}

std::string tenths(double number)
{
   std::ostringstream text;
   text << std::fixed << std::setprecision(1) << number;
   return text.str();
}

/// A check box for each name.
Node tick_row(const std::string& label, const std::vector<std::string>& names, const std::vector<std::string>& ticked,
              const std::function<void(const std::vector<std::string>&)>& set)
{
   std::vector<Node> parts = {nodes::label(label)};

   for (const std::string& name : names)
   {
      parts.push_back(nodes::check(name, contains(ticked, name), [names, ticked, set, name](bool is_on)
      {
         set(kept(names, [&](const std::string& one) { return one == name ? is_on : contains(ticked, one); }));
      }).with({.key = message(label, " ", name)}));
   }

   return fields::row(parts);
}

/// Keeps what was picked while it can be chosen, else takes the first.
void keep_choice(std::optional<std::string>& picked, const std::vector<std::string>& names)
{
   if (!picked || !contains(names, *picked))
   {
      picked = names.empty() ? std::nullopt : std::optional(names.front());
   }
}

class RecruitPanel : public BattlePanel
{
public:
   explicit RecruitPanel(BattlePage& page) : BattlePanel(page, "recruit", "Recruit")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      bool is_stated = recruit::is_stated(battle);
      bool has_pipeline = recruit::has_pipeline(battle);
      std::string pipeline = rules::kPipeline;
      std::vector<std::string> items = mapped(recruit::items(battle),
                                              [&](const std::string& name) { return described(battle, name); });
      return fields::page({
         fields::note(kNote),
         nodes::label(message(is_stated ? "Recruitment is on." : "No recruitment: no item can recruit.",
                              has_pipeline ? message(" The ruleset lists ", pipeline, ".")
                                           : message(" The ruleset lists no ", pipeline, " (Add pipeline)."))),
         fields::row({
            nodes::button("Enable", [this] { edit("Enable recruitment", [&] { recruit::enable(project()); }); })
               .with({.tip = "Give the structure a recruit section", .enabled = !is_stated && has_pipeline}),
            nodes::button("Disable", [this] { edit("Disable recruitment", [&] { recruit::disable(project()); }); })
               .with({.tip = "Take the recruit section out", .enabled = is_stated}),
            nodes::button("Add pipeline", [this, pipeline]
            {
               edit_rules("Add " + pipeline, [&] { recruit::add_pipeline(project()); });
            }).with({.tip = message("Write a neutral ", pipeline, " into the ruleset (rate + bonus + status, percent)"),
                     .enabled = !has_pipeline}),
         }),
         is_stated ? std::optional(form(battle)) : std::nullopt,
         nodes::label("Items that recruit: " + (items.empty() ? "none (Content > Items: Recruit)" : join(items, ", "))),
      });
   }

private:
   Node form(const BattleProject& battle)
   {
      RecruitSection given = recruit::section(battle);
      return nodes::column({checks(battle, given), bonuses(given), messages(battle, given), preview(battle, given)});
   }

   /// Stores one part of the rules.
   template <typename Setter>
   auto gives(const char* label, Setter setter)
   {
      return [this, label, setter](const auto& value) { edit(label, [&] { setter(project(), value); }); };
   }

   Node checks(const BattleProject& battle, const RecruitSection& given)
   {
      bool takes_eggs = !kept(nurseries::refusals(battle), [](const EggRefusal& one)
      {
         return one.system == kEggs && one.is_allowed;
      }).empty();
      return fields::group("Rules", {
         fields::row({
            nodes::number("Checks", given.checks, 1, rules::kMaxChecks, gives("Recruit checks", recruit::set_checks)),
            fields::optional_choice("Recruit rate", species_fields::names(battle), given.rate,
                                    gives("Recruit rate", recruit::set_rate)),
            fields::choice("Owned battlers", rules::owned(), given.owned, gives("Recruit owned", recruit::set_owned)),
            fields::optional_choice("Item role", record::role_names(battle), given.item_role,
                                    gives("Recruit item role", recruit::set_item_role)),
         }),
         tick_row("Keeps", rules::keeps(), given.keep, gives("Recruit keep", recruit::set_keep)),
         tick_row("Refusals use the item up", mapped(rules::refusals(), [](const auto& one) { return one.first; }),
                  given.refusal_consumes, gives("Recruit refusal consumes", recruit::set_refusals)),
         nodes::check("Eggs may be recruited", takes_eggs, [this](bool is_on)
         {
            edit("Recruit eggs", [&] { nurseries::set_refusal(project(), kEggs, "", is_on); });
         }),
      });
   }

   Node bonuses(const RecruitSection& given)
   {
      return fields::group("Status bonuses", {fields::row(mapped(given.status_bonus, [&](const auto& one)
      {
         const int64_t* bonus = one.second.integer();
         return fields::optional_number(one.first, bonus != nullptr ? std::optional(*bonus) : std::nullopt,
                                        {.least = 0, .most = battles::kU8Max},
                                        [this, status = one.first](const std::optional<int64_t>& value)
         {
            edit("Recruit status bonus", [&] { recruit::set_status_bonus(project(), status, value); });
         });
      }))});
   }

   Node messages(const BattleProject& battle, const RecruitSection& given)
   {
      std::vector<std::string> keys = messages::given_keys(battle);
      return fields::group("Messages", {
         fields::row(mapped(given.messages, [&](const auto& one)
         {
            return fields::optional_choice(one.first, keys, one.second,
                                           [this, moment = one.first](const std::optional<std::string>& key)
            {
               edit("Recruit message", [&] { recruit::set_message(project(), moment, key); });
            });
         })),
         fields::names("broke free", given.break_free, gives("Recruit break free", recruit::set_break_free))
            .with({.tip = "Message keys by the checks passed (the last one for more), comma separated"}),
      });
   }

   Node preview(const BattleProject& battle, const RecruitSection& given)
   {
      std::vector<std::string> all = battle.names(battle_kinds::kSpecies);
      std::vector<std::string> items = recruit::items(battle);
      std::vector<std::string> statuses = mapped(given.status_bonus, [](const auto& one) { return one.first; });
      keep_choice(species_, all);
      keep_choice(item_, items);
      keep_choice(condition_, statuses);
      int64_t rate = rate_of(battle);
      constexpr int64_t kMostRate = battles::kU8Max;
      return fields::group(message("Odds preview (", rules::kPipeline, ")"), {
         fields::row({
            fields::choice("Species", all, species_, [this](const std::string& name) { picked(species_, name); }),
            nodes::number("HP %", hp_, 1, kPercent, [this](int64_t value) { picked(hp_, value); }),
            fields::choice("Item", items, item_, [this](const std::string& name)
            {
               rate_bonus_ = std::nullopt;
               picked(item_, name);
            }),
            nodes::number("Rate bonus", rate, -kMostRate, kMostRate, [this](int64_t value)
            {
               picked(rate_bonus_, value);
            }).with({.tip = "recruit_odds' rate_bonus: what `recruit holder BONUS rate N` adds to the rate"}),
            fields::choice("Status", statuses, condition_,
                           [this](const std::string& name) { picked(condition_, name); }),
            nodes::number("Levels", level_, 1, kHighestLevel, [this](int64_t value) { picked(level_, value); }),
         }),
         nodes::label(odds_text(battle, given, rate)).with({.key = "odds"}),
      });
   }

   template <typename Kept, typename T>
   void picked(Kept& kept_value, const T& value)
   {
      kept_value = value;
      refresh();
   }

   int64_t rate_of(const BattleProject& battle) const
   {
      if (rate_bonus_ || !item_)
      {
         return rate_bonus_.value_or(0);
      }

      std::optional<RecruitCall> call = recruit::call_of(battle, *item_);
      return call && call->rate ? fields::typed(*call->rate).value_or(0) : 0;
   }

   std::string odds_text(const BattleProject& battle, const RecruitSection& given, int64_t rate) const
   {
      try
      {
         std::optional<RecruitCall> call = item_ ? recruit::call_of(battle, *item_) : std::nullopt;
         int status = place_of_first(given.status_bonus, [&](const auto& one) { return one.first == condition_; });
         const int64_t* bonus = status < 0 ? nullptr : at(given.status_bonus, status).second.integer();
         RecruitOdds found = recruit::odds(battle, {
            {"target_hp", hp_},
            {"target_max_hp", kPercent},
            {"recruit_rate", species_ ? recruit::species_rate(battle, *species_) : 0},
            {"bonus", call ? fields::typed(call->bonus).value_or(0) : 0},
            {"status_bonus", bonus != nullptr ? *bonus : 0},
            {"target_level", level_},
            {"user_level", level_},
            {"rate_bonus", rate},
         });
         return found.is_sure ? message("sure (", found.checks, " checks pass without a draw)")
                              : message(found.chance, "/", found.out_of, " a check (", tenths(found.per_check()),
                                        " %), ", found.checks, " checks: ", tenths(found.all_checks()), " %");
      }
      catch (const StudioError& error)
      {
         return error.what();
      }
   }

   int64_t hp_ = kUsualHp;
   int64_t level_ = kUsualLevel;
   std::optional<int64_t> rate_bonus_;
   std::optional<std::string> species_;
   std::optional<std::string> item_;
   std::optional<std::string> condition_;
};

} // namespace

std::unique_ptr<BattlePanel> recruit_panel(BattlePage& page)
{
   return std::make_unique<RecruitPanel>(page);
}

} // namespace jasper::battle_edits::views
