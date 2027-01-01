/// @file
/// What the inputs of a combination leave its result.
#include <set>
#include <utility>

#include "battle_panels/fields.h"
#include "battle_panels/structure/combine_parts.h"
#include "battles/entry_tools.h"
#include "battles/structure/combine_passes.h"
#include "battles/structure/combine_words.h"
#include "collections.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/combine_lists.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/value_scope.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using battles::CombineCompiler;
using battles::CombineLists;

constexpr const char* kSet = "Set combination method";
constexpr const char* kSource = "Combination source";
constexpr const char* kSetList = "Combination list";
constexpr const char* kAnyInput = "every input";
constexpr const char* kAsMany = "as many as fit";
constexpr const char* kMovesTab = "moves";
constexpr const char* kListsTab = "lists";
constexpr int64_t kMaxMoveLimit = 16;

enum Column
{
   kSourceColumn,
   kUsedColumn,
   kLimitColumn,
   kAllColumn,
   kFromColumn,
};

/// A flag that counts as set when it is left out.
bool is_on_unless_off(const json::Object& entry, const char* key)
{
   const bool* flag = entry.get(key).flag();
   return flag == nullptr || *flag;
}

const json::Object* source_of(const json::Object& method, const std::string& kind)
{
   std::vector<const json::Object*> all = combine_words::sources(method);
   int place = place_of_first(all, [&](const json::Object* one) { return one->get(combine_passes::kKind).is(kind); });
   return place < 0 ? nullptr : at(all, place);
}

/// A source as a method has it; one it doesn't have takes nothing.
combine_passes::MoveSource read_source(const json::Object* given, const std::string& kind)
{
   if (given == nullptr)
   {
      return {.kind = kind, .is_on = false};
   }

   return {
      .kind = kind,
      .is_on = is_on_unless_off(*given, combine_passes::kOn),
      .limit = given->integer(combine_passes::kLimit, 0),
      .takes_all = given->get(combine_passes::kAll).is_truthy(),
      .role = text_in(*given, combine_passes::kFrom),
   };
}

std::optional<int64_t> number_in(const json::Object& entry, const char* key)
{
   const int64_t* number = entry.get(key).integer();
   return number != nullptr ? std::optional(*number) : std::nullopt;
}

std::vector<std::string> names_of(const OrderedMap<int>& counts)
{
   return mapped(counts, [](const auto& one) { return one.first; });
}

json::Value or_null(const std::optional<std::string>& text)
{
   return text ? json::Value(*text) : json::Value();
}

} // namespace

CombinePassPart::CombinePassPart(BattlePanel& panel)
   : panel_(panel), rows_(panel, "combination lists"), tab_(kMovesTab)
{
}

Node CombinePassPart::node(const BattleProject& battle, const std::string& method, const json::Object& given)
{
   Node shown = tab_ == kMovesTab ? moves(method, given) : lists(battle, method, given);
   return nodes::tabs({{kMovesTab, "Moves"}, {kListsTab, "Other lists"}}, tab_, shown.with({.key = tab_}),
                      panel_.keeps(tab_)).with({.key = "passed"});
}

Node CombinePassPart::moves(const std::string& method, const json::Object& given) const
{
   const json::Object* stated = given.child(combine_words::kMoves);
   json::Object now = stated != nullptr ? *stated : json::Object();
   auto set = [this, method](const combine_passes::MovesChange& change)
   {
      panel_.edit(kSet, [&] { combine_passes::set_moves(panel_.project(), method, change); });
   };
   return nodes::column({
      fields::row({
         fields::choice("Chooser", CombineCompiler::choosers(),
                        now.text_or(combine_passes::kChooser, CombineCompiler::choosers().front()),
                        [set](const std::string& who) { set({.chooser = who}); }),
         fields::optional_number("Limit", number_in(now, combine_passes::kLimit),
                                 {.least = 0, .most = kMaxMoveLimit, .usual = "move slots"},
                                 [set](const std::optional<int64_t>& limit) { set({.limit = limit.value_or(0)}); }),
      }),
      nodes::check("The result's own moves fill the slots left", is_on_unless_off(now, combine_passes::kFill),
                   [set](bool is_on) { set({.fills = is_on}); }),
      nodes::check("Learn the chosen moves after the result's own (push the first out when full)",
                   now.get(combine_passes::kPush).is_truthy(), [set](bool is_on) { set({.pushes = is_on}); }),
      nodes::label("Sources, in order (candidates gathered for the chooser)"),
      sources(method, given),
   });
}

Node CombinePassPart::sources(const std::string& method, const json::Object& given) const
{
   std::vector<std::string> from = {kAnyInput};
   append(from, combine_words::record_roles(given));
   TableNode table = {};
   table.columns = {{.title = "Source"}, {.title = "Used"}, {.title = "Limit (0: none)", .is_text = true},
                    {.title = "All"}, {.title = "From", .options = from}};
   std::vector<combine_passes::MoveSource> now;

   for (const std::string& kind : CombineLists::move_sources())
   {
      const json::Object* source = source_of(given, kind);
      combine_passes::MoveSource one = read_source(source, kind);
      bool is_missing = source == nullptr;
      table.rows.push_back({{kind}, box(one.is_on), fixed(std::to_string(one.limit), is_missing),
                            box(one.takes_all, is_missing), fixed(one.role.value_or(kAnyInput), is_missing)});
      now.push_back(one);
   }

   auto set = [this, method, had = mapped(now, [&](const auto& one) { return source_of(given, one.kind) != nullptr; })](
                 int row, const combine_passes::MoveSource& wanted)
   {
      if (wanted.is_on)
      {
         panel_.edit(kSource, [&] { combine_passes::set_source(panel_.project(), method, wanted); });
      }
      else if (had[static_cast<size_t>(row)])
      {
         panel_.edit(kSource, [&] { combine_passes::remove_source(panel_.project(), method, wanted.kind); });
      }
   };
   table.tick = [set, now](int row, int column, bool is_on)
   {
      combine_passes::MoveSource wanted = at(now, row);
      (column == kUsedColumn ? wanted.is_on : wanted.takes_all) = is_on;
      set(row, wanted);
   };
   table.commit = [set, now](int row, int column, const std::string& text)
   {
      combine_passes::MoveSource wanted = at(now, row);

      if (column == kLimitColumn)
      {
         wanted.limit = fields::typed(text).value_or(0);
      }
      else if (column == kFromColumn)
      {
         wanted.role = text == kAnyInput ? std::nullopt : std::optional(text);
      }

      set(row, wanted);
   };
   return Node{std::move(table)}.with({.key = "move sources"});
}

