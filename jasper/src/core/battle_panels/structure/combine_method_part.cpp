/// @file
/// What a combination method is, and the slots its inputs go in.
#include <algorithm>

#include "battle_panels/fields.h"
#include "battle_panels/structure/combine_parts.h"
#include "battles/entry_tools.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/combine_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using battles::CombineCompiler;

constexpr const char* kSet = "Set combination method";
constexpr const char* kAsMethod = "as the method";

enum Column
{
   kRoleColumn,
   kRequiresColumn,
   kItemsColumn,
   kQuantityColumn,
   kAfterwardsColumn,
};

} // namespace

CombineMethodPart::CombineMethodPart(BattlePanel& panel) : panel_(panel), rows_(panel, "combination slots")
{
}

Node CombineMethodPart::form(const MethodRow& row, const json::Object& method) const
{
   std::string name = row.name;
   BattlePanel& panel = panel_;

   auto choice = [&panel, name](const char* label, const std::vector<std::string>& names, const std::string& value,
                                void (*set)(const BattleProject&, const std::string&, const std::string&))
   {
      return fields::choice(label, names, value, [&panel, name, set](const std::string& chosen)
      {
         panel.edit(kSet, [&] { set(panel.project(), name, chosen); });
      });
   };
   auto flag = [&](const char* label, const char* key)
   {
      return nodes::check(label, method.get(key).is_truthy(), [&panel, name, key](bool is_on)
      {
         panel.edit(kSet, [&] { combination::set_flag(panel.project(), name, key, is_on); });
      });
   };
   auto value = [&](const char* label, const char* key, const char* tip)
   {
      const json::Object* given = method.child(key);
      return fields::expression(label, given != nullptr ? given->get(combine_words::kValue) : json::Value(),
                                [&panel, name, key](const std::string& text)
      {
         panel.edit(kSet, [&] { combination::set_value(panel.project(), name, key, text); });
      }).with({.tip = tip});
   };
   auto set_count = [&panel, name](int64_t low, int64_t high)
   {
      panel.edit("Combination inputs",
                 [&] { combination::set_count(panel.project(), name, low, std::max(low, high)); });
   };
   return nodes::column({
      nodes::text("Label", row.label, [&panel, name](const std::string& text)
      {
         panel.edit(kSet, [&]
         {
            combination::list().set_label(panel.project(), name, trimmed(text), combination::kLongestLabel);
         });
      }),
      fields::row({
         choice("Kind", CombineCompiler::kinds(), row.kind, combination::set_kind),
         choice("Delivery", CombineCompiler::deliveries(), row.delivery, combination::set_delivery),
      }),
      fields::row({
         choice("Inputs afterwards", CombineCompiler::afterwards(), row.afterwards, combination::set_afterwards),
         choice("Their held items", CombineCompiler::held_items(), row.held_items, combination::set_held_items),
      }),
      flag("Eggs may be inputs", combination::kEggs),
      flag("Inputs may come out of the storage boxes", CombineCompiler::kFromBoxes),
      fields::row({
         nodes::number("Inputs", row.min, combination::kFewestInputs, combination::most_inputs(),
                       [set_count, high = row.max](int64_t low) { set_count(low, high); }),
         nodes::number("to", row.max, combination::kFewestInputs, combination::most_inputs(),
                       [set_count, low = row.min](int64_t high) { set_count(low, high); }),
      }),
      fields::expression("Level", method.get(combination::kLevel), [&panel, name](const std::string& text)
      {
         panel.edit(kSet, [&] { combination::set_level(panel.project(), name, text); });
      }).with({.tip = "E.g. level_avg, first.level + 1"}),
      value("Odds (of 100)", combination::kOdds, "Empty: always. E.g. 50 if same_species"),
      value("Fee", combination::kFee, "Empty: free. E.g. result.level * 10"),
   });
}

Node CombineMethodPart::slots(const std::string& name, const json::Object& method)
{
   std::vector<std::string> afterwards = {kAsMethod};
   append(afterwards, combination::slot_afterwards(true));
   RowActions actions;
   actions.commit = [this, name](int row, int column, const std::string& text)
   {
      panel_.edit("Combination slot", [&] { change_slot(name, row, column, trimmed(text)); });
   };
   return rows_.node(
      {{.title = "Role", .is_text = true,
        .tip = "The slot's name in expressions (ROLE.level) and in effect logic (input.ROLE)"},
       {.title = "Requires", .is_text = true, .tip = "A condition over the creature given (empty: any creature)"},
       {.title = "Items", .is_text = true,
        .tip = "What it takes from the bag: an item, several, or any (empty: a creature)"},
       {.title = "Quantity", .is_text = true, .tip = "How many of the item: a number or an expression"},
       {.title = "Afterwards", .options = afterwards, .tip = "What happens to this input"}},
      mapped(combine_words::slots(method), [](const json::Object* slot)
      {
         bool is_item = combine_words::is_item_slot(*slot);
         std::string quantity = is_item ? fields::shown(slot->get(CombineCompiler::kQuantity, int64_t{1})) : "";
         return Cells{{fields::shown(slot->get(combine_words::kRole))},
                      fixed(fields::shown(slot->get(combine_words::kRequires)), is_item),
                      {join(combine_words::items(*slot), ", ")},
                      fixed(quantity, !is_item),
                      {fields::shown(slot->get(CombineCompiler::kAfterwards, kAsMethod))}};
      }), actions);
}

void CombineMethodPart::change_slot(const std::string& name, int slot, int column, const std::string& text) const
{
   BattleProject& project = panel_.project();

   switch (column)
   {
   case kRoleColumn:
      if (!text.empty())
      {
         combination::rename_slot(project, name, slot, text);
      }

      break;

   case kRequiresColumn:
      combination::set_slot_requires(project, name, slot, text);
      break;

   case kItemsColumn:
      combination::set_slot_item(project, name, slot, text);
      break;

   case kQuantityColumn:
      combination::set_slot_quantity(project, name, slot, text);
      break;

   default:
      combination::set_slot_afterwards(project, name, slot,
                                       text == kAsMethod ? std::nullopt : std::optional(text));
      break;
   }
}

} // namespace jasper::battle_edits::views
