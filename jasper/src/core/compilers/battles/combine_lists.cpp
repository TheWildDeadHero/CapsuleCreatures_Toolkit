/// @file
/// See combine_lists.h.
#include "compilers/battles/combine_lists.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/field_compiler.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kAmounts = "amounts";
constexpr const char* kAmount = "amount";
constexpr const char* kEntries = "entries";
constexpr const char* kFrom = "from";
constexpr const char* kLimit = "limit";
constexpr const char* kChooser = "chooser";
constexpr const char* kFill = "fill";
constexpr const char* kRole = "role";
constexpr const char* kValues = "values";
constexpr const char* kPlaces = "places";
constexpr const char* kLearned = "combine_moves";
constexpr int kMinElements = 2;
constexpr int kMaxElements = 16;
constexpr int kMaxBits = 16;
constexpr int kMaxNames = 64;

const Keys kMovesKeys = {"sources", kLimit, kChooser, kFill, "push"};
const Keys kSourceKeys = {"kind", kLimit, "on", "all", kFrom};
const Keys kListKeys = {kRole, kEntries, kAmounts, kFrom, kLimit, kChooser, kFill, kAmount, "names"};

std::vector<std::string> creature_roles(const MethodRecord& method)
{
   return mapped(method.creature_places(), [](const auto& place) { return place.first; });
}

/// @return the place of the creature a list is from, or kNone8 when none is named
int place_from(const json::Value& role, const MethodRecord& method, const std::string& problem)
{
   if (role.is_null())
   {
      return kNone8;
   }

   std::vector<std::string> roles = creature_roles(method);
   int place = position(roles, role);

   if (place < 0)
   {
      refuse(problem, " (", listed(roles), ")");
   }

   return at(method.creature_places(), place).second;
}

MoveSource compile_source(const json::Value& value, const std::vector<MoveSource>& before, const MethodRecord& method,
                          const std::string& where)
{
   const json::Object& given = check_keys(value, kSourceKeys, where);
   const json::Value& kind = given.get("kind");

   if (position(CombineLists::move_sources(), kind) < 0 || position(mapped(before, &MoveSource::kind), kind) >= 0)
   {
      refuse(where, ".kind: one of ", join(CombineLists::move_sources(), ", "), " (each once)");
   }

   MoveSource made = {};
   made.kind = *kind.text();
   made.limit = integer(given.get(kLimit, 0), 0, CombineLists::kMaxCandidates, where + ".limit");
   json::Value is_on = given.get("on", true);
   json::Value takes_all = given.get("all", false);

   if (is_on.flag() == nullptr || takes_all.flag() == nullptr)
   {
      refuse(where, ": on / all are true or false");
   }

   made.is_on = *is_on.flag();
   made.takes_all = *takes_all.flag();

   if (made.takes_all && made.kind != kLearned)
   {
      refuse(where, ".all: only combine_moves takes the whole list");
   }

   const json::Value& role = given.get(kFrom);
   made.from_place = place_from(role, method, message(where, ".", kFrom, ": a slot role of the method"));

   if (!role.is_null() && made.takes_all)
   {
      refuse(where, ": all takes the whole list; ", kFrom, " reads one input's moves (not both)");
   }

   return made;
}

} // namespace

const std::vector<std::string>& CombineLists::move_sources()
{
   static const std::vector<std::string> kSources = {"known", kLearned, "shared_level_up", "teachable_known"};
   return kSources;
}

const std::vector<std::string>& CombineLists::list_entries()
{
   static const std::vector<std::string> kAll = {kValues, kPlaces};
   return kAll;
}

const std::vector<std::string>& CombineLists::list_names()
{
   static const std::vector<std::string> kAll = {"numbers", kOwnNames, "moves", "passives", "items", "species",
                                                 "types"};
   return kAll;
}

