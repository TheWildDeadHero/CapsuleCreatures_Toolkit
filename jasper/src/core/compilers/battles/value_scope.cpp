/// @file
/// See value_scope.h.
#include "compilers/battles/value_scope.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/rulesets/formula_bounds.h"
#include "compilers/rulesets/formula_parser.h"
#include "compilers/rulesets/ruleset_writer.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kHasType = "has_type.";
constexpr const char* kLevelSum = "level_sum";
constexpr const char* kSameSpecies = "same_species";

bool starts_name(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_';
}

bool goes_on(char c)
{
   return starts_name(c) || (c >= '0' && c <= '9');
}

/// @return the names with a dot in an expression, as they come
std::vector<std::string> dotted_names(const std::string& text)
{
   std::vector<std::string> found;

   for (size_t i = 0; i < text.size(); i++)
   {
      if (!starts_name(text[i]))
      {
         continue;
      }

      size_t end = i;
      bool has_dot = false;

      while (end < text.size() && (goes_on(text[end]) || (text[end] == '.' && end + 1 < text.size() &&
                                                          goes_on(text[end + 1]))))
      {
         has_dot = has_dot || text[end] == '.';
         end++;
      }

      if (has_dot)
      {
         found.push_back(text.substr(i, end - i));
      }

      i = end - 1;
   }

   return found;
}

/// @return the ranges of a creature's species, its first stage and its type
std::vector<Bounds> part_ranges(const BattleInfo& battle, int first)
{
   Bounds species = {first, count_of(battle.species)};
   return {species, species, {0, std::max(count_of(battle.names["types"]) - 1, 0)}};
}

std::string part_name(const std::string& part)
{
   return "combine::Part::" + ruleset_writer::camel(part);
}

/// @return how the engine reads what an expression asks about a creature given
std::string code_of(const WhenInput& input, int slot)
{
   switch (input.kind)
   {
   case InputKind::Role:
   {
      std::string get = message("combine::input_role(in, ", slot, ", monster::RoleId{", hex_byte(input.part->id),
                                "}, ", input.part->element, ")");
      return message("static_cast<int32_t>(", WhenInput::masked(get, *input.part), ")");
   }
   case InputKind::Stat:
      return message("combine::input_stat(in, ", slot, ", ", input.index, ")");
   case InputKind::Knows:
      return message("combine::input_knows(in, ", slot, ", ", input.index, ")");
   case InputKind::HasType:
      return message("combine::input_has_type(in, ", slot, ", ", input.index, ")");
   default:
      return message("combine::input_passive(in, ", slot, ")");
   }
}

bool is_of_creature(InputKind kind)
{
   return kind == InputKind::Role || kind == InputKind::Stat || kind == InputKind::Knows ||
          kind == InputKind::Passive || kind == InputKind::HasType;
}

/// @return what can be asked about a candidate or the result
ValueInputs species_inputs(const BattleInfo& battle, const std::string& prefix, const std::string& function)
{
   std::vector<Bounds> ranges = part_ranges(battle, 1);
   ValueInputs found;

   for (size_t i = 0; i < ranges.size(); i++)
   {
      const std::string& part = WhenInput::parts()[i];
      found.set(message(prefix, ".", part),
                {ranges[i], message("combine::", function, "(in, ", part_name(part), ", 0)")});
   }

   for (int i = 0; i < count_of(battle.species_fields); i++)
   {
      const SpeciesField& field = at(battle.species_fields, i);
      found.set(message(prefix, ".", field.name),
                {{0, field.max()}, message("combine::", function, "(in, combine::Part::Field, ", i, ")"), true});
   }

   return found;
}

} // namespace

const std::vector<std::string>& ValueScope::aggregates()
{
   static const std::vector<std::string> kAggregates = {kLevelSum, "level_avg", "level_min", "level_max",
                                                        kSameSpecies};
   return kAggregates;
}

const std::vector<std::string>& ValueScope::entry_parts()
{
   static const std::vector<std::string> kParts = {"value", "best", "sum", kCount, "own"};
   return kParts;
}

std::string ValueScope::type_word(const std::string& name)
{
   return kHasType + word_of(name);
}

