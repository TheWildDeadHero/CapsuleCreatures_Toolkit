/// @file
/// The Moves panel.
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/entry_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/handlers_part.h"
#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/categories.h"
#include "battles/structure/named_list.h"
#include "battles/structure/resources.h"
#include "battles/structure/stages.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/move_compiler.h"
#include "json/json_text.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kType = "type";
constexpr const char* kCategory = "category";
constexpr const char* kPower = "power";
constexpr const char* kAccuracy = "accuracy";
constexpr const char* kPriority = "priority";
constexpr const char* kTarget = "target";
constexpr const char* kCritStage = "crit_stage";
constexpr const char* kFlags = "flags";
constexpr const char* kMoveFlags = "move_flags";

constexpr const char* kCostNote = "a whole number (0: free) or a named formula of (value, max); empty: the default";
constexpr const char* kFallbackNote = "the fallback move (rules.fallback_move) pays nothing";
constexpr const char* kLogicNote =
   "What the move does is its effect logic: its block in the battle's .ceffect sources. Edit it in Logic > Effects.";

std::optional<std::string> text_of(const json::Object& entry, const char* key)
{
   const std::string* text = entry.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

std::string source_of(const CostRow& row)
{
   if (row.is_fallback)
   {
      return kFallbackNote;
   }

   if (!row.is_default)
   {
      return "this move";
   }

   return row.amount == json::Value(0) ? "default: pays nothing" : "default: " + fields::shown(row.amount);
}

class MovesPanel : public EntryPanel
{
public:
   explicit MovesPanel(BattlePage& page)
      : EntryPanel(page, "moves", "Moves", battle_kinds::kMoves), handlers_(*this, battle_kinds::kMoves)
   {
   }

protected:
   Node form(BattleProject& battle, const std::string& name, const json::Object& entry) override
   {
      auto number = [this](const char* key) { return [this, key](int64_t value) { set(key, value); }; };
      auto text = [this](const char* key) { return [this, key](const std::string& value) { set(key, value); }; };
      bool never_misses = entry.contains(kAccuracy) && entry.get(kAccuracy).is_null();
      int64_t accuracy = entry.integer(kAccuracy, battles::kPercent);
      std::string first_target = battles::move_compiler::targets().front();
      return nodes::column({
         fields::row({
            fields::choice(word("type"), battle.names(battle_kinds::kTypes), text_of(entry, kType), text(kType)),
            fields::choice(word("category"), battle.names(battle_kinds::kCategories), categories::of(battle, entry),
                           text(kCategory)),
            nodes::number("Power", entry.integer(kPower, 0), 0, battles::kU16Max, number(kPower)),
         }),
         fields::row({
            nodes::number("Accuracy %", accuracy, 1, battles::kPercent, number(kAccuracy))
               .with({.enabled = !never_misses}),
            nodes::check("never misses", never_misses, [this, name](bool is_on) { set_never_misses(name, is_on); }),
         }),
         fields::row({
            nodes::number("Priority", entry.integer(kPriority, 0), -battles::move_compiler::kMaxPriority,
                          battles::move_compiler::kMaxPriority, number(kPriority)),
            fields::choice("Target", battles::move_compiler::targets(), entry.text_or(kTarget, first_target),
                           text(kTarget)),
            nodes::number("Crit stage", entry.integer(kCritStage, 0), 0, crit_most(battle), number(kCritStage)),
         }),
         flags(battle, entry),
         bases(battle, name),
         costs(battle, name),
         fields::note(kLogicNote),
         nodes::row({nodes::button("Logic", [this, name] { page().open_logic("move:" + name); })}),
         handlers_.node(battle, name),
      });
   }

private:
   static int64_t crit_most(const BattleProject& battle)
   {
      for (const StageRow& row : stages::rows(battle))
      {
         if (row.kind == stages::kCrit)
         {
            return row.range ? row.range->second : 0;
         }
      }

      return 0;
   }

   void set_never_misses(const std::string& name, bool is_on)
   {
      edit("Accuracy", [&]
      {
         // Null says that it never misses, so it is not taken out.
         battle_entries::edit_entry(project(), battle_kinds::kMoves, name)
            .set(kAccuracy, is_on ? json::Value() : json::Value(battles::kPercent));
      });
   }

   Node flags(const BattleProject& battle, const json::Object& entry)
   {
      std::vector<std::string> known = battle.structure().data().texts(kMoveFlags);
      std::vector<std::string> had = entry.texts(kFlags);
      return fields::row(mapped(known, [&](const std::string& flag)
      {
         return nodes::check(flag, contains(had, flag), [this, known, had, flag](bool is_on)
         {
            std::vector<std::string> wanted = kept(known, [&](const std::string& one)
            {
               return one == flag ? is_on : contains(had, one);
            });
            append(wanted, without(had, known));
            set(kFlags, json::Array::of(wanted), "Set flags");
         });
      }));
   }

   std::optional<Node> bases(const BattleProject& battle, const std::string& name)
   {
      std::vector<BaseRow> rows = resources::base_rows(battle, name);

      if (rows.empty())
      {
         return std::nullopt;
      }

      return fields::row(mapped(rows, [&](const BaseRow& one)
      {
         std::string label = one.resource + " base";
         return nodes::number(label, one.value.whole().value_or(0), 0, battles::kU8Max,
                              [this, field = one.field, label](int64_t value) { set(field, value, "Set " + label); })
            .with({.tip = message("the move's ", json::repr(one.field), " field: the base of the move resource ",
                                  json::repr(one.resource))});
      }));
   }

   Node costs(const BattleProject& battle, const std::string& name)
   {
      std::vector<CostRow> rows = resources::cost_rows(battle, name);
      TableNode table = {};
      table.columns = {{.title = "Resource"}, {.title = "Cost", .is_text = true, .tip = kCostNote},
                       {.title = "From"}};
      table.rows = mapped(rows, [](const CostRow& one)
      {
         bool is_shown = !one.is_default || one.is_fallback;
         return Cells{{message(one.resource, " (", one.scope.value_or(""), ")")},
                      fixed(is_shown ? fields::shown(one.amount) : "", one.is_fallback,
                            one.is_fallback ? kFallbackNote : kCostNote),
                      {source_of(one)}};
      });
      table.commit = [this, name, rows](int row, int, const std::string& text)
      {
         const std::string& resource = at(rows, row).resource;
         edit(message("Set ", resource, " cost"), [&]
         {
            std::string amount = trimmed(text);
            resources::set_cost(project(), name, resource, amount.empty() ? json::Value() : json::Value(amount));
         });
      };
      constexpr float kLines = 5;
      std::string formulas = or_none(resources::formula_choices(battle));
      bool has_own = place_of_first(rows, [](const CostRow& one) { return !one.is_default; }) >= 0;
      return fields::group("Cost", {
         Node{std::move(table)}.with({.key = "costs", .height = kLines}),
         rows.empty() ? std::nullopt : std::optional(fields::note("Named formulas: " + formulas)),
         nodes::row({nodes::button("Default cost", [this, name]
         {
            edit("Default cost", [&] { resources::reset_cost(project(), name); });
         }).with({.enabled = has_own})}),
      });
   }

   HandlersPart handlers_;
};

} // namespace

std::unique_ptr<BattlePanel> moves_panel(BattlePage& page)
{
   return std::make_unique<MovesPanel>(page);
}

} // namespace jasper::battle_edits::views