CombineMoves CombineLists::compile_moves(const json::Value& value, int move_slots, const MethodRecord& method,
                                         const std::string& where)
{
   json::Value whole_value = value.is_null() ? json::Value(json::Object()) : value;
   const json::Object& given = check_keys(whole_value, kMovesKeys, where);
   json::Value sources = given.get("sources", json::Array());

   if (sources.array() == nullptr || count_of(*sources.array()) > kMaxSources)
   {
      refuse(where, ".sources: a list of at most ", kMaxSources, " sources");
   }

   CombineMoves made = {};

   for (const json::Value& source : *sources.array())
   {
      made.sources.push_back(compile_source(source, made.sources, method,
                                            message(where, ".sources[", made.sources.size(), "]")));
   }

   const std::vector<std::string>& choosers = CombineCompiler::choosers();
   made.limit = integer(given.get(kLimit, move_slots), 1, move_slots, where + ".limit");
   made.chooser = one_of(given.get(kChooser, choosers[0]), choosers, where + ".chooser");
   json::Value fill = given.get(kFill, true);
   json::Value push = given.get("push", false);

   if (fill.flag() == nullptr || push.flag() == nullptr)
   {
      refuse(where, ": fill / push are true or false");
   }

   made.fill = *fill.flag();
   made.push = *push.flag();
   return made;
}

OrderedMap<int> CombineLists::list_counts(const RecordLayout& layout)
{
   std::vector<std::string> names = RecordLayout::per_stat_roles();
   append(names, mapped(layout.custom, &CustomRole::name));
   OrderedMap<int> found;

   for (const std::string& name : names)
   {
      std::optional<RoleShape> shape = layout.find(name);

      if (shape && shape->count >= kMinElements && shape->count <= kMaxElements && shape->width <= kMaxBits)
      {
         found.add(name, shape->count);
      }
   }

   return found;
}

CombineLists::CombineLists(const BattleInfo& battle, const MethodRecord& method, ValueCompiler& values,
                           const BattleTexts& texts) :
   battle_(battle), method_(method), values_(values), texts_(texts)
{
}

bool CombineLists::is_custom(const std::string& name) const
{
   return contains(mapped(battle_.layout.custom, &CustomRole::name), name);
}

std::vector<CombineList> CombineLists::compile(const json::Value& value, const std::string& where)
{
   std::vector<CombineList> found;

   if (value.is_null())
   {
      return found;
   }

   if (value.array() == nullptr || count_of(*value.array()) > kMaxLists)
   {
      refuse(where, ": a list of at most ", kMaxLists, " lists");
   }

   std::set<std::string> used;

   for (const json::Value& one : *value.array())
   {
      found.push_back(compile_list(one, used, message(where, "[", found.size(), "]")));
   }

   return found;
}

CombineList CombineLists::compile_list(const json::Value& value, std::set<std::string>& used, const std::string& where)
{
   const json::Object& given = check_keys(value, kListKeys, where);
   CombineList made = {};
   std::tie(made.by_place, made.amounts) = check_roles(given, where);
   made.role = *given.text(kRole);
   std::vector<std::string> twice;

   if (!used.insert(made.role).second)
   {
      twice.push_back(made.role);
   }

   if (made.amounts && !used.insert(*made.amounts).second)
   {
      twice.push_back(*made.amounts);
   }

   if (!twice.empty())
   {
      std::ranges::sort(twice);
      refuse(where, ": ", join(twice, ", "), " is in another list of the method already");
   }

   RoleShape shape = battle_.layout.find(made.role).value();
   int64_t highest = battle_.layout.highest_value(made.role);
   made.role_id = shape.id;
   made.count = shape.count;
   made.amounts_id = made.amounts ? battle_.layout.find(*made.amounts).value().id : kNone8;
   made.top = 1;

   if (made.by_place)
   {
      made.top = highest;
   }
   else if (made.amounts)
   {
      made.top = battle_.layout.highest_value(*made.amounts);
   }

   made.from_place = place_from(given.get(kFrom), method_,
                                message(where, ".", kFrom, ": a slot role of the method that takes a record"));
   const std::vector<std::string>& choosers = CombineCompiler::choosers();
   made.chooser = one_of(given.get(kChooser, choosers[0]), choosers, where + ".chooser");
   made.fill = flag(given, kFill, true, where);
   made.amount = kNone16;

   if (const json::Value& amount = given.get(kAmount); !amount.is_null())
   {
      values_.scope.set_entry(made.by_place ? Bounds{0, shape.count - 1} : Bounds{1, highest}, made.top);
      made.amount = values_.compile(amount, ValueKind::Entry, message(method_.name, " ", made.role, " amount"),
                                    message(where, ".", kAmount));
   }

   std::tie(made.name_kind, made.names, made.name_codes) =
      names_of(given.get("names"), contains(RecordLayout::per_stat_roles(), made.role),
               made.by_place ? std::optional(shape.count) : std::nullopt, where + ".names");
   made.limit = integer(given.get(kLimit, shape.count), 1, shape.count, where + ".limit");
   return made;
}

