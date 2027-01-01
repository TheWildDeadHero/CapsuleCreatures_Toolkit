/// @file
/// See when_scope.h.
#include "compilers/battles/when_scope.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/source_lines.h"
#include "compilers/rulesets/ruleset_writer.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kItemPrefix = "item.";
constexpr const char* kSpeciesKey = "species_key";

} // namespace

std::string word_of(const std::string& name)
{
   return lowered(ident(name));
}

const std::vector<std::string>& WhenInput::parts()
{
   static const std::vector<std::string> kParts = {"species", "base", "type"};
   return kParts;
}

std::string WhenInput::masked(const std::string& get, const RecordPart& part)
{
   return part.mask != 0
      ? message("(", get, " >> ", part.shift, ") & ", bare_hex(static_cast<uint32_t>(part.mask)), "u")
      : get;
}

std::string WhenInput::code() const
{
   switch (kind)
   {
   case InputKind::Role:
   {
      std::string get = message("battle::record_value(*in.rec, monster::RoleId{", part->id, "}, ", part->element, ")");
      return message("static_cast<int32_t>(", masked(get, *part), ")");
   }
   case InputKind::Stat:
      return message("static_cast<int32_t>(in.stats[", index, "])");
   case InputKind::Field:
      return message("rules::species_field_of(static_cast<int32_t>(in.species), ", index, ")");
   case InputKind::Trigger:
      return "static_cast<int32_t>(in.ctx->trigger)";
   case InputKind::Item:
      return "static_cast<int32_t>(in.ctx->item)";
   case InputKind::Knows:
      return message("rules::member_knows(in, ", index, ")");
   case InputKind::Passive:
      return "rules::member_passive(in)";
   case InputKind::Game:
      return message("rules::field_state(", index, ")");
   case InputKind::Part:
      return message("rules::member_part(in, combine::Part::", ruleset_writer::camel(at(parts(), index)), ")");
   case InputKind::HasType:
      return message("rules::member_has_type(in, ", index, ")");
   default:
      return message("in.ctx->values[", index, "]");
   }
}

const std::vector<std::string>& WhenScope::triggers()
{
   static const std::vector<std::string> kTriggers = {"level_up", "item_use", "trade", "after_battle", "script"};
   return kTriggers;
}

WhenScope::WhenScope(const BattleInfo& battle, const std::vector<ContextValue>& contexts, const std::string& where) :
   constants(generation_compiler::constants_of(battle.ruleset, battle.rules))
{
   std::vector<std::string> stats = mapped(battle.stats, &StatInfo::name);
   add_roles(battle.layout, stats);

   for (int i = 0; i < count_of(stats); i++)
   {
      inputs.set(kStatPrefix + at(stats, i), {{0, kU16Max}, InputKind::Stat, i});
   }

   for (int i = 0; i < count_of(battle.species_fields); i++)
   {
      const SpeciesField& field = at(battle.species_fields, i);
      inputs.set(kSpeciesPrefix + field.name, {{0, field.max()}, InputKind::Field, i});
   }

   std::vector<std::string> items = battle.names["items"];
   inputs.set(kTrigger, {{0, count_of(triggers()) - 1}, InputKind::Trigger});
   inputs.set(kItem, {{0, count_of(items)}, InputKind::Item});

   for (int i = 0; i < count_of(contexts); i++)
   {
      inputs.set(at(contexts, i).name, {at(contexts, i).range, InputKind::Context, i});
   }

   add_words(items, contexts, where);
}

Ranges WhenScope::ranges() const
{
   Ranges found;

   for (const auto& [name, input] : inputs)
   {
      found[name] = input.range;
   }

   return found;
}

std::map<std::string, std::string> WhenScope::codes() const
{
   std::map<std::string, std::string> found;

   for (const auto& [name, input] : inputs)
   {
      found[name] = input.code();
   }

   return found;
}

void WhenScope::add_roles(const RecordLayout& layout, const std::vector<std::string>& stats)
{
   std::vector<std::string> custom = mapped(layout.custom, &CustomRole::name);
   std::vector<std::string> names = without(RecordLayout::role_names(), custom);
   append(names, mapped(layout.every_custom(), &CustomRole::name));
   auto add = [&](const std::string& name, const Bounds& range, RecordPart part)
   {
      inputs.set(name, {range, InputKind::Role, 0, std::move(part)});
   };

   for (const std::string& name : names)
   {
      std::optional<RoleShape> role = layout.find(name) ? layout.find(name) : layout.find_unstored(name);

      if (!role || name == kSpeciesKey)
      {
         continue;
      }

      Bounds whole = {0, layout.highest_value(name)};
      bool is_custom = contains(custom, name);

      if (role->count == 1 && role->width > kMaxWholeBits)
      {
         add(name + "_hi", {0, kHalfMask}, {name, role->id, 0, kHalfBits, kHalfMask});
         add(name + "_lo", {0, kHalfMask}, {name, role->id, 0, 0, kHalfMask});
      }
      else if (role->count == 1)
      {
         add(name, whole, {name, role->id, 0, 0, 0});
      }
      else if (contains(RecordLayout::per_stat_roles(), name) && role->count == count_of(stats))
      {
         add_elements(name, *role, whole, stats);
      }
      else if (is_custom && role->width <= kMaxWholeBits)
      {
         std::vector<std::string> numbers;

         for (int i = 0; i < role->count; i++)
         {
            numbers.push_back(std::to_string(i));
         }

         add_elements(name, *role, whole, numbers);
      }
   }
}

void WhenScope::add_elements(const std::string& name, const RoleShape& role, const Bounds& range,
                             const std::vector<std::string>& elements)
{
   for (int i = 0; i < count_of(elements); i++)
   {
      inputs.set(message(name, ".", at(elements, i)),
                 {range, InputKind::Role, 0, RecordPart{name, role.id, i, 0, 0, true}});
   }
}

void WhenScope::add_words(const std::vector<std::string>& items, const std::vector<ContextValue>& contexts,
                          const std::string& where)
{
   OrderedMap<int> words;

   for (int i = 0; i < count_of(triggers()); i++)
   {
      words.add(at(triggers(), i), i);
   }

   for (int i = 0; i < count_of(items); i++)
   {
      std::string word = word_of(at(items, i));
      words.set(kItemPrefix + word, i + 1);
      words.add(word, i + 1);
   }

   for (const ContextValue& context : contexts)
   {
      for (int i = 0; i < count_of(context.values); i++)
      {
         const std::string& value = at(context.values, i);

         if (!words.add(value, i) && words.at(value) != i)
         {
            refuse(where, ": the word ", quote(value), " names two values (a trigger, an item or another context "
                   "value); rename one");
         }
      }
   }

   for (const auto& [word, value] : words)
   {
      if (inputs.contains(word))
      {
         // An item's short word gives way to an input; the other words can't.
         if (word.starts_with(kItemPrefix) || contains(triggers(), word))
         {
            refuse(where, ": the word ", quote(word), " is also an input name; rename that role or field");
         }
      }
      else if (!constants.emplace(word, value).second && constants.at(word) != value)
      {
         refuse(where, ": the word ", quote(word), " is also a ruleset constant");
      }
   }
}

} // namespace jasper::battles