ValueScope::ValueScope(const BattleInfo& battle, std::vector<std::string> roles,
                       std::vector<std::optional<int>> places, int least, std::shared_ptr<const WhenScope> record,
                       std::string where) :
   where_(std::move(where)), roles_(std::move(roles)), record_(std::move(record)),
   constants_(battle.growth_rules.scope->constants)
{
   const GrowthInfo& growth = battle.growth_rules;
   std::vector<std::string> types = battle.names["types"];

   for (size_t i = 0; i < roles_.size(); i++)
   {
      if (!places.at(i))
      {
         item_roles_.push_back(roles_[i]);
      }
   }

   for (int i = 0; i < count_of(types); i++)
   {
      type_words_[type_word(at(types, i))] = i;
   }

   auto is_creature = [](const std::optional<int>& place) { return place.has_value(); };
   auto end = places.begin() + std::min<ptrdiff_t>(least, std::ssize(places));
   most_creatures_ = static_cast<int>(std::ranges::count_if(places, is_creature));

   for (int i = 0; i < count_of(roles_); i++)
   {
      add_role(battle, at(roles_, i), i);
   }

   add(kCount, {std::count_if(places.begin(), end, is_creature), most_creatures_}, "static_cast<int32_t>(in.count)");
   add_aggregates(battle.rules.level_max);

   for (size_t i = 0; i < growth.transformation.contexts.size(); i++)
   {
      const ContextValue& context = growth.transformation.contexts[i];
      add(context.name, context.range, message("in.contexts[", i, "]"));
   }

   add_words(battle.species_names(), types, battle.species_fields);
   candidate_ = species_inputs(battle, kCandidate, "candidate_part");
   result_ = species_inputs(battle, kResult, "result_part");
   result_level_ = {{1, battle.rules.level_max}, "static_cast<int32_t>(in.result_level)"};
}

const Constants& ValueScope::constants() const
{
   return constants_;
}

void ValueScope::add(const std::string& name, const Bounds& range, const std::string& code, bool reads_field)
{
   if (!inputs_.add(name, {range, code, reads_field}))
   {
      refuse(where_, ": ", quote(name),
             " names two inputs (a record role and a species field, or a part); rename one");
   }
}

void ValueScope::replace(const std::string& name, const Bounds& range, const std::string& code)
{
   inputs_.set(name, {range, code});
}

bool ValueScope::is_item(const std::string& role) const
{
   return contains(item_roles_, role);
}

void ValueScope::add_role(const BattleInfo& battle, const std::string& role, int slot)
{
   if (is_item(role))
   {
      add(role + ".item", {0, count_of(battle.names["items"])}, message("combine::input_item(in, ", slot, ")"));
      return;
   }

   for (const auto& [name, input] : battle.growth_rules.scope->inputs)
   {
      if (input.part && !input.part->is_one_of_many)
      {
         add(message(role, ".", name), input.range, code_of(input, slot));
      }
   }

   std::vector<Bounds> ranges = part_ranges(battle, 0);

   for (size_t i = 0; i < ranges.size(); i++)
   {
      const std::string& part = WhenInput::parts()[i];
      add(message(role, ".", part), ranges[i], message("combine::input_part(in, ", slot, ", ", part_name(part), ")"));
   }

   for (int i = 0; i < count_of(battle.species_fields); i++)
   {
      const SpeciesField& field = at(battle.species_fields, i);
      add(message(role, ".", field.name), {0, field.max()},
          message("combine::input_field(in, ", slot, ", ", i, ")"), true);
   }
}

void ValueScope::add_aggregates(int level_max)
{
   for (const std::string& name : aggregates())
   {
      Bounds range = {0, level_max};

      if (name == kLevelSum)
      {
         range.high *= most_creatures_;
      }
      else if (name == kSameSpecies)
      {
         range = kBoolRange;
      }

      add(name, range, message("combine::aggregate(in, combine::Aggregate::", ruleset_writer::camel(name), ")"));
   }
}

void ValueScope::add_words(const std::vector<std::string>& species, const std::vector<std::string>& types,
                           const std::vector<SpeciesField>& fields)
{
   for (int i = 0; i < count_of(species); i++)
   {
      add_word(kSpeciesWord + word_of(at(species, i)), i + 1);
   }

   for (int i = 0; i < count_of(types); i++)
   {
      add_word(kTypeWord + word_of(at(types, i)), i);
   }

   for (const SpeciesField& field : fields)
   {
      for (int i = 0; i < count_of(field.values); i++)
      {
         add_word(message(field.name, ".", at(field.values, i)), i);
      }
   }

   for (const auto& [word, value] : record_->constants)
   {
      if (!inputs_.contains(word))
      {
         constants_.emplace(word, value);
      }
   }
}

void ValueScope::add_word(const std::string& word, int value)
{
   if (inputs_.contains(word))
   {
      return;
   }

   if (auto [known, is_new] = constants_.emplace(word, value); !is_new && known->second != value)
   {
      refuse(where_, ": the word ", quote(word), " names two values; rename one");
   }
}