Node CombinePassPart::lists(const BattleProject& battle, const std::string& method, const json::Object& given)
{
   std::vector<const json::Object*> all = combine_words::lists(given);
   std::vector<std::string> roles = mapped(all, [](const json::Object* one)
   {
      return one->text_or(combine_words::kRole, "");
   });
   std::vector<std::string> used = roles;

   for (const json::Object* one : all)
   {
      used.push_back(one->text_or(combine_words::kAmounts, ""));
   }

   RowActions actions;
   actions.remove = [this, method, roles](int row)
   {
      panel_.edit("Remove combination list",
                  [&] { combine_passes::remove_list(panel_.project(), method, at(roles, row)); });
   };
   actions.move = [this, method, roles](int row, int by)
   {
      panel_.edit("Move combination list",
                  [&] { combine_passes::move_list(panel_.project(), method, at(roles, row), by); });
   };
   actions.add = [this, method, free = without(names_of(combine_passes::roles(battle)), used)]
   {
      panel_.ask_one("Add list", "What the creatures store", free, [this, method](const std::string& role)
      {
         panel_.edit("Add combination list", [&] { combine_passes::add_list(panel_.project(), method, role); });
      });
   };
   Node table = rows_.node({{.title = "List"}}, mapped(all, [](const json::Object* one)
   {
      return Cells{{combine_passes::describe(*one)}};
   }), actions);
   std::optional<int> now = rows_.picked(count_of(all));
   return nodes::column({
      table,
      now ? std::optional(list_form(battle, method, given, *at(all, *now))) : std::nullopt,
   });
}

Node CombinePassPart::list_form(const BattleProject& battle, const std::string& method, const json::Object& given,
                                const json::Object& list) const
{
   std::string role = list.text_or(combine_words::kRole, "");
   bool is_per_stat = contains(battles::RecordLayout::per_stat_roles(), role);
   const std::string& values = CombineLists::list_entries().front();
   const std::string& places = CombineLists::list_entries().back();
   std::string entries = list.text_or(combine_passes::kEntries, is_per_stat ? places : values);
   std::vector<std::string> amounts = combine_passes::amount_roles(battle, role);
   OrderedMap<int> counts = combine_passes::roles(battle);
   const int* count = counts.find(role);
   int64_t most = count != nullptr ? *count : list.integer(combine_passes::kLimit, 0);

   auto set = [this, method, role](const char* part)
   {
      return [this, method, role, part](const auto& value)
      {
         panel_.edit(kSetList, [&]
         {
            combine_passes::set_list(panel_.project(), method, role, part, json::Value(value));
         });
      };
   };
   auto set_or_drop = [set](const char* part)
   {
      return [set, part](const std::optional<std::string>& value) { set(part)(or_null(value)); };
   };
   std::string reads = names_joined(battles::ValueScope::entry_parts(),
                                    [](const std::string& part) { return "entry." + part; });
   return nodes::column({
      nodes::label(role, TextStyle::Heading),
      fields::row({
         fields::choice("Holds", is_per_stat ? std::vector<std::string>{places}
                                             : std::vector<std::string>{values, places}, entries,
                        set(combine_passes::kEntries))
            .with({.tip = "values: a list of values, 0 is an empty one; places: one amount per place"}),
         fields::optional_choice("Amounts beside", amounts, text_in(list, combine_words::kAmounts),
                                 set_or_drop(combine_words::kAmounts))
            .with({.enabled = !amounts.empty() && entries == values}),
         fields::optional_choice("From", combine_words::record_roles(given), text_in(list, combine_passes::kFrom),
                                 set_or_drop(combine_passes::kFrom), kAnyInput),
      }),
      fields::row({
         fields::choice("Chooser", CombineCompiler::choosers(),
                        list.text_or(combine_passes::kChooser, CombineCompiler::choosers().front()),
                        set(combine_passes::kChooser)),
         fields::optional_number("Limit", number_in(list, combine_passes::kLimit),
                                 {.least = 0, .most = most, .usual = kAsMany},
                                 [set](const std::optional<int64_t>& limit)
         {
            set(combine_passes::kLimit)(limit.value_or(0));
         }),
      }),
      nodes::check("The result's own entries stay in the room left", is_on_unless_off(list, combine_passes::kFill),
                   set(combine_passes::kFill)),
      fields::expression("Amount", list.get(combine_words::kAmount), set(combine_words::kAmount))
         .with({.tip = message("Empty: entry.best. E.g. (entry.sum + result.level) / 2. Reads ", reads,
                               " besides the inputs and the result; 0 or less leaves a value out")}),
      nodes::text("Names", combine_passes::names_text(list.get(combine_passes::kNames)),
                  [set](const std::string& text) { set(combine_passes::kNames)(combine_passes::read_names(text)); })
         .with({.tip = join(combine_passes::name_words(), ", ") + ", or names, comma separated"}),
   });
}

} // namespace jasper::battle_edits::views
