/// @file
/// See combine_compiler.h.
#include "compilers/battles/combine_compiler.h"

#include <algorithm>
#include <set>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_lists.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/when_rules.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kWhen = "when";
constexpr const char* kChance = "chance";
constexpr const char* kWeight = "weight";
constexpr const char* kRecipe = "recipe";
constexpr const char* kTable = "table";
constexpr const char* kPick = "pick";
constexpr const char* kExpression = "expression";
constexpr const char* kResult = "result";
constexpr const char* kValue = "value";
constexpr const char* kFirst = "first";
constexpr const char* kLost = "lost";
constexpr const char* kHeldRole = "held_item";
constexpr const char* kType = GroupValues::kType;
constexpr const char* kCycleSteps = "cycle_steps";

/// @name A method's flags
///@{
constexpr int kFills = 1;
constexpr int kAllowsEggs = 2;
constexpr int kPushes = 4;
constexpr int kUsesBoxes = 8;
///@}

const Keys kValueKeys = {kValue};
const Keys kChanceKeys = {kValue, "out_of"};
const Keys kPickKeys = {"where", "order", "choose", "else"};
const Keys kMomentKeys = {"unfit", "incompatible", "refused", "no_room", "combined", "not_enough"};
const Keys kRuleKeys = {kRecipe, kResult, kTable, kPick, kExpression, kWhen, kChance, kWeight};

bool all_differ(const json::Array& list)
{
   return distinct(mapped(list, shown)).size() == list.size();
}

std::vector<std::vector<int>> moves_of(const BattleInfo& battle, const json::Array& species)
{
   std::vector<std::string> names = battle.names["moves"];
   std::vector<std::vector<int>> found;

   for (const SpeciesInfo& one : battle.species)
   {
      int i = place_of_first(species, [&](const json::Value& entry) { return value_in(entry, "name").is(one.name); });
      const json::Object& entry = object_in(species[static_cast<size_t>(i)]);
      std::string place = message(battle.name, ": species[", i, "] (", shown(entry.get("name")), ").combine_moves");
      json::Value moves = entry.get("combine_moves", json::Array());

      if (moves.array() == nullptr || count_of(*moves.array()) > CombineCompiler::kMaxMoves ||
          !all_differ(*moves.array()))
      {
         refuse(place, ": a list of move names (each once), at most ", CombineCompiler::kMaxMoves);
      }

      found.push_back(mapped(*moves.array(), [&](const json::Value& move)
      {
         int number = position(names, move);

         if (number < 0)
         {
            refuse(place, ": ", quote(move), " is not a move");
         }

         return number;
      }));
   }

   return found;
}

/// @return the number of an optional {"value": expression}, or kNone16
int compile_value(const json::Value& value, ValueCompiler& values, ValueKind kind, const std::string& owner,
                  const std::string& place)
{
   return value.is_null()
      ? kNone16
      : values.compile(check_keys(value, kValueKeys, place).get(kValue), kind, owner, place + ".value");
}

} // namespace

