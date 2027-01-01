/// @file
/// The AI panel: the profiles that say how a party the player doesn't lead chooses.
#include <algorithm>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/logic/ai_rules_part.h"
#include "battle_panels/logic/logic_panels.h"
#include "battles/content/ai_edits.h"
#include "battles/content/old_ai_flags.h"
#include "compilers/effects/effect_hooks.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kDefaultMark = " (default)";
constexpr const char* kHook = "ai_score";
constexpr const char* kMigrate = "Migrate AI flags";
constexpr const char* kNote =
   "An AI party names a profile (Content > Parties); a party naming none, a party of records and an unowned one use "
   "the default profile. The scoring rules run in order for every usable move and target (only a noise rule draws); "
   "the switching rules run once the best move is known, the first that says so switching out. A hook rule runs the "
   "effect hook ai_score of the move, the user's owners and the target's. The item-use rules run last: below_hp uses "
   "the item on the AI's own battler below a share of its HP, hook when the item's own ai_score beats the best move by "
   "its margin; the party carries the items (Content > Parties).";

class AiPanel : public ContentPanel
{
public:
   explicit AiPanel(BattlePage& page)
      : ContentPanel(page, "ai", "AI"), profiles_(*this, "AI profile", actions()),
        rules_{{*this, ai_edits::kRules, "Scoring rules"},
               {*this, ai_edits::kSwitching, "Switching rules"},
               {*this, ai_edits::kItems, "Item-use rules"}}
   {
   }

   bool pick(const std::string& name) override
   {
      profiles_.pick(name);
      refresh();
      return contains(ai_edits::names(project()), name);
   }

protected:
   Node build(BattleProject& battle) override
   {
      const effects::HookSpec* hook = effects::hooks::find(kHook);
      std::vector<std::string> verdicts = hook->results;
      std::ranges::sort(verdicts);
      return nodes::column({
         fields::note(kNote),
         old_ai_flags::parties(battle).empty() ? std::nullopt : std::optional(nodes::button(kMigrate, [this]
         {
            edit(kMigrate, [&] { old_ai_flags::migrate(project()); });
         }).with({.tip = "Turn the parties' former AI flags into profiles (tools/battle_ai.py)"})),
         profiles_.beside(battle, [&](const std::string& name) { return form(battle, name); }).with({.fills = true}),
         fields::note(message("Hook ", hook->name, ": ", hook->binds, ". Verdicts: ", join(verdicts, ", "),
                              "; pure: reads, modify and block only.")),
      });
   }

private:
   EntryActions actions()
   {
      EntryActions actions;
      actions.names = [](const BattleProject& battle) { return ai_edits::names(battle); };
      actions.line = [](const BattleProject& battle, const std::string& name)
      {
         return name + (name == ai_edits::default_name(battle) ? kDefaultMark : "");
      };
      actions.add = [this](BattleProject& battle, const std::string& name)
      {
         ai_edits::add(battle, name, std::nullopt, place_after(battle));
      };
      actions.copy = [this](BattleProject& battle, const std::string& old, const std::string& name)
      {
         ai_edits::add(battle, name, old, place_after(battle));
      };
      actions.rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         ai_edits::rename(battle, old, name);
      };
      actions.remove = [](BattleProject& battle, const std::string& name) { ai_edits::remove(battle, name); };
      actions.move = [](BattleProject& battle, const std::string& name, int by) { ai_edits::move(battle, name, by); };
      return actions;
   }

   /// The place behind the chosen profile, or nothing for the end.
   std::optional<int> place_after(const BattleProject& battle)
   {
      int now = index_of(ai_edits::names(battle), profiles_.selected(battle));
      return now >= 0 ? std::optional(now + 1) : std::nullopt;
   }

   Node form(const BattleProject& battle, const std::string& name)
   {
      std::vector<Node> parts = {
         nodes::row({nodes::button("Default", [this, name]
         {
            edit("Default AI profile", [&] { ai_edits::set_default(project(), name); });
         }).with({.tip = "The profile of parties naming none", .enabled = name != ai_edits::default_name(battle)})}),
      };

      for (AiRulesPart& one : rules_)
      {
         parts.push_back(one.node(battle, name));
      }

      std::vector<std::string> users = ai_edits::users(battle, name);
      parts.push_back(nodes::label(message(name, " is used by: ", users.empty() ? "no party" : join(users, ", "))));
      return nodes::column(parts);
   }

   EntryPart profiles_;
   std::vector<AiRulesPart> rules_;
};

} // namespace

std::unique_ptr<BattlePanel> ai_panel(BattlePage& page)
{
   return std::make_unique<AiPanel>(page);
}

} // namespace jasper::battle_edits::views
