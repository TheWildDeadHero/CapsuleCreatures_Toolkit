/// @file
/// See method_records.h.
#include "compilers/battles/method_records.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battles::method_records
{

namespace
{

constexpr const char* kInputs = "inputs";
constexpr const char* kCount = "count";
constexpr const char* kSlots = "slots";
constexpr const char* kRequires = "requires";
constexpr const char* kWhen = "when";
constexpr const char* kValue = "value";
constexpr const char* kItem = CombineCompiler::kItem;
constexpr const char* kQuantity = CombineCompiler::kQuantity;
constexpr const char* kAfterwards = CombineCompiler::kAfterwards;

const Keys kMethodKeys = {
   "name", "label", "kind", kInputs, "odds", "fee", "tables", "results", "level", "moves", kAfterwards,
   CombineCompiler::kHeld, "delivery", "allow_eggs", CombineCompiler::kFromBoxes, "messages", "cycle_steps",
   CombineCompiler::kResultChooser, CombineCompiler::kLists,
};
const Keys kInputsKeys = {kCount, kSlots};
const Keys kSlotKeys = {"role", kRequires, kItem, kQuantity, kAfterwards};

/// The fewest and most inputs of a method.
struct Count
{
   int min;
   int max;
};

Count count_in(const json::Value& value, int most, const std::string& place)
{
   json::Value low = value;
   json::Value high = value;

   if (const json::Array* pair = value.array())
   {
      bool is_pair = pair->size() == kPair;
      low = is_pair ? (*pair)[0] : json::Value();
      high = is_pair ? (*pair)[1] : json::Value();
   }

   const int64_t* least = low.integer();
   const int64_t* highest = high.integer();

   if (least == nullptr || highest == nullptr || *least < 1 || *least > *highest || *highest > most)
   {
      refuse(place, ": N or [min, max], 1 to ", most, " (the platform's max_combine_inputs)");
   }

   return {static_cast<int>(*least), static_cast<int>(*highest)};
}

/// Checks what depends on whether a slot takes an item.
void check_kind(const json::Object& slot, const std::string& kind, const std::string& place)
{
   bool is_item = slot.contains(kItem);
   one_of(slot.get(kAfterwards, CombineCompiler::afterwards()[0]),
          is_item ? CombineCompiler::afterwards() : CombineCompiler::slot_afterwards(), place + ".afterwards");

   if (!is_item)
   {
      if (slot.contains(kQuantity))
      {
         refuse(place, ".", kQuantity, ": only an item slot takes a quantity");
      }

      return;
   }

   if (!slot.get(kRequires).is_null())
   {
      refuse(place, ".requires: an item has no record (a slot's ", kItem, " says which items it takes)");
   }

   if (kind != CombineCompiler::kImmediate)
   {
      refuse(place, ".", kItem, ": a nursery holds records only");
   }
}

std::string read_slot(const json::Value& value, const std::string& kind, const std::vector<std::string>& before,
                      const std::string& place)
{
   const json::Object& slot = check_keys(value, kSlotKeys, place);
   const json::Value& role = slot.get("role");

   if (!is_identifier(role) || contains(before, *role.text()) || contains(reserved_roles(), *role.text()))
   {
      refuse(place, ".role: a name of its own (a lower-case identifier; not ", join(reserved_roles(), ", "), ")");
   }

   const json::Value& needed = slot.get(kRequires);

   if (!needed.is_null() && (needed.text() == nullptr || trimmed(*needed.text()).empty()))
   {
      refuse(place, ".requires: an expression over the input's record (or leave it out)");
   }

   check_kind(slot, kind, place);
   return *role.text();
}

MethodRecord read_method(const json::Object& entry, const std::string& name, int most_inputs,
                         const std::string& place)
{
   MethodRecord made = {};
   made.name = name;
   made.label = field_compiler::label_of(entry, name, place);
   made.kind = one_of(entry.get("kind", CombineCompiler::kImmediate), CombineCompiler::kinds(), place + ".kind");
   std::string at_inputs = message(place, ".", kInputs);
   const json::Object& inputs = check_keys(entry.get(kInputs), kInputsKeys, at_inputs);
   Count count = count_in(inputs.get(kCount, static_cast<int>(kPair)), most_inputs, message(at_inputs, ".", kCount));
   made.min = count.min;
   made.max = count.max;
   const json::Array* slots = inputs.array(kSlots);

   if (slots == nullptr || count_of(*slots) != count.max)
   {
      refuse(place, ".inputs.slots: one slot per input (", count.max, ")");
   }

   for (size_t i = 0; i < slots->size(); i++)
   {
      made.roles.push_back(read_slot((*slots)[i], made.kind, made.roles, message(place, ".inputs.slots[", i, "]")));
      made.slots.push_back(*(*slots)[i].object());
   }

   made.places = places_of(made.slots);
   made.source = entry;
   return made;
}

/// Calls a function with each slot of items or creatures: its method, name and number.
template <typename Each>
void each_slot(const std::vector<MethodRecord>& methods, bool items, Each each)
{
   for (const MethodRecord& method : methods)
   {
      for (size_t i = 0; i < method.roles.size(); i++)
      {
         if (method.places[i].has_value() != items)
         {
            each(method, method.roles[i], method.places[i].value_or(static_cast<int>(i)));
         }
      }
   }
}

void add_method_texts(std::vector<std::string>& texts, const json::Value& method)
{
   auto add = [&](const json::Value& value) { add_text(texts, value); };

   for (const json::Value& slot : rows(value_in(value_in(method, kInputs), kSlots)))
   {
      add(value_in(slot, kRequires));
      add(value_in(slot, kQuantity));
   }

   add(value_in(value_in(method, "odds"), kValue));
   add(value_in(value_in(method, "fee"), kValue));
   add(value_in(method, "level"));

   for (const json::Value& rule : rows(value_in(method, "results")))
   {
      add(value_in(rule, kWhen));
      add(value_in(value_in(rule, "chance"), kValue));
      add(value_in(rule, "weight"));

      for (const json::Value& matcher : rows(value_in(rule, "recipe")))
      {
         add(value_in(matcher, kWhen));
      }

      json::Value pick = value_in(rule, "pick");
      add(pick.text() != nullptr ? pick : value_in(pick, "where"));
      add(value_in(rule, "expression"));
   }

   for (const json::Value& list : rows(value_in(method, CombineCompiler::kLists)))
   {
      add(value_in(list, "amount"));
   }
}

} // namespace

const std::vector<std::string>& reserved_roles()
{
   static const std::vector<std::string> kRoles = {"cand", "count", "flag", "level_avg", "level_max", "level_min",
                                                   "level_sum", "result", "same_species", "sp", "type", "var"};
   return kRoles;
}

std::vector<MethodRecord> read(const json::Value& value, int most_inputs, const std::string& where)
{
   std::vector<MethodRecord> found;
   field_compiler::each_named(value, CombineCompiler::kKey, ruleset_limits::kMaxCombineMethods, kMethodKeys,
                              "methods", where,
                              [&](const json::Object& entry, const std::string& name, const std::string& place)
   {
      found.push_back(read_method(entry, name, most_inputs, place));
   });
   return found;
}

std::vector<std::optional<int>> places_of(const std::vector<json::Object>& slots)
{
   std::vector<std::optional<int>> places;
   int creatures = 0;

   for (const json::Object& slot : slots)
   {
      places.push_back(slot.contains(kItem) ? std::nullopt : std::optional(creatures++));
   }

   return places;
}

MessageArguments message_arguments(const std::vector<MethodRecord>& methods)
{
   MessageArguments found;

   for (const MethodRecord& method : methods)
   {
      bool has_item = std::ranges::any_of(method.places, [](const std::optional<int>& one) { return !one; });
      const json::Object* messages = method.source.child("messages");

      if (!has_item || messages == nullptr)
      {
         continue;
      }

      for (const auto& [moment, key] : *messages)
      {
         if (key.text() != nullptr)
         {
            found[*key.text()] = {kItem};
         }
      }
   }

   return found;
}

int fewest_creatures(const std::vector<MethodRecord>& methods)
{
   ptrdiff_t fewest = kPair;

   for (const MethodRecord& method : methods)
   {
      auto end = method.places.begin() + method.min;
      fewest = std::min(fewest, std::count_if(method.places.begin(), end,
                                              [](const std::optional<int>& place) { return place.has_value(); }));
   }

   return std::max(1, static_cast<int>(fewest));
}

SlotRoles slot_roles(const std::vector<MethodRecord>& methods, bool items)
{
   SlotRoles found;
   each_slot(methods, items, [&](const MethodRecord&, const std::string& role, int number)
   {
      auto known = std::ranges::find(found, role, &SlotRoles::value_type::first);

      if (known == found.end())
      {
         found.emplace_back(role, number);
      }
      else if (known->second != number)
      {
         known->second = std::nullopt;
      }
   });
   return found;
}

SlotRoles qualified_roles(const std::vector<MethodRecord>& methods, bool items)
{
   SlotRoles found;
   each_slot(methods, items, [&](const MethodRecord& method, const std::string& role, int number)
   {
      found.emplace_back(message(method.name, ".", role), number);
   });
   return found;
}

std::vector<std::string> expression_texts(const json::Value& value)
{
   std::vector<std::string> texts;

   for (const json::Value& method : rows(value))
   {
      add_method_texts(texts, method);
   }

   return texts;
}

json::Array rows(const json::Value& value)
{
   return value.array() != nullptr ? *value.array() : json::Array();
}

void add_text(std::vector<std::string>& texts, const json::Value& value)
{
   if (value.text() != nullptr)
   {
      texts.push_back(*value.text());
   }
}

} // namespace jasper::battles::method_records