std::pair<bool, std::optional<std::string>> CombineLists::check_roles(const json::Object& given,
                                                                      const std::string& where) const
{
   OrderedMap<int> counts = list_counts(battle_.layout);
   const std::string* role = given.text(kRole);

   if (role == nullptr || !counts.contains(*role))
   {
      refuse(where, ".role: a stored per-stat or custom role of ", kMinElements, " to ", kMaxElements,
             " elements of at most ", kMaxBits, " bits (", listed(counts.names(), "the layout has none"), ")");
   }

   json::Value entries = given.get(kEntries, is_custom(*role) ? kValues : kPlaces);

   if (position(list_entries(), entries) < 0 || (!is_custom(*role) && !entries.is(kPlaces)))
   {
      refuse(where, ".", kEntries, ": one of ", join(list_entries(), ", "), " (a per-stat role: ", kPlaces, ")");
   }

   const json::Value& amounts = given.get(kAmounts);

   if (amounts.is_null())
   {
      return {entries.is(kPlaces), std::nullopt};
   }

   if (!entries.is(kValues))
   {
      refuse(where, ".", kAmounts,
             ": the places are amounts themselves; only a list of values has amounts beside it");
   }

   int count = counts.at(*role);
   const std::string* beside = amounts.text();
   const int* beside_count = beside != nullptr ? counts.find(*beside) : nullptr;

   if (beside_count == nullptr || *beside == *role || !is_custom(*beside) || *beside_count != count)
   {
      refuse(where, ".", kAmounts, ": another custom role of ", count, " elements");
   }

   return {false, *beside};
}

CombineLists::Names CombineLists::names_of(const json::Value& value, bool of_stats, std::optional<int> places,
                                           const std::string& where) const
{
   if (value.is_null())
   {
      return of_stats && !battle_.stats.empty()
         ? Names(kOwnNames, mapped(battle_.stats, &StatInfo::name), mapped(battle_.stats, &StatInfo::label))
         : Names(list_names()[0], {}, {});
   }

   if (position(list_names(), value) >= 0 && !value.is(kOwnNames))
   {
      return {*value.text(), {}, {}};
   }

   const json::Array* own = value.array();
   auto is_label = [](const json::Value& name)
   {
      size_t length = name.text() != nullptr ? character_count(*name.text()) : 0;
      return length >= 1 && length <= static_cast<size_t>(field_compiler::kMaxLabel);
   };

   if (own == nullptr || own->empty() || count_of(*own) > kMaxNames || !std::ranges::all_of(*own, is_label))
   {
      refuse(where, ": one of ", join(without(list_names(), {kOwnNames}), ", "), ", or a list of 1 to ", kMaxNames,
             " texts of at most ", field_compiler::kMaxLabel, " characters");
   }

   if (places && count_of(*own) != *places)
   {
      refuse(where, ": a name for each of the ", *places, " places");
   }

   std::vector<Codes> codes;

   for (const json::Value& name : *own)
   {
      codes.push_back(texts_.text(name, message(where, "[", codes.size(), "]")));
   }

   return {kOwnNames, own->texts(), codes};
}

} // namespace jasper::battles
