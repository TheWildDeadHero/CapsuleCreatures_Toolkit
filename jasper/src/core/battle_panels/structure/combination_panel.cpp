/// @file
/// The Combination panel: methods that make one creature out of others.
#include <memory>
#include <string>
#include <vector>

#include "battle_panels/entry_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/combine_parts.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/entry_tools.h"
#include "battles/structure/combination.h"
#include "battles/structure/named_list.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/combine_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "A combination method makes one creature out of others, items from the bag, or both: a script runs it (`combine "
   "open NAME`), the player picks the inputs, each slot's requirement must hold, then the first result rule that "
   "matches names the result (none: refused; or one is picked among all that match). Its level, its moves and what the "
   "inputs leave it (the `on combine` logic: inherit ...) follow; consumed inputs go once it is placed.";

/// The ids of the tabs.
constexpr const char* kMethodTab = "method";
constexpr const char* kSlotsTab = "slots";
constexpr const char* kTablesTab = "tables";
constexpr const char* kRulesTab = "rules";
constexpr const char* kMovesTab = "moves";
constexpr const char* kMessagesTab = "messages";

EntryActions method_actions()
{
   return {
      .names = [](const BattleProject& battle) { return combination::list().names(battle); },
      .add = [](BattleProject& battle, const std::string& name) { combination::add(battle, name); },
      .rename = [](BattleProject& battle, const std::string& old, const std::string& name)
      {
         combination::rename(battle, old, name);
      },
      .remove = combination::remove,
      .move = [](BattleProject& battle, const std::string& name, int by)
      {
         combination::list().move(battle, name, by);
      },
   };
}

class CombinationPanel : public BattlePanel
{
public:
   explicit CombinationPanel(BattlePage& page)
      : BattlePanel(page, "combination", "Combination"), methods_(*this, "combination method", method_actions()),
        method_(*this), tables_(*this), rules_(*this), passed_(*this), preview_(*this)
   {
   }

   bool pick(const std::string& name) override
   {
      methods_.pick(name);
      refresh();
      return true;
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::column({fields::note(kNote), methods_.beside(battle, [&](const std::string& name)
      {
         return form(battle, name);
      })}).with({.fills = true});
   }

private:
   Node form(const BattleProject& battle, const std::string& name)
   {
      const json::Object& given = combination::list().entry(battle, name);
      std::vector<MethodRow> rows = combination::rows(battle);
      const MethodRow& row = at(rows, index_of(mapped(rows, &MethodRow::name), name));
      std::vector<std::string> named = row.users;
      append(named, combination::script_users(battle, name));
      Node shown = tab_ == kMethodTab   ? method_.form(row, given)
                   : tab_ == kSlotsTab  ? method_.slots(name, given)
                   : tab_ == kTablesTab ? tables_.node(battle, name, given)
                   : tab_ == kRulesTab  ? rules_.node(battle, name, given)
                   : tab_ == kMovesTab  ? passed_.node(battle, name, given)
                                        : messages(battle, name, given);
      return nodes::column({
         nodes::label(name, TextStyle::Heading),
         nodes::tabs({{kMethodTab, "Method"}, {kSlotsTab, "Slots"}, {kTablesTab, "Tables"}, {kRulesTab, "Rules"},
                      {kMovesTab, "Moves"}, {kMessagesTab, "Messages"}}, tab_, shown.with({.key = tab_}), keeps(tab_))
            .with({.key = "combination tabs"}),
         fields::note("Named by: " + (named.empty() ? "no effect logic or script" : join(named, ", "))),
         preview_.node(battle, name, given),
      });
   }

   Node messages(const BattleProject& battle, const std::string& name, const json::Object& given)
   {
      std::vector<std::string> choices = step_effects::message_choices(battle);
      const json::Object* now = given.child("messages");
      return fields::row(mapped(battles::CombineCompiler::moments(), [&](const std::string& moment)
      {
         return fields::optional_choice(moment, choices, now != nullptr ? text_in(*now, moment) : std::nullopt,
                                        [this, name, moment](const std::optional<std::string>& key)
         {
            edit("Combination message", [&] { combination::set_message(project(), name, moment, key); });
         });
      }));
   }

   EntryPart methods_;
   CombineMethodPart method_;
   CombineTablePart tables_;
   CombineRulePart rules_;
   CombinePassPart passed_;
   CombinePreviewPart preview_;
   std::string tab_ = kMethodTab;
};

} // namespace

std::unique_ptr<BattlePanel> combination_panel(BattlePage& page)
{
   return std::make_unique<CombinationPanel>(page);
}

} // namespace jasper::battle_edits::views