const std::vector<std::string>& CombineCompiler::kinds()
{
   static const std::vector<std::string> kAll = {kNursery, kImmediate};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::deliveries()
{
   static const std::vector<std::string> kAll = {kImmediate, kEgg};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::afterwards()
{
   static const std::vector<std::string> kAll = {"kept", "consumed"};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::slot_afterwards()
{
   static const std::vector<std::string> kAll = {"kept", "consumed", "changed"};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::held_items()
{
   static const std::vector<std::string> kAll = {kLost, "bag", kResult};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::choosers()
{
   static const std::vector<std::string> kAll = {"ordered", "random", "player"};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::rule_kinds()
{
   static const std::vector<std::string> kAll = {kRecipe, kTable, kExpression};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::pick_choices()
{
   static const std::vector<std::string> kAll = {kFirst, "last", "random", kEvery};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::pick_else()
{
   static const std::vector<std::string> kAll = {"none", kFirst, "last"};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::result_choosers()
{
   static const std::vector<std::string> kAll = {kFirst, "player", "random", "best"};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::matcher_kinds()
{
   static const std::vector<std::string> kAll = {"species", "field", kType, kAny, kWhen, kItem};
   return kAll;
}

const std::vector<std::string>& CombineCompiler::moments()
{
   static const std::vector<std::string> kAll = {"unfit", "incompatible", "refused", "no_room", "combined",
                                                 "not_enough"};
   return kAll;
}

CombineInfo CombineCompiler::compile(BattleInfo& battle, const std::vector<MethodRecord>& records,
                                     const json::Array& species, const BattleTexts& texts)
{
   CombineInfo combine;
   combine.moves = moves_of(battle, species);

   if (records.empty())
   {
      return combine;
   }

   combine.scope = record_scope(battle);
   CombineCompiler compiler(battle, combine, texts);

   for (size_t i = 0; i < records.size(); i++)
   {
      combine.methods.push_back(compiler.compile(
         records[i], message(battle.structure_name, ": ", kKey, "[", i, "] (", records[i].name, ")")));
   }

   combine.first_stages = first_stages(battle);
   return combine;
}

CombineCompiler::CombineCompiler(BattleInfo& battle, CombineInfo& combine, const BattleTexts& texts) :
   battle_(battle), combine_(combine), texts_(texts), groups_(battle.species_fields, battle.names["types"])
{
}

std::vector<int> CombineCompiler::first_stages(const BattleInfo& battle)
{
   int count = count_of(battle.species);
   std::vector<int> parents(battle.species.size(), kNone16);

   for (int i = 0; i < count_of(battle.growth_rules.species); i++)
   {
      for (const TransformInfo& change : at(battle.growth_rules.species, i).transforms)
      {
         int& parent = parents.at(static_cast<size_t>(change.into));

         if (parent == kNone16 && change.into != i)
         {
            parent = i;
         }
      }
   }

   std::vector<int> found;

   for (int i = 0; i < count; i++)
   {
      int stage = i;

      for (int steps = 0; at(parents, stage) != kNone16 && steps < count; steps++)
      {
         stage = at(parents, stage);
      }

      found.push_back(stage);
   }

   return found;
}

std::shared_ptr<const WhenScope> CombineCompiler::record_scope(const BattleInfo& battle)
{
   auto scope = std::make_shared<WhenScope>(*battle.growth_rules.scope);
   std::vector<std::string> moves = battle.names["moves"];
   std::vector<std::string> passives = battle.names["passives"];
   std::vector<std::string> species = battle.species_names();
   std::vector<std::string> types = battle.names["types"];
   Bounds stages = {1, count_of(species)};
   auto add = [&](const std::string& name, WhenInput input)
   {
      if (!scope->constants.contains(name))
      {
         scope->inputs.add(name, std::move(input));
      }
   };
   auto add_words = [&](const std::vector<std::string>& names, auto word, int first)
   {
      for (int i = 0; i < count_of(names); i++)
      {
         std::string one = word(at(names, i));

         if (!scope->inputs.contains(one))
         {
            scope->constants.emplace(one, i + first);
         }
      }
   };

   for (int i = 0; i < count_of(moves); i++)
   {
      add(field_compiler::move_word(at(moves, i)), {kBoolRange, InputKind::Knows, i});
   }

   add(field_compiler::kPassive, {{0, count_of(passives)}, InputKind::Passive});

   for (int i = 0; i < count_of(battle.references); i++)
   {
      const GameReference& reference = at(battle.references, i);
      add(reference.word(), {reference.range(), InputKind::Game, i});
   }

   std::vector<Bounds> ranges = {stages, stages, {0, std::max(count_of(types) - 1, 0)}};

   for (int i = 0; i < count_of(ranges); i++)
   {
      add(at(WhenInput::parts(), i), {at(ranges, i), InputKind::Part, i});
   }

   for (int i = 0; i < count_of(types); i++)
   {
      add(ValueScope::type_word(at(types, i)), {kBoolRange, InputKind::HasType, i});
   }

   add_words(passives, field_compiler::passive_word, 1);
   add_words(species, [](const std::string& name) { return ValueScope::kSpeciesWord + word_of(name); }, 1);
   add_words(types, [](const std::string& name) { return ValueScope::kTypeWord + word_of(name); }, 0);

   for (const SpeciesField& field : battle.species_fields)
   {
      add_words(field.values, [&](const std::string& name) { return message(field.name, ".", name); }, 0);
   }

   return scope;
}

int CombineCompiler::add_condition(const std::string& text, const std::string& owner, const std::string& place)
{
   GrowthInfo& growth = battle_.growth_rules;
   int number = growth.add(when_rules::compile(text, json::Array{field_compiler::kLeadTrigger}, combine_.scope,
                                               place, owner));

   if (growth.rules.size() > GrowthCompiler::kMaxRules)
   {
      refuse(place, ": more than ", GrowthCompiler::kMaxRules, " conditions in all");
   }

   return number;
}

CombineMethod CombineCompiler::compile(const MethodRecord& method, const std::string& place)
{
   const json::Object& given = method.source;
   ValueCompiler values(combine_.expressions,
                        ValueScope(battle_, method.roles, method.places, method.min, combine_.scope, place));
   CombineMethod made = {};
   made.record = method;
   made.afterwards = one_of(given.get(kAfterwards, afterwards()[0]), afterwards(), place + ".afterwards");
   made.slots = compile_slots(method, made.afterwards, values, place);
   made.held_items = held_rule(given.get(kHeld, kLost), method.kind, message(place, ".", kHeld));
   made.odds = compile_value(given.get("odds"), values, ValueKind::Base, method.name + " odds", place + ".odds");
   made.fee = compile_value(given.get("fee"), values, ValueKind::Fee, method.name + " fee", place + ".fee");
   made.level = values.compile(given.get("level", kDefaultLevel), ValueKind::Level, method.name + " level",
                               place + ".level");
   made.tables = combine_tables::compile(given.get("tables"), method, groups_, place + ".tables");
   json::Value results = given.get("results", json::Array());

   if (results.array() == nullptr || results.array()->empty() || count_of(*results.array()) > kMaxRules)
   {
      refuse(place, ".results: 1 to ", kMaxRules, " result rules");
   }

   made.result_chooser = one_of(given.get(kResultChooser, kFirst), result_choosers(),
                                message(place, ".", kResultChooser));

   for (const json::Value& rule : *results.array())
   {
      size_t i = made.rules.size();
      made.rules.push_back(
         compile_rule(rule, {method, made.tables, values, made.result_chooser != kFirst,
                             message(method.name, " rule ", i), message(place, ".results[", i, "]")}));
   }

   made.delivery = one_of(given.get("delivery", kImmediate), deliveries(), place + ".delivery");
   bool eggs = flag(given, "allow_eggs", false, place);

   if (given.contains(kCycleSteps) && made.delivery != kEgg)
   {
      refuse(place, ".cycle_steps: only a method delivering eggs counts egg cycles");
   }

   int cycle = integer(given.get(kCycleSteps, kDefaultCycleSteps), 1, kU16Max, place + ".cycle_steps");
   made.cycle_steps = made.delivery == kEgg ? cycle : 0;
   made.moves = CombineLists::compile_moves(given.get("moves"), battle_.layout.move_slots, method, place + ".moves");
   made.lists = CombineLists(battle_, method, values, texts_).compile(given.get(kLists), message(place, ".", kLists));
   bool boxes = flag(given, kFromBoxes, false, place);

   if (boxes && method.kind == kNursery)
   {
      refuse(place, ".", kFromBoxes, ": a nursery method takes the records left in its nursery");
   }

   made.label = texts_.text(method.label, place + ".label");
   made.flags = (made.moves.fill ? kFills : 0) | (eggs ? kAllowsEggs : 0) | (made.moves.push ? kPushes : 0) |
                (boxes ? kUsesBoxes : 0);
   made.messages = message_numbers(given.get("messages"), place + ".messages");
   return made;
}

std::vector<CombineSlot> CombineCompiler::compile_slots(const MethodRecord& method, const std::string& after,
                                                        ValueCompiler& values, const std::string& place)
{
   std::vector<CombineSlot> takes;
   auto place_at = [&](size_t i) { return message(place, ".inputs.slots[", i, "]"); };

   for (const json::Object& slot : method.slots)
   {
      takes.push_back(slot_of(slot, after, place_at(takes.size())));
   }

   for (size_t i = 0; i < takes.size(); i++)
   {
      if (const std::string* needed = method.slots[i].text("requires"))
      {
         takes[i].condition = add_condition(*needed, message(kKey, ":", method.name, ".", method.roles[i]),
                                            place_at(i) + ".requires");
      }
   }

   for (size_t i = 0; i < takes.size(); i++)
   {
      const json::Value& quantity = method.slots[i].get(kQuantity);

      if (!quantity.is_null() && !(quantity == json::Value(1)))
      {
         takes[i].quantity = values.compile_number(quantity, kNone16, ValueKind::Base,
                                                   message(method.name, " ", method.roles[i], " quantity"),
                                                   message(place_at(i), ".", kQuantity));
      }
   }

   return takes;
}

CombineSlot CombineCompiler::slot_of(const json::Object& slot, const std::string& after,
                                     const std::string& place) const
{
   CombineSlot made = {};
   made.afterwards = slot.text_or(kAfterwards, after);

   if (!slot.contains(kItem))
   {
      return made;
   }

   made.takes_item = true;
   const json::Value& given = slot.get(kItem);

   if (given.is(kAny) && !contains(battle_.names["items"], kAny))
   {
      made.takes_any = true;
      return made;
   }

   std::string item_place = message(place, ".", kItem);
   json::Array names = given.array() != nullptr ? *given.array() : json::Array{given};

   if (names.empty() || count_of(names) > kMaxSlotItems || !all_differ(names))
   {
      refuse(item_place, ": an item, a list of 1 to ", kMaxSlotItems, " different items or ", quote(kAny));
   }

   made.items = mapped(names, [&](const json::Value& name) { return item_number(name, item_place); });
   return made;
}

int CombineCompiler::item_number(const json::Value& name, const std::string& place) const
{
   int index = position(battle_.names["items"], name);

   if (index < 0)
   {
      refuse(place, ": ", quote(name), " is not an item");
   }

   return index + 1;
}

std::string CombineCompiler::held_rule(const json::Value& value, const std::string& kind,
                                       const std::string& place) const
{
   std::string rule = one_of(value, held_items(), place);

   if (rule != kLost && kind != kImmediate)
   {
      refuse(place, ": a nursery has no bag at hand; only ", quote(kLost));
   }

   if (rule != kLost && !contains(battle_.layout.roles, kHeldRole))
   {
      refuse(place, ": the monster layout has no ", kHeldRole, " role");
   }

   return rule;
}

std::vector<int> CombineCompiler::message_numbers(const json::Value& value, const std::string& place) const
{
   json::Value whole_value = value.is_null() ? json::Value(json::Object()) : value;
   const json::Object& given = check_keys(whole_value, kMomentKeys, place);
   std::vector<int> numbers;

   for (const std::string& moment : moments())
   {
      const json::Value& key = given.get(moment);
      int number = key.is_null() ? kNone8 : position(battle_.names.messages(), key);

      if (number < 0 || key.is(battle_messages::kAbsent))
      {
         refuse(place, ".", moment, ": ", quote(key), " is not one of the battle's messages");
      }

      numbers.push_back(number);
   }

   return numbers;
}

CombineRule CombineCompiler::compile_rule(const json::Value& value, const RuleScope& scope)
{
   const json::Object& given = check_keys(value, kRuleKeys, scope.place);
   std::vector<std::string> named = kept(rule_kinds(), [&](const std::string& kind) { return given.contains(kind); });

   if (named.size() != 1)
   {
      refuse(scope.place, ": one of recipe (with result), table (with pick) or expression");
   }

   CombineRule rule = {};
   rule.kind = named[0];
   compile_odds(rule, given, scope);

   if (rule.kind == kRecipe)
   {
      compile_recipe(rule, given, scope);
   }
   else if (rule.kind == kTable)
   {
      compile_table_rule(rule, given, scope);
   }
   else
   {
      rule.expression = scope.values.compile(given.get(kExpression), ValueKind::Base, scope.owner + " expression",
                                             scope.place + ".expression");
   }

   if (rule.kind != kRecipe && given.contains(kResult))
   {
      refuse(scope.place, ".result: only a recipe names its result");
   }

   if (rule.kind != kTable && given.contains(kPick))
   {
      refuse(scope.place, ".pick: only a table rule picks");
   }

   return rule;
}

void CombineCompiler::compile_odds(CombineRule& rule, const json::Object& given, const RuleScope& scope) const
{
   const std::string& place = scope.place;

   if (given.contains(kWhen))
   {
      rule.when = scope.values.compile(given.get(kWhen), ValueKind::Base, scope.owner + " when", place + ".when");
   }

   if (const json::Value& odds = given.get(kChance); !odds.is_null())
   {
      std::string odds_place = message(place, ".", kChance);
      const json::Object& own = check_keys(odds, kChanceKeys, odds_place);
      rule.out_of = integer(own.get("out_of", kDefaultOutOf), 1, kNone16, odds_place + ".out_of");
      rule.chance = scope.values.compile(own.get(kValue), ValueKind::Base, scope.owner + " chance",
                                         odds_place + ".value");
   }

   if (given.contains(kWeight) && !scope.offers)
   {
      refuse(place, ".", kWeight, ": only a method whose ", kResultChooser, " is not ", quote(kFirst),
             " weighs its results");
   }

   if (const json::Value& weight = given.get(kWeight); !weight.is_null())
   {
      rule.weight = scope.values.compile_number(weight, kNone16, ValueKind::Fee, scope.owner + " weight",
                                                message(place, ".", kWeight));
   }
}

void CombineCompiler::compile_recipe(CombineRule& rule, const json::Object& given, const RuleScope& scope)
{
   const json::Array* recipe = given.array(kRecipe);
   const MethodRecord& method = scope.method;

   if (recipe == nullptr || count_of(*recipe) < method.min || count_of(*recipe) > method.max)
   {
      refuse(scope.place, ".recipe: ", method.min, " to ", method.max, " matchers (one per input)");
   }

   for (const json::Value& one : *recipe)
   {
      rule.matchers.push_back(compile_matcher(one, message(kKey, ":", scope.owner),
                                              message(scope.place, ".recipe[", rule.matchers.size(), "]")));
   }

   rule.result = species_number(given.get(kResult));

   if (rule.result < 0)
   {
      refuse(scope.place, ".result: a species");
   }

   rule.result_name = *given.text(kResult);
}

int CombineCompiler::species_number(const json::Value& name) const
{
   return position(battle_.species_names(), name);
}

CombineMatcher CombineCompiler::compile_matcher(const json::Value& value, const std::string& owner,
                                                const std::string& place)
{
   if (value.text() != nullptr)
   {
      int species = species_number(value);

      if (species < 0 && value.is(kAny))
      {
         return {kAny, kNone8, 0};
      }

      if (species < 0)
      {
         refuse(place, ": ", quote(value), " is not a species");
      }

      return {matcher_kinds()[0], kNone8, species};
   }

   if (value.object() == nullptr || value.object()->size() != 1)
   {
      refuse(place, ": a species name, ", quote(kAny), R"(, {FIELD: VALUE}, {"type": TYPE}, {")", kItem,
             R"(": ITEM} or {")", kWhen, R"(": EXPR})");
   }

   const auto& [key, wanted] = *value.object()->begin();
   bool is_field = groups_.has_field(key);

   if (key == kWhen && !is_field)
   {
      if (wanted.text() == nullptr || trimmed(*wanted.text()).empty())
      {
         refuse(place, ".", kWhen, ": an expression over the input's record");
      }

      return {kWhen, kNone8, add_condition(*wanted.text(), owner, message(place, ".", kWhen))};
   }

   if (key == kItem && !is_field)
   {
      return {kItem, kNone8, item_number(wanted, message(place, ".", kItem))};
   }

   if (key != kType && !is_field)
   {
      refuse(place, ": ", quote(key), " is not a species field (", listed(groups_.names(), "none declared"), ")");
   }

   return {key == kType ? kType : "field", groups_.number_of(key), groups_.value(wanted, key, place)};
}

void CombineCompiler::compile_table_rule(CombineRule& rule, const json::Object& given, const RuleScope& scope) const
{
   std::vector<std::string> names = mapped(scope.tables, &CombineTable::name);
   rule.table = position(names, given.get(kTable));

   if (rule.table < 0)
   {
      refuse(scope.place, ".table: one of the method's tables (", listed(names), ")");
   }

   rule.pick = compile_pick(given.get(kPick), scope.values, scope.owner + " pick", scope.place + ".pick");

   if (rule.pick->choose == kEvery && !scope.offers)
   {
      refuse(scope.place, ".pick.choose: ", quote(kEvery), " needs a method whose ", kResultChooser, " is not ",
             quote(kFirst));
   }
}

CombinePick CombineCompiler::compile_pick(const json::Value& value, ValueCompiler& values, const std::string& owner,
                                          const std::string& place) const
{
   json::Value whole_value = value;

   if (value.text() != nullptr)
   {
      whole_value = json::Object{{"where", value}};
   }
   else if (value.is_null())
   {
      whole_value = json::Object();
   }

   const json::Object& given = check_keys(whole_value, kPickKeys, place);
   CombinePick made = {};

   if (const json::Value& where = given.get("where"); !where.is_null())
   {
      made.condition = values.compile(where, ValueKind::Pick, owner, place + ".where");
   }

   json::Value order = given.get("order", kIndex);

   if (!order.is(kIndex) && !groups_.has_field(order))
   {
      refuse(place, ".order: ", quote(kIndex), " or a species field (", listed(groups_.names()), ")");
   }

   made.order = order.is(kIndex) ? kNone8 : groups_.number_of(*order.text());
   made.choose = one_of(given.get("choose", kFirst), pick_choices(), place + ".choose");
   made.other = one_of(given.get("else", pick_else()[0]), pick_else(), place + ".else");
   return made;
}

} // namespace jasper::battles
