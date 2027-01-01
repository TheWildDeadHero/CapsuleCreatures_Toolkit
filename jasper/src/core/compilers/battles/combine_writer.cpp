/// @file
/// Writes a battle's combinations as the C++ the engine reads (see combine_info.h).
#include <algorithm>

#include "collections.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/combine_lists.h"
#include "compilers/rulesets/formula_code.h"

namespace jasper::battles
{

namespace
{

using Methods = std::vector<CombineMethod>;

constexpr int kSecondFlag = 2;

/// @return a place in a list of names as a value of one of the engine's enumerations
std::string choice_code(const std::string& type, const std::vector<std::string>& names, const std::string& name)
{
   return message("static_cast<", type, ">(", index_of(names, name), ")");
}

int bit(bool is_on, int flag)
{
   return is_on ? flag : 0;
}

Lines write_values(const std::vector<ValueExpression>& expressions)
{
   if (expressions.empty())
   {
      return {"    (void)expr;", "    (void)in;", "    return 0;   // no combination expressions"};
   }

   Lines lines = {"    switch (expr) {"};

   for (size_t i = 0; i < expressions.size(); i++)
   {
      const ValueExpression& one = expressions[i];
      lines.push_back(message("    case ", i, ":   // ", one.owner, ": ", one.expr));
      lines.push_back(message("        return ", formula_code::of(one.tree, one.constants, one.codes), ";"));
   }

   append(lines, Lines{"    default:", "        (void)in;", "        return 0;", "    }"});
   return lines;
}

Lines write_slots(const Methods& methods)
{
   Lines rows;
   std::vector<int> items;

   for (const CombineMethod& method : methods)
   {
      for (size_t i = 0; i < method.slots.size(); i++)
      {
         const CombineSlot& slot = method.slots[i];
         rows.push_back(message("    {", hex_word(slot.condition), ", ", hex_word(slot.quantity), ", ", items.size(),
                                ", ", slot.items.size(), ", static_cast<SlotKind>(", bit(slot.takes_item, 1), "), ",
                                choice_code("Afterwards", CombineCompiler::slot_afterwards(), slot.afterwards), ", ",
                                hex_byte(method.record.places[i].value_or(kNone8)), ", 0},   // ",
                                method.record.name, ".", method.record.roles[i]));
         append(items, slot.items);
      }
   }

   if (methods.empty())
   {
      rows.emplace_back("    {0xFFFF, 0xFFFF, 0, 0, SlotKind::Record, Afterwards::Kept, 0, 0},");
   }

   Lines lines = {"const SlotData kSlots[] = {"};
   append(lines, rows);
   append(lines, Lines{kEndOfTable, message("const uint16_t kItems[] = {", numbers_joined(items, "0"), "};")});
   return lines;
}

Lines write_matchers(const Methods& methods)
{
   Lines rows;

   for (const CombineMethod& method : methods)
   {
      for (const CombineRule& rule : method.rules)
      {
         for (const CombineMatcher& one : rule.matchers)
         {
            rows.push_back(message("    {", choice_code("MatcherKind", CombineCompiler::matcher_kinds(), one.kind),
                                   ", ", hex_byte(one.field), ", ", one.value, "},   // ", method.record.name, " -> ",
                                   rule.result_name.value_or("")));
         }
      }
   }

   Lines lines = {"const MatcherData kMatchers[] = {"};
   append(lines, rows_or(std::move(rows), "    {MatcherKind::Species, 0, 0},"));
   lines.emplace_back(kEndOfTable);
   return lines;
}

Lines write_tables(const Methods& methods)
{
   Lines cells;
   Lines rows;

   for (const CombineMethod& method : methods)
   {
      for (const CombineTable& table : method.tables)
      {
         std::string comment = message("   // ", method.record.name, ".", table.name);
         rows.push_back(message("    {", cells.size(), ", ", table.cells.size(), ", static_cast<KeyKind>(",
                                bit(table.key == GroupValues::kType, 1), "), ", hex_byte(table.field), ", ",
                                table.first, ", ", table.second, ", ", bit(table.is_symmetric, 1),
                                ", {0, 0, 0}},", comment));

         for (const CombineCell& cell : table.cells)
         {
            cells.push_back(message("    {", cell.a, ", ", cell.b, ", ", cell.value, ", 0},", comment));
         }
      }
   }

   Lines lines = {"const CellData kCells[] = {"};
   append(lines, rows_or(std::move(cells), "    {0, 0, 0, 0},"));
   append(lines, Lines{kEndOfTable, "const TableData kTables[] = {"});
   append(lines, rows_or(std::move(rows), "    {0, 0, KeyKind::Field, 0, 0, 1, 1, {0, 0, 0}},"));
   lines.emplace_back(kEndOfTable);
   return lines;
}

Lines write_rules(const Methods& methods)
{
   Lines rows;
   size_t first_matcher = 0;
   size_t first_table = 0;

   for (const CombineMethod& method : methods)
   {
      for (const CombineRule& rule : method.rules)
      {
         CombinePick pick = rule.pick.value_or(CombinePick{rule.expression, kNone8, CombineCompiler::pick_choices()[0],
                                                           CombineCompiler::pick_else()[0]});
         size_t first = 0;

         if (rule.pick)
         {
            first = first_table + static_cast<size_t>(rule.table);
         }
         else if (!rule.matchers.empty())
         {
            first = first_matcher;
         }

         rows.push_back(message(
            "    {", hex_word(rule.when), ", ", hex_word(pick.condition), ", ", first, ", ", hex_word(rule.result),
            ", ", hex_word(rule.chance), ", ", rule.out_of, ", ",
            choice_code("RuleKind", CombineCompiler::rule_kinds(), rule.kind), ", ", rule.matchers.size(), ", ",
            hex_byte(pick.order), ", ", choice_code("PickChoose", CombineCompiler::pick_choices(), pick.choose), ", ",
            choice_code("PickElse", CombineCompiler::pick_else(), pick.other), ", 0, ", hex_word(rule.weight),
            "},   // ", method.record.name, " ", rule.kind));
         first_matcher += rule.matchers.size();
      }

      first_table += method.tables.size();
   }

   Lines lines = {"const RuleData kRules[] = {"};
   append(lines, rows_or(std::move(rows), "    {0xFFFF, 0xFFFF, 0, 0xFFFF, 0xFFFF, 1, RuleKind::Recipe, 0, 0xFF, "
                                          "PickChoose::First, PickElse::None, 0, 0xFFFF},"));
   lines.emplace_back(kEndOfTable);
   return lines;
}

/// @return the lists' own names and then their table; nothing when there are no lists
Lines write_lists(const Methods& methods)
{
   Lines texts;
   Lines rows;

   for (const CombineMethod& method : methods)
   {
      for (size_t index = 0; index < method.lists.size(); index++)
      {
         const CombineList& list = method.lists[index];
         std::string names = kNull;

         if (!list.name_codes.empty())
         {
            names = message("kNames", rows.size());
            std::vector<std::string> own;

            for (const Codes& codes : list.name_codes)
            {
               own.push_back(message(names, "Text", own.size()));
               texts.push_back(codes_line(own.back(), codes));
            }

            texts.push_back(message("const text::Code* const ", names, "[] = {", join(own, ", "), "};"));
         }

         int flags = bit(list.fill, 1) | bit(list.amounts.has_value() || list.by_place, kSecondFlag);
         rows.push_back(message(
            "    {", names, ", ", hex_word(list.amount), ", ", list.name_codes.size(), ", ", hex_byte(list.role_id),
            ", ", hex_byte(list.amounts_id), ", ", hex_byte(list.from_place), ", ", list.limit, ", ",
            choice_code("Chooser", CombineCompiler::choosers(), list.chooser), ", static_cast<ListEntries>(",
            bit(list.by_place, 1), "), ", choice_code("ListNames", CombineLists::list_names(), list.name_kind), ", ",
            flags, "},   // ", method.record.name, " list ", index, ": ", list.role));
      }
   }

   if (rows.empty())
   {
      return {};
   }

   texts.emplace_back("const ListData kLists[] = {");
   append(texts, rows);
   texts.emplace_back(kEndOfTable);
   return texts;
}

std::string source_code(const MoveSource& one)
{
   return message("{", choice_code("MoveSource", CombineLists::move_sources(), one.kind), ", ", one.limit, ", ",
                  bit(one.is_on, 1) | bit(one.takes_all, kSecondFlag), ", ", hex_byte(one.from_place), "}");
}

Lines write_methods(const Methods& methods)
{
   Lines rows;
   size_t slot = 0;
   size_t rule = 0;
   size_t list = 0;

   for (const CombineMethod& method : methods)
   {
      const MethodRecord& record = method.record;
      const CombineMoves& moves = method.moves;
      std::vector<std::string> sources = mapped(moves.sources, source_code);
      sources.resize(CombineLists::kMaxSources, "{MoveSource::Known, 0, 0, 0xFF}");
      rows.push_back(message(
         "    {kLabel", rows.size(), ", ", slot, ", ", rule, ", ", hex_word(method.odds), ", ", hex_word(method.fee),
         ", ", hex_word(method.level), ", ", method.rules.size(), ", ",
         choice_code("MethodKind", CombineCompiler::kinds(), record.kind), ", ",
         choice_code("Delivery", CombineCompiler::deliveries(), method.delivery), ", ",
         choice_code("Afterwards", CombineCompiler::afterwards(), method.afterwards), ", ",
         choice_code("Chooser", CombineCompiler::choosers(), moves.chooser), ", ", record.min, ", ", record.max, ", ",
         moves.limit, ", ", moves.sources.size(), ", ", method.flags, ", ",
         choice_code("HeldItems", CombineCompiler::held_items(), method.held_items), ", ",
         choice_code("ResultChooser", CombineCompiler::result_choosers(), method.result_chooser), ", {",
         join(sources, ", "), "}, {", names_joined(method.messages, hex_byte), "}, ", method.cycle_steps, ", ", list,
         ", ", method.lists.size(), "},   // ", record.name));
      slot += method.slots.size();
      rule += method.rules.size();
      list += method.lists.size();
   }

   Lines lines = {"const MethodData kMethods[] = {"};
   append(lines, rows_or(std::move(rows),
                         "    {nullptr, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0, MethodKind::Immediate, Delivery::Immediate, "
                         "Afterwards::Kept, Chooser::Ordered, 2, 2, 1, 0, 0, HeldItems::Lost, ResultChooser::First, "
                         "{}, {}, 0, 0, 0},"));
   lines.emplace_back(kEndOfTable);
   return lines;
}

Lines write_moves(const CombineInfo& combine)
{
   std::vector<size_t> first = {0};
   std::vector<int> all;

   for (const std::vector<int>& own : combine.moves)
   {
      append(all, own);
      first.push_back(all.size());
   }

   return {
      message("const uint16_t kMoveFirst[] = {", numbers_joined(first), "};"),
      message("const uint16_t kMoves[] = {", numbers_joined(all, "0"), "};"),
      message("const uint16_t kBase[] = {", numbers_joined(combine.first_stages, "0"), "};"),
   };
}

/// @return the row with what is known about eggs
std::string egg_row(const CombineInfo& combine)
{
   if (!combine.eggs)
   {
      return message("{nullptr, 0, 0, 0, monster::kNoRole, monster::kNoRole, kNoField, kNoField, kNoStepEffect, ",
                     combine.transfer_flags, "}");
   }

   const EggInfo& eggs = *combine.eggs;
   return message("{kEggName, ", hex_text(eggs.sprite), "u, ", hex_text(eggs.field_actions), "u, ",
                  hex_text(eggs.step_effects), "u, ", eggs.role, ", ", eggs.counter, ", ", eggs.cycles_field, ", ",
                  hex_byte(eggs.sprite_field), ", ", eggs.step_effect, ", ", eggs.flags, "}");
}

Lines write_nurseries(const std::vector<NurseryInfo>& nurseries)
{
   if (nurseries.empty())
   {
      return {};
   }

   Lines lines = {"const NurseryData kNurseries[] = {"};
   append(lines, mapped(nurseries, [](const NurseryInfo& one)
   {
      return message("    {", one.odds_scale, ", ", one.slots, ", ", one.method, ", ", one.check, ", ", one.flags(),
                     ", {0, 0}},   // ", one.name);
   }));
   append(lines, Lines{kEndOfTable, "const NurseryOwnData kNurseryOwn[] = {"});
   append(lines, mapped(nurseries, [](const NurseryInfo& one)
   {
      return message("    {", hex_text(one.key), "u, ", hex_word(one.gain), ", ", hex_word(one.fee), "},   // ",
                     one.name);
   }));
   append(lines, Lines{kEndOfTable, message("static_assert(", nurseries.size(),
                                            " <= kMaxNurseries, \"more nurseries than the engine holds\");")});
   return lines;
}

} // namespace

std::vector<std::pair<std::string, int>> MethodRecord::creature_places() const
{
   std::vector<std::pair<std::string, int>> found;

   for (size_t i = 0; i < roles.size(); i++)
   {
      if (places[i])
      {
         found.emplace_back(roles[i], *places[i]);
      }
   }

   return found;
}

bool CombineMethod::lays_eggs() const
{
   return delivery == CombineCompiler::kEgg;
}

bool CombineMethod::is_nursery() const
{
   return record.kind == CombineCompiler::kNursery;
}

int NurseryInfo::flags() const
{
   return bit(gains, 1) | bit(charges, kSecondFlag);
}

bool CombineInfo::reads_fields() const
{
   auto rule_reads = [](const CombineRule& rule)
   {
      auto is_field = [](const CombineMatcher& matcher) { return matcher.kind == "field"; };
      return std::ranges::any_of(rule.matchers, is_field) || (rule.pick && rule.pick->order != kNone8);
   };
   auto method_reads = [&](const CombineMethod& method)
   {
      auto is_field = [](const CombineTable& table) { return table.key != GroupValues::kType; };
      return std::ranges::any_of(method.tables, is_field) || std::ranges::any_of(method.rules, rule_reads);
   };
   return eggs || std::ranges::any_of(expressions, &ValueExpression::reads_fields) ||
          std::ranges::any_of(methods, method_reads);
}

Lines CombineInfo::write() const
{
   Lines lists = write_lists(methods);
   Lines lines = {
      "namespace capsule::rules {",
      "",
      "/// A combination expression's value (generated from the combine methods).",
      "int32_t combine_value(int32_t expr, const combine::ValueInputs& in) {",
   };
   append(lines, write_values(expressions));
   append(lines, Lines{"}", "", "} // namespace capsule::rules", "", "namespace capsule::combine {", "", "namespace {",
                       ""});
   append(lines, write_slots(methods));
   append(lines, write_matchers(methods));
   append(lines, write_tables(methods));
   append(lines, write_rules(methods));

   for (size_t i = 0; i < methods.size(); i++)
   {
      lines.push_back(codes_line(message("kLabel", i), methods[i].label));
   }

   append(lines, lists);
   append(lines, write_methods(methods));
   append(lines, write_moves(*this));

   if (eggs)
   {
      lines.push_back(codes_line("kEggName", eggs->name));
   }

   append(lines, write_nurseries(nurseries));
   append(lines, Lines
   {
      "",
      "} // namespace",
      "",
      message("static_assert(", methods.size(),
              " <= kMaxMethods, \"more combination methods than the engine holds\");"),
      "const CombineData kCombine = {",
      message("    kMethods, kSlots, kRules, kMatchers, kTables, kCells, kMoveFirst, kMoves, kBase, kItems, ",
              first_stages.size(), ", ", methods.size(), ","),
      message("    ", egg_row(*this), ","),
      message("    ", nurseries.empty() ? "nullptr, nullptr" : "kNurseries, kNurseryOwn", ", ", nurseries.size(),
              ","),
      message("    ", lists.empty() ? kNull : "kLists"),
      kEndOfTable,
      "",
      "} // namespace capsule::combine",
      "",
   });
   return lines;
}

Lines CombineInfo::write_ids() const
{
   Lines lines;

   if (!methods.empty())
   {
      for (size_t i = 0; i < methods.size(); i++)
      {
         const MethodRecord& record = methods[i].record;
         lines.push_back(message("inline constexpr uint8_t COMBINE_METHOD_", ident(record.name), " = ", i,
                                 ";   ///< Combination method ", record.label, "."));
      }

      lines.push_back(message("inline constexpr int NUM_COMBINE_METHODS = ", methods.size(), ";"));
      lines.emplace_back();
   }

   if (nurseries.empty())
   {
      return lines;
   }

   lines.push_back(message("inline constexpr uint8_t NURSERY_SLOTS = ", nurseries[0].slots,
                           ";   ///< The nursery's slots."));

   if (has_named_nurseries)
   {
      for (size_t i = 0; i < nurseries.size(); i++)
      {
         lines.push_back(message("inline constexpr uint8_t NURSERY_", ident(nurseries[i].name), " = ", i,
                                 ";   ///< Nursery ", nurseries[i].name, " (", nurseries[i].slots, " slots)."));
      }

      lines.push_back(message("inline constexpr int NUM_NURSERIES = ", nurseries.size(), ";"));
   }

   lines.emplace_back();
   return lines;
}

} // namespace jasper::battles