void ValueScope::set_entry(const Bounds& values, int64_t top)
{
   if (contains(roles_, kEntry))
   {
      refuse(where_, ": a method with lists has no slot role ", quote(kEntry), " (a list's amount reads ", kEntry,
             ".*)");
   }

   Bounds amount = {0, top};
   std::vector<Bounds> ranges = {values, amount, {0, top * most_creatures_}, {0, most_creatures_}, amount};
   entry_ = {};

   for (size_t i = 0; i < ranges.size(); i++)
   {
      std::string name = message(kEntry, ".", entry_parts()[i]);
      entry_.set(name, {ranges[i], "in." + name});
   }
}

ValueInputs ValueScope::view(ValueKind kind, const std::string& text) const
{
   ValueInputs found = inputs_;
   auto add_all = [&](const ValueInputs& more)
   {
      for (const auto& [name, input] : more)
      {
         found.set(name, input);
      }
   };

   if (kind == ValueKind::Pick)
   {
      add_all(candidate_);
   }

   if (kind == ValueKind::Level || kind == ValueKind::Fee || kind == ValueKind::Entry)
   {
      add_all(result_);
   }

   if (kind == ValueKind::Fee || kind == ValueKind::Entry)
   {
      found.set(message(kResult, ".level"), result_level_);
   }

   if (kind == ValueKind::Entry)
   {
      add_all(entry_);
   }

   for (const std::string& name : dotted_names(text))
   {
      if (found.contains(name) || constants_.contains(name))
      {
         continue;
      }

      if (std::optional<ValueInput> input = read_name(name, kind))
      {
         found.set(name, *input);
      }
   }

   return found;
}

std::optional<ValueInput> ValueScope::read_name(const std::string& name, ValueKind kind) const
{
   auto [head, tail] = split_once(name, '.');

   if (is_item(head))
   {
      return std::nullopt;
   }

   if (contains(roles_, head))
   {
      const WhenInput* own = record_->inputs.find(tail);
      return own != nullptr && is_of_creature(own->kind)
         ? std::optional(ValueInput{own->range, code_of(*own, index_of(roles_, head))})
         : std::nullopt;
   }

   if (const WhenInput* game = record_->inputs.find(name); game != nullptr && game->kind == InputKind::Game)
   {
      return ValueInput{game->range, game->code()};
   }

   auto type = type_words_.find(tail);

   if (type == type_words_.end())
   {
      return std::nullopt;
   }

   if (head == kCandidate && kind == ValueKind::Pick)
   {
      return ValueInput{kBoolRange, message("combine::candidate_has_type(in, ", type->second, ")")};
   }

   bool has_result = kind == ValueKind::Level || kind == ValueKind::Fee || kind == ValueKind::Entry;
   return head == kResult && has_result
      ? std::optional(ValueInput{kBoolRange, message("combine::result_has_type(in, ", type->second, ")")})
      : std::nullopt;
}

ValueCompiler::ValueCompiler(std::vector<ValueExpression>& expressions, ValueScope own_scope) :
   scope(std::move(own_scope)), expressions_(expressions)
{
}

int ValueCompiler::compile(const json::Value& value, ValueKind kind, const std::string& owner,
                           const std::string& where)
{
   if (value.text() == nullptr || trimmed(*value.text()).empty())
   {
      refuse(where, ": an expression (the ruleset language)");
   }

   ValueInputs inputs = scope.view(kind, *value.text());
   Ranges ranges;

   for (const auto& [name, input] : inputs)
   {
      ranges[name] = input.range;
   }

   ValueExpression made = {};
   made.tree = FormulaParser::parse(value, inputs.names(), scope.constants(), where);
   bounds_of(made.tree, ranges, scope.constants(), where);
   made.expr = *value.text();
   made.owner = owner;
   made.constants = scope.constants();

   for (const std::string& name : made.tree.used_inputs())
   {
      const ValueInput& input = inputs.at(name);
      made.codes[name] = input.code;
      made.reads_fields = made.reads_fields || input.reads_field;
   }

   expressions_.push_back(std::move(made));

   if (expressions_.size() > kMaxExpressions)
   {
      refuse(where, ": more than ", kMaxExpressions, " combination expressions");
   }

   return count_of(expressions_) - 1;
}

int ValueCompiler::compile_number(const json::Value& value, int64_t most, ValueKind kind, const std::string& owner,
                                  const std::string& where)
{
   return compile(value.text() != nullptr ? value : std::to_string(integer(value, 1, most, where)), kind, owner,
                  where);
}

} // namespace jasper::battles
