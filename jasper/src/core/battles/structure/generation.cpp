/// @file
/// See generation.h.
#include "battles/structure/generation.h"

#include <algorithm>
#include <regex>
#include <set>

#include "battles/battle_kinds.h"
#include "battles/structure/guarded.h"
#include "battles/structure/record.h"
#include "battles/structure/resources.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/progress_compiler.h"
#include "compilers/battles/species_compiler.h"
#include "compilers/battles/when_scope.h"
#include "compilers/rulesets/formula_math.h"
#include "compilers/rulesets/formula_parser.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "text.h"

namespace jasper::battle_edits
{

namespace
{

namespace compilers = battles::generation_compiler;

constexpr const char* kWhere = "battle";
constexpr const char* kNoLayout = "the record layout does not compile (see the Record page)";

/// A ruleset that doesn't compile is reported by the battle's own compile.
Ruleset ruleset_of(const BattleProject& project)
{
   try
   {
      return ruleset_compiler::load(manifests::strip(project.ruleset().data()),
                                    project.ruleset().path().filename().string());
   }
   catch (const ManifestError&)
   {
      return {};
   }
}

} // namespace

GenerationScope GenerationScope::of(const BattleProject& project)
{
   using namespace battles::rules_compiler;
   const json::Object* given = project.data_of("rules").child("rules");
   const json::Array* traits = project.data_of(battle_kinds::kTraits).array(battle_kinds::kTraits);
   battles::RulesInfo rules = {
      .stat_cap = static_cast<int>(given != nullptr ? given->integer("stat_cap", battles::kU16Max) : battles::kU16Max),
      .level_max = given != nullptr ? static_cast<int>(given->integer("level_max", kDefaultLevelMax))
                                    : kDefaultLevelMax,
      .fallback_move = 0,
   };
   return {record::compile(project).layout, ruleset_of(project), rules,
           traits != nullptr ? static_cast<int>(traits->size()) : 0, resources::persist_roles(project),
           fields_of(project).fields};
}

GenerationScope::Fields GenerationScope::fields_of(const BattleProject& project)
{
   constexpr const char* kFields = "species_fields";

   try
   {
      return {.fields = battles::species_compiler::compile_fields(project.data_of(kFields).get(kFields), kWhere)};
   }
   catch (const ManifestError& error)
   {
      return {.problem = error.what()};
   }
}

GenerationScope::Compiled GenerationScope::compile(const json::Value& list, const battles::RecordLayout* with) const
{
   const battles::RecordLayout* held = with != nullptr ? with : layout ? &*layout : nullptr;

   if (held == nullptr)
   {
      return {.problem = kNoLayout};
   }

   try
   {
      return {.entries = compilers::compile(manifests::strip(list), *held, ruleset, rules, traits, kWhere, filled,
                                            fields)};
   }
   catch (const ManifestError& error)
   {
      return {.problem = error.what()};
   }
}

GenerationScope::Entry GenerationScope::compile_entry(const json::Value& entry) const
{
   const json::Object* given = entry.object();
   std::optional<battles::RecordLayout> alone = layout;

   if (alone)
   {
      std::string role = given != nullptr ? given->text_or(generation::kRole, "") : "";
      std::erase_if(alone->unstored, [&](const battles::CustomRole& one) { return one.name != role; });
   }

   json::Array list;
   list.add(entry);
   Compiled made = compile(list, alone ? &*alone : nullptr);
   Entry found;

   if (!made.entries.empty())
   {
      found.entry = made.entries.front();
   }

   if (made.problem)
   {
      found.problem = replaced(*made.problem, message(generation::kKey, "[0]"), generation::kKey);
   }

   return found;
}

namespace generation
{

namespace
{

using battles::GenerationEntry;
using battles::kSpeciesPrefix;
using battles::RecordLayout;

const std::vector<std::pair<std::string, std::string>> kUsualChoices = {
   {kOnFull, "skip"}, {kReceivers, "human_side"}, {kOutsider, "never"},
};

const std::regex& word_pattern()
{
   static const std::regex kPattern("[A-Za-z_][A-Za-z0-9_]*(?:\\.[A-Za-z_][A-Za-z0-9_]*)?");
   return kPattern;
}

std::optional<std::string> usual_choice(const std::string& key)
{
   auto found = std::ranges::find(kUsualChoices, key, [](const auto& one) { return one.first; });
   return found != kUsualChoices.end() ? std::optional(found->second) : std::nullopt;
}

bool is_wide_kind(const std::string& kind)
{
   return std::ranges::any_of(compilers::wide_orders(), [&](const auto& one) { return one.second == kind; });
}

std::pair<std::string, std::string> part_of(const std::string& key)
{
   size_t dot = key.find('.');
   return {key.substr(0, dot), key.substr(dot + 1)};
}

void guarded(const BattleProject& project, const std::string& part, const std::function<void()>& change)
{
   keep_valid([&] { return problem_of(project, part); }, change);
}

json::Array& live(const BattleProject& project)
{
   return project.live(kKey).array_or_new(kKey);
}

/// An entry; throws DocumentError without it.
json::Object& edit_entry(const BattleProject& project, int index)
{
   json::Array& list = live(project);
   json::Object* one = index >= 0 && index < static_cast<int>(list.size()) ? edit_object_at(list, index) : nullptr;

   if (one == nullptr)
   {
      deny("no generation entry ", index, " (0-", static_cast<int>(list.size()) - 1, ")");
   }

   return *one;
}

/// Changes an entry. @param way  how it must fill its role, or null
void write(const BattleProject& project, int index, const char* way, const std::function<void(json::Object&)>& fill)
{
   edit_entry(project, index);
   guarded(project, kKey, [&]
   {
      json::Object& one = edit_entry(project, index);

      if (way != nullptr && way_of(one) != way)
      {
         std::string wanted = way;
         deny("entry ", index, " is not ", wanted == kRandom ? "a random range" : wanted == kConstant ? "a constant"
                                                                                                       : kDerived);
      }

      fill(one);
   });
}

std::optional<GenerationEntry> checked_entry(const BattleProject& project, int index)
{
   json::Object one = edit_entry(project, index);
   GenerationScope::Entry made = GenerationScope::of(project).compile_entry(one);

   if (made.problem)
   {
      throw DocumentError(*made.problem);
   }

   return made.entry;
}

/// How many random numbers an entry takes.
int draws_of(const std::optional<GenerationEntry>& made)
{
   constexpr int kWideDraws = 2;

   if (!made || made->kind == kConstant || made->kind == kDerived)
   {
      return 0;
   }

   int per = made->kind == "random" ? (made->span <= 1 ? 0 : 1) : made->kind == "passive_slot" ? 1 : kWideDraws;
   return per * std::max(made->count, 1);
}

json::Object new_entry(const std::string& role, const std::string& way)
{
   json::Value value = "0";

   if (way == kRandom)
   {
      json::Array range;
      range.add(0);
      range.add(contains(compilers::last_roles(), role) ? kLast : kMax);
      value = std::move(range);
   }
   else if (way == kConstant)
   {
      value = 0;
   }

   return {{kRole, role}, {way, value}};
}

json::Value bound(const std::string& text)
{
   if (std::optional<int64_t> number = written_number(trimmed(text)))
   {
      return *number;
   }

   if (text != kMax && text != kLast)
   {
      deny("a bound is a number, '", kMax, "' or '", kLast, "', got ", json::repr(text));
   }

   return text;
}

void check_way(const std::string& way)
{
   if (!contains(ways(), way))
   {
      deny("an entry fills its role by ", join(ways(), ", "), ", got ", json::repr(way));
   }
}

void check_role(const BattleProject& project, const std::string& role)
{
   std::vector<std::string> roles = role_choices(project);

   if (!contains(roles, role))
   {
      deny("no role ", json::repr(role), " a generation entry may fill (", join(roles, ", "), ")");
   }
}

/// The names a derived entry reads a role as.
std::vector<std::string> input_names(const std::optional<RecordLayout>& layout, const std::string& role)
{
   std::vector<std::string> found;

   if (layout && layout->find(role))
   {
      OrderedMap<battles::RecordInput> inputs = compilers::inputs_of(*layout);

      for (const auto& [name, input] : inputs)
      {
         if (input.role == role)
         {
            found.push_back(name);
         }
      }
   }

   return found;
}

std::vector<std::string> readers(const BattleProject& project, const std::vector<std::string>& wanted)
{
   const json::Array& list = entries(project);
   std::vector<std::string> found;

   for (size_t i = 0; i < list.size(); i++)
   {
      const std::string* text = way_of(list[i]) == kDerived ? list[i].object()->text(kDerived) : nullptr;

      if (text != nullptr)
      {
         std::sregex_iterator words(text->begin(), text->end(), word_pattern());

         if (std::any_of(words, std::sregex_iterator(), [&](const std::smatch& one)
         {
            return contains(wanted, one.str());
         }))
         {
            found.push_back(message(kKey, "[", i, "] (", battles::shown(list[i].object()->get(kRole)), ")"));
         }
      }
   }

   return found;
}

/// Renames words in a derived expression. @return whether it changed
bool rename_words(json::Object& one, const std::map<std::string, std::string>& renamed)
{
   if (one.text(kDerived) == nullptr)
   {
      return false;
   }

   std::string text = *one.text(kDerived);
   std::string now;
   size_t end = 0;

   for (std::sregex_iterator word(text.begin(), text.end(), word_pattern()); word != std::sregex_iterator(); ++word)
   {
      auto start = static_cast<size_t>(word->position());
      auto name = renamed.find(word->str());
      now += text.substr(end, start - end) + (name != renamed.end() ? name->second : word->str());
      end = start + static_cast<size_t>(word->length());
   }

   now += text.substr(end);
   one.set(kDerived, now);
   return now != text;
}

} // namespace

// -- Settings ---------------------------------------------------------------------------------------------------------

const std::vector<std::pair<std::string, std::vector<std::string>>>& choices()
{
   using namespace battles::progress_compiler;
   static const std::vector<std::pair<std::string, std::vector<std::string>>> kChoices = {
      {kOnFull, learn_on_full()}, {kDefaultMoves, default_move_rules()}, {kShare, exp_shares()},
      {kReceivers, exp_receivers()}, {kOutsider, exp_outsiders()},
   };
   return kChoices;
}

std::pair<std::optional<std::string>, bool> choice(const BattleProject& project, const std::string& key)
{
   auto [part, name] = part_of(key);
   const json::Object* given = project.data_of(part).child(part);

   if (given != nullptr && given->contains(name))
   {
      return {text_in(*given, name), false};
   }

   std::optional<std::string> usual = usual_choice(key);
   return {usual, usual.has_value()};
}

void set_choice(const BattleProject& project, const std::string& key, const std::optional<std::string>& value)
{
   auto found = std::ranges::find(choices(), key, [](const auto& one) { return one.first; });

   if (found == choices().end())
   {
      deny("no progression setting ", json::repr(key), " (",
           names_joined(choices(), [](const auto& one) { return one.first; }), ")");
   }

   if (value && !contains(found->second, *value))
   {
      deny(key, ": one of ", join(found->second, ", "), ", got ", json::repr(*value));
   }

   if (!value && !usual_choice(key))
   {
      deny(key, " has no engine default: the game states it (", join(found->second, ", "), ")");
   }

   auto [part, name] = part_of(key);
   guarded(project, part, [&, &part = part, &name = name]
   {
      json::Object& data = project.live(part);
      json::Object& given = data.child_or_new(part);
      put(given, name, value);

      if (given.empty())
      {
         data.remove(part);
      }
   });
}

const std::vector<std::string>& ways()
{
   static const std::vector<std::string> kWays = {kRandom, kConstant, kDerived};
   return kWays;
}

// -- Reading ----------------------------------------------------------------------------------------------------------

std::optional<std::string> problem_of(const BattleProject& project, const std::string& part)
{
   using namespace battles::progress_compiler;
   const json::Value& given = project.data_of(part).get(part);

   if (part == kLearn)
   {
      return battle_edits::problem_of([&] { compile_learn(given, kWhere); });
   }

   if (part == kExperience)
   {
      std::optional<RecordLayout> layout = record::compile(project).layout;
      return layout ? battle_edits::problem_of([&] { compile_experience(given, *layout, kWhere); })
                    : std::optional<std::string>(kNoLayout);
   }

   return GenerationScope::of(project).compile(given).problem;
}

bool is_default(const BattleProject& project)
{
   return project.data_of(kKey).array(kKey) == nullptr;
}

const json::Array& entries(const BattleProject& project)
{
   static const json::Array kNothing;
   const json::Array* list = project.data_of(kKey).array(kKey);
   return list != nullptr ? *list : kNothing;
}

std::optional<std::string> way_of(const json::Value& entry)
{
   const json::Object* given = entry.object();
   std::vector<std::string> found;

   if (given != nullptr)
   {
      found = kept(ways(), [&](const std::string& way) { return given->contains(way); });
   }

   return found.size() == 1 ? std::optional(found[0]) : std::nullopt;
}

std::vector<std::string> role_choices(const BattleProject& project)
{
   std::vector<std::string> filled = compilers::by_engine();
   append(filled, resources::persist_roles(project));
   std::vector<std::string> all = without(RecordLayout::role_names(), RecordLayout::retired_roles());

   if (std::optional<RecordLayout> layout = record::compile(project).layout)
   {
      append(all, mapped(layout->every_custom(), &battles::CustomRole::name));
   }

   return without(all, filled);
}

std::vector<std::string> derived_inputs(const BattleProject& project)
{
   std::optional<RecordLayout> layout = record::compile(project).layout;

   if (!layout)
   {
      return {};
   }

   OrderedMap<battles::RecordInput> inputs = compilers::inputs_of(*layout);
   std::vector<std::string> found = mapped(inputs, [](const auto& one) { return one.first; });
   append(found, mapped(GenerationScope::fields_of(project).fields, [](const battles::SpeciesField& field)
   {
      return kSpeciesPrefix + field.name;
   }));
   found.push_back(compilers::kElement);
   return found;
}

ExpressionNames derived_names(const BattleProject& project)
{
   std::vector<std::string> roles = role_choices(project);
   std::vector<std::string> constants;

   if (!roles.empty())
   {
      json::Object sample = {{kRole, roles[0]}, {kDerived, "0"}};
      GenerationScope::Entry made = GenerationScope::of(project).compile_entry(sample);

      if (made.entry && made.entry->formula)
      {
         constants = mapped(made.entry->formula->constants, [](const auto& one) { return one.first; });
      }
   }

   return {derived_inputs(project), constants, FormulaParser::functions()};
}

std::vector<GenerationRow> rows(const BattleProject& project)
{
   static const json::Object kNothing;
   constexpr size_t kEnds = 2;
   GenerationScope scope = GenerationScope::of(project);
   std::vector<GenerationRow> found;
   int next = 1;

   for (const json::Value& entry : entries(project))
   {
      GenerationScope::Entry made = scope.compile_entry(entry);
      const json::Object& given = entry.object() != nullptr ? *entry.object() : kNothing;
      const json::Array* ends = given.array(kRandom);
      int draws = draws_of(made.entry);
      GenerationRow row = {.index = count_of(found), .role = text_in(given, kRole), .way = way_of(entry), .low = {},
                           .high = {}, .order = text_in(given, kOrder), .is_wide = false,
                           .value = given.get(kConstant), .expression = text_in(given, kDerived), .range = {},
                           .kind = {}, .elements = 0, .draws = draws, .is_species = false,
                           .first = draws > 0 ? std::optional(next) : std::nullopt, .problem = made.problem};

      if (ends != nullptr && ends->size() == kEnds)
      {
         row.low = (*ends)[0];
         row.high = (*ends)[1];
      }

      if (given.array(kRange) != nullptr)
      {
         row.range = *given.array(kRange);
      }

      if (made.entry)
      {
         row.is_wide = is_wide_kind(made.entry->kind);
         row.kind = made.entry->kind;
         row.elements = made.entry->count;
         row.is_species = made.entry->kind == "passive_slot";
      }

      found.push_back(std::move(row));
      next += draws;
   }

   return found;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const std::string& role, const std::string& way, std::optional<int> at)
{
   check_way(way);
   check_role(project, role);

   if (static_cast<int>(entries(project).size()) >= compilers::kMaxEntries)
   {
      deny("at most ", compilers::kMaxEntries, " generation entries (the engine's limit)");
   }

   guarded(project, kKey, [&] { insert_entry(live(project), new_entry(role, way), at); });
}

void remove(const BattleProject& project, int index)
{
   edit_entry(project, index);
   guarded(project, kKey, [&] { live(project).remove_at(static_cast<size_t>(index)); });
}

void move_to(const BattleProject& project, int index, int to)
{
   edit_entry(project, index);

   if (to >= 0 && to < static_cast<int>(live(project).size()) && to != index)
   {
      guarded(project, kKey, [&] { place_entry(live(project), index, to); });
   }
}

void set_role(const BattleProject& project, int index, const std::string& role)
{
   check_role(project, role);
   write(project, index, nullptr, [&](json::Object& one) { one.set(kRole, role); });
}

void set_way(const BattleProject& project, int index, const std::string& way)
{
   check_way(way);
   write(project, index, nullptr, [&](json::Object& one)
   {
      if (way_of(one) != way)
      {
         one = new_entry(battles::shown(one.get(kRole)), way);
      }
   });
}

void set_random(const BattleProject& project, int index, const std::string& low, const std::string& high)
{
   json::Array range;
   range.add(bound(low));
   range.add(bound(high));
   write(project, index, kRandom, [&](json::Object& one) { one.set(kRandom, range); });
}

void set_order(const BattleProject& project, int index, const std::optional<std::string>& order)
{
   const auto& orders = compilers::wide_orders();

   if (order && std::ranges::none_of(orders, [&](const auto& one) { return one.first == *order; }))
   {
      deny("a draw order is one of ", names_joined(orders, [](const auto& one) { return one.first; }), ", got ",
           json::repr(*order));
   }

   write(project, index, kRandom, [&](json::Object& one) { put(one, kOrder, order); });
   std::optional<GenerationEntry> made = checked_entry(project, index);

   if (order && (!made || !is_wide_kind(made->kind)))
   {
      deny("entry ", index, ": only a wide random range (two draws) has a draw order");
   }
}

void set_constant(const BattleProject& project, int index, int64_t value)
{
   write(project, index, kConstant, [&](json::Object& one) { one.set(kConstant, value); });
}

void set_derived(const BattleProject& project, int index, const std::string& expression,
                 const std::optional<json::Array>& range)
{
   if (!is_filled(expression))
   {
      deny("a derived entry needs an expression");
   }

   write(project, index, kDerived, [&](json::Object& one)
   {
      one.set(kDerived, trimmed(expression));
      put(one, kRange, range);
   });
   checked_entry(project, index);
}

void reset(const BattleProject& project)
{
   project.live(kKey).remove(kKey);
}

// -- Trying -----------------------------------------------------------------------------------------------------------

std::vector<std::pair<std::string, int64_t>> species_values(const BattleProject& project,
                                                            const std::optional<std::string>& species)
{
   using battle_kinds::kSpecies;
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;
   const battles::SpeciesInfo* made = nullptr;
   const json::Object* stated = species ? named(project.data_of(kSpecies), kSpecies, *species) : nullptr;
   const json::Object* given = stated != nullptr ? stated->child("fields") : nullptr;
   std::vector<std::pair<std::string, int64_t>> values;

   if (battle && species)
   {
      auto found = std::ranges::find(battle->species, *species, &battles::SpeciesInfo::name);
      made = found != battle->species.end() ? &*found : nullptr;
   }

   for (const battles::SpeciesField& field : GenerationScope::fields_of(project).fields)
   {
      int64_t value = given != nullptr ? given->integer(field.name, field.usual) : field.usual;

      if (made != nullptr)
      {
         // As in the portable version: a compiled creature without the field has 0.
         value = made->fields.contains(field.name) ? made->fields.at(field.name) : 0;
      }

      values.emplace_back(kSpeciesPrefix + field.name, value);
   }

   return values;
}

int64_t preview(const BattleProject& project, int index, const std::map<std::string, int64_t>& values, int element,
                const std::optional<std::string>& species)
{
   const json::Array& list = entries(project);

   if (index < 0 || index >= static_cast<int>(list.size()) || way_of(list[static_cast<size_t>(index)]) != kDerived)
   {
      deny("entry ", index, " is not a derived entry");
   }

   GenerationScope::Entry made = GenerationScope::of(project).compile_entry(list[static_cast<size_t>(index)]);

   if (!made.entry || !made.entry->formula)
   {
      throw DocumentError(made.problem.value_or("the entry draws nothing"));
   }

   Values given;

   for (const std::string& name : derived_inputs(project))
   {
      given[name] = 0;
   }

   for (const auto& [name, value] : species_values(project, species))
   {
      given[name] = value;
   }

   for (const auto& [name, value] : values)
   {
      given[name] = value;
   }

   given[compilers::kElement] = element;
   const Formula& formula = *made.entry->formula;

   try
   {
      return formula.range.clamp(formula_math::evaluate(formula.tree, given, formula.constants));
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }
}

// -- What follows -----------------------------------------------------------------------------------------------------

std::vector<std::string> role_readers(const BattleProject& project, const std::string& role)
{
   return readers(project, input_names(record::compile(project).layout, role));
}

std::vector<int> fillers(const BattleProject& project, const std::string& role)
{
   const json::Array& list = entries(project);
   std::vector<int> found;

   for (size_t i = 0; i < list.size(); i++)
   {
      if (list[i].object() != nullptr && list[i].object()->get(kRole).is(role))
      {
         found.push_back(static_cast<int>(i));
      }
   }

   return found;
}

void rename_role(const BattleProject& project, const std::string& old, const std::string& name,
                 const std::optional<RecordLayout>& layout)
{
   std::map<std::string, std::string> renamed;

   for (const std::string& input : input_names(layout, old))
   {
      renamed[input] = name + input.substr(old.size());
   }

   for (json::Object* one : edit_objects(project.live(kKey), kKey))
   {
      if (one->get(kRole).is(old))
      {
         one->set(kRole, name);
      }

      rename_words(*one, renamed);
   }
}

void drop_role(const BattleProject& project, const std::string& role, bool is_custom)
{
   if (std::vector<std::string> users = role_readers(project, role); !users.empty())
   {
      deny("role ", json::repr(role), " is read by the derived expression of ", join(users, ", "));
   }

   std::vector<int> places = is_custom ? fillers(project, role) : std::vector<int>();

   for (auto place = places.rbegin(); place != places.rend(); ++place)
   {
      live(project).remove_at(static_cast<size_t>(*place));
   }
}

std::vector<std::string> field_readers(const BattleProject& project, const std::string& name)
{
   return readers(project, {kSpeciesPrefix + name});
}

int rename_field(const BattleProject& project, const std::string& old, const std::string& name)
{
   std::vector<json::Object*> all = edit_objects(project.live(kKey), kKey);
   return static_cast<int>(std::ranges::count_if(all, [&](json::Object* one)
   {
      return rename_words(*one, {{kSpeciesPrefix + old, kSpeciesPrefix + name}});
   }));
}

} // namespace generation
} // namespace jasper::battle_edits
