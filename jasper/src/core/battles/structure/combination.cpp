/// @file
/// See combination.h.
#include "battles/structure/combination.h"

#include <algorithm>
#include <regex>

#include "battles/follower.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/logic/logic_references.h"
#include "battles/logic/logic_source.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/script_mentions.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/method_records.h"
#include "compilers/battles/platform_limits.h"
#include "compilers/rulesets/ruleset_limits.h"
#include "text.h"

namespace jasper::battle_edits::combination
{

namespace
{

using battles::CombineCompiler;
using battles::MethodRecord;

constexpr const char* kKey = CombineCompiler::kKey;
constexpr const char* kInputs = "inputs";
constexpr const char* kCount = "count";
constexpr const char* kSlots = "slots";
constexpr const char* kRole = "role";
constexpr const char* kResults = "results";
constexpr const char* kMessages = "messages";
constexpr const char* kValue = "value";
constexpr const char* kItemRoles = "combine_items";
constexpr const char* kRename = "Rename combination method";
constexpr const char* kScriptWord = "combine";

const std::vector<std::string> kScriptWords = {"open", "run", "preview", "status", "fee", "options", "option"};

/// The role a new slot gets that no other one has.
std::string free_role(const std::vector<std::string>& taken, int count)
{
   static const std::vector<std::string> kFirstRoles = {"first", "second"};

   for (const std::string& role : kFirstRoles)
   {
      if (index_of(kFirstRoles, role) < count && !contains(taken, role))
      {
         return role;
      }
   }

   // In the order of the portable version: the places after the first two, then from 1 on.
   for (int i = jasper::count_of(kFirstRoles); i < count; i++)
   {
      if (!contains(taken, message("in", i)))
      {
         return message("in", i);
      }
   }

   int number = 1;

   while (contains(taken, message("in", number)))
   {
      number++;
   }

   return message("in", number);
}

const json::Object& slot_of(const BattleProject& project, const std::string& name, int slot)
{
   const json::Object& method = list().entry(project, name);
   std::vector<const json::Object*> slots = combine_words::slots(method);

   if (slot < 0 || slot >= jasper::count_of(slots))
   {
      deny("slot ", slot, ": ", method.text_or(kName, ""), " has slots 0 to ", jasper::count_of(slots) - 1);
   }

   return *at(slots, slot);
}

void change_slot(const BattleProject& project, const std::string& name, int slot,
                 const std::function<void(json::Object&)>& change)
{
   list().change_entry(project, name, [&](json::Object& method)
   {
      change(*at(combine_words::edit_slots(method), slot));
   });
}

void set_choice(const BattleProject& project, const std::string& name, const std::string& key,
                const std::string& value, const std::vector<std::string>& choices, const std::string& what)
{
   list().set(project, name, key, asked::choice(value, choices, what), choices[0]);
}

/// Renames "input.OLD", alone or with more after it, in a part of a logic tree. @return whether it was there
bool replace_input(json::Value& node, const std::string& from, const std::optional<std::string>& to)
{
   if (const std::string* text = node.text())
   {
      if (*text != from && !text->starts_with(from + "."))
      {
         return false;
      }

      if (to)
      {
         node = *to + text->substr(from.size());
      }

      return true;
   }

   bool is_changed = false;

   if (json::Object* one = node.edit_object())
   {
      for (const std::string& key : one->keys())
      {
         is_changed = replace_input(*one->edit(key), from, to) || is_changed;
      }
   }
   else if (json::Array* list = node.edit_array())
   {
      for (size_t i = 0; i < list->size(); i++)
      {
         is_changed = replace_input(list->edit(i), from, to) || is_changed;
      }
   }

   return is_changed;
}

/// Renames an input in effect logic. @param name  nothing only finds it
std::vector<std::string> rename_input(const BattleProject& project, const std::string& old, const NewName& name)
{
   std::string from = "input." + old;
   std::optional<std::string> to = name ? std::optional("input." + *name) : std::nullopt;
   std::vector<std::string> found;

   for (const SharedSource& source : logic_sources::all(project))
   {
      std::map<size_t, std::optional<std::string>> changes;

      for (size_t i = 0; i < source->owners.size(); i++)
      {
         json::Value node = *source->owners[i].node;

         if (replace_input(node, from, to))
         {
            changes[i] = logic_parts::owner_text(*node.object());
            const OwnerSpan& span = source->owners[i].span;
            found.push_back(message(source->document->path().filename().string(), ": ", span.kind, " ", span.name));
         }
      }

      if (!changes.empty() && name)
      {
         logic_owners::write(*source->document, source->splice(changes), message(kRename, " (logic)"));
      }
   }

   return found;
}

std::vector<std::string> sorted_once(const std::vector<std::string>& texts)
{
   std::set<std::string> found(texts.begin(), texts.end());
   return {found.begin(), found.end()};
}

/// The logic that reads the method's inputs as input.METHOD.ROLE.
std::vector<std::string> input_users(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> found;

   for (const std::string& role : combine_words::roles(list().entry(project, name)))
   {
      std::string input = name + "." + role;
      append(found, rename_input(project, input, std::nullopt));
      append(found, logic_references::per_owner(logic_references::follow(project, {kItemRoles}, input)));
   }

   return sorted_once(found);
}

} // namespace

const NamedList& list()
{
   static const NamedList kList = {kKey, "combination method", ruleset_limits::kMaxCombineMethods};
   return kList;
}

int most_inputs()
{
   return battles::PlatformLimits::of(std::nullopt).max_combine_inputs;
}

// -- Reading ----------------------------------------------------------------------------------------------------------

std::vector<std::string> slot_afterwards(bool is_item)
{
   return kept(CombineCompiler::slot_afterwards(), [&](const std::string& one)
   {
      return !is_item || one != "changed";
   });
}

std::vector<MethodRecord> records(const json::Object& data)
{
   std::vector<MethodRecord> found;

   for (const json::Object* one : data.objects(kKey))
   {
      if (!has_name(*one))
      {
         continue;
      }

      try
      {
         json::Array alone;
         alone.add(*one);
         append(found, battles::method_records::read(alone, battles::PlatformLimits::kUsual.max_combine_inputs, kKey));
      }
      catch (const ManifestError&)
      {
         auto [min, max] = count_of(*one);
         std::vector<json::Object> slots = mapped(combine_words::slots(*one), [](const json::Object* slot)
         {
            return *slot;
         });
         found.push_back({one->text_or(kName, ""), "", CombineCompiler::kImmediate, static_cast<int>(min),
                          static_cast<int>(max), combine_words::roles(*one),
                          battles::method_records::places_of(slots), slots, *one});
      }
   }

   return found;
}

std::pair<int64_t, int64_t> count_of(const json::Object& method)
{
   const json::Object* inputs = method.child(kInputs);
   json::Value count = inputs != nullptr ? inputs->get(kCount, kUsualCount) : json::Value(kUsualCount);

   if (count.integer() != nullptr)
   {
      return {*count.integer(), *count.integer()};
   }

   return pair_of(count).value_or(std::pair(int64_t{kUsualCount}, int64_t{kUsualCount}));
}

bool offers_results(const json::Object& method)
{
   return chooser_of(method) != CombineCompiler::result_choosers()[0];
}

std::string chooser_of(const json::Object& method)
{
   return method.text_or(CombineCompiler::kResultChooser, CombineCompiler::result_choosers()[0]);
}

std::vector<MethodRow> rows(const BattleProject& project)
{
   std::vector<MethodRow> found;

   for (const json::Object* one : list().all(project))
   {
      auto word = [&](const char* key, const std::string& usual) { return battles::shown(one->get(key, usual)); };
      std::string name = one->text_or(kName, "");
      auto [min, max] = count_of(*one);
      found.push_back({jasper::count_of(found), name, word(kLabel, name), word(kKind, CombineCompiler::kImmediate),
                       min, max, combine_words::roles(*one), word(kDelivery, CombineCompiler::deliveries()[0]),
                       word(CombineCompiler::kAfterwards, CombineCompiler::afterwards()[0]),
                       word(CombineCompiler::kHeld, CombineCompiler::held_items()[0]),
                       jasper::count_of(combine_words::rules(*one)),
                       mapped(combine_words::tables(*one), [](const auto& table) { return table.first; }),
                       logic_references::users(project, kKey, name)});
   }

   return found;
}

std::vector<std::string> script_users(const BattleProject& project, const std::string& name)
{
   std::regex pattern(message("\\b", kScriptWord, "\\s+(", join(kScriptWords, "|"), ")\\s+",
                              script_mentions::pattern_of(name), "\\b"));
   return script_mentions::find(project, pattern);
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const std::string& name, int count, std::optional<int> at)
{
   std::string given = list().check_name(project, name);
   list().check_room(project);

   if (count < kFewestInputs || count > most_inputs())
   {
      deny("inputs: ", kFewestInputs, " to ", most_inputs(), " (got ", count, ")");
   }

   std::vector<std::string> roles;
   json::Array slots;
   json::Array results;

   for (int i = 0; i < count; i++)
   {
      roles.push_back(free_role(roles, count));
      slots.add(json::Object{{kRole, roles.back()}});
   }

   results.add(json::Object{{"expression", roles[0] + ".species"}});
   json::Object inputs = {{kCount, count}, {kSlots, std::move(slots)}};
   list().insert(project, json::Object{{kName, given}, {kKind, CombineCompiler::kImmediate},
                                       {kInputs, std::move(inputs)}, {kResults, std::move(results)}}, at);
}

void remove(const BattleProject& project, const std::string& name)
{
   list().entry(project, name);
   std::vector<std::string> found = logic_references::users(project, kKey, name);
   append(found, script_users(project, name));
   append(found, nurseries::follow_method(project.live(), name, std::nullopt));
   append(found, without(input_users(project, name), found));

   if (!found.empty())
   {
      deny("combination method ", json::repr(name), " is used by ", join(found, ", "));
   }

   list().remove(project, name);
}

std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name)
{
   std::string now = list().check_name(project, name, old);
   std::vector<std::string> roles = combine_words::roles(list().entry(project, old));
   std::vector<std::string> places;
   list().change(project, [&]
   {
      list().edit_entry(project, old).set(kName, now);
      std::vector<std::string> nurseries = nurseries::follow_method(project.live(), old, now);
      std::vector<std::string> inputs;

      for (const std::string& role : roles)
      {
         append(inputs, rename_input(project, old + "." + role, now + "." + role));
         append(inputs, logic_references::follow(project, {kItemRoles}, old + "." + role, now + "." + role, kRename));
      }

      append(places, logic_references::follow(project, {kKey}, old, now, kRename));
      append(places, sorted_once(inputs));
      append(places, mapped(nurseries, [](const std::string& place) { return "structure: " + place; }));
   });
   append(places, script_mentions::follow(project, {kScriptWord, kScriptWords}, old, now));
   return places;
}

void set_kind(const BattleProject& project, const std::string& name, const std::string& kind)
{
   list().set(project, name, kKind, asked::choice(kind, CombineCompiler::kinds(), kKind));
}

void set_delivery(const BattleProject& project, const std::string& name, const std::string& delivery)
{
   set_choice(project, name, kDelivery, delivery, CombineCompiler::deliveries(), kDelivery);
}

void set_afterwards(const BattleProject& project, const std::string& name, const std::string& after)
{
   set_choice(project, name, CombineCompiler::kAfterwards, after, CombineCompiler::afterwards(), "afterwards");
}

void set_held_items(const BattleProject& project, const std::string& name, const std::string& where)
{
   set_choice(project, name, CombineCompiler::kHeld, where, CombineCompiler::held_items(), "held items");
}

void set_result_chooser(const BattleProject& project, const std::string& name, const std::string& who)
{
   set_choice(project, name, CombineCompiler::kResultChooser, who, CombineCompiler::result_choosers(),
              "result chooser");
}

void set_flag(const BattleProject& project, const std::string& name, const std::string& key, bool on)
{
   list().set(project, name, key, on, false);
}

void set_level(const BattleProject& project, const std::string& name, const std::string& expression)
{
   json::Value value = is_filled(expression) ? json::Value(trimmed(expression)) : json::Value();
   list().set(project, name, kLevel, value, CombineCompiler::kDefaultLevel);
}

void set_value(const BattleProject& project, const std::string& name, const std::string& key,
               const std::string& expression)
{
   json::Value value;

   if (is_filled(expression))
   {
      value = json::Object{{kValue, trimmed(expression)}};
   }

   list().set(project, name, key, value);
}

void set_count(const BattleProject& project, const std::string& name, int64_t low, int64_t high)
{
   if (low < kFewestInputs || low > high || high > most_inputs())
   {
      deny("inputs: ", kFewestInputs, " <= min <= max <= ", most_inputs(), " (got ", low, ", ", high, ")");
   }

   list().entry(project, name);
   list().change_entry(project, name, [&](json::Object& method)
   {
      std::vector<std::string> roles = combine_words::roles(method);
      json::Object& inputs = method.child_or_new(kInputs);
      json::Array& slots = inputs.array_or_new(kSlots);

      while (static_cast<int64_t>(slots.size()) < high)
      {
         roles.push_back(free_role(roles, static_cast<int>(high)));
         slots.add(json::Object{{kRole, roles.back()}});
      }

      slots.edit_all().resize(static_cast<size_t>(high));
      json::Array range;
      range.add(low);
      range.add(high);
      inputs.set(kCount, low == high ? json::Value(low) : json::Value(std::move(range)));
   });
}

// -- Slots ------------------------------------------------------------------------------------------------------------

void set_slot_item(const BattleProject& project, const std::string& name, int slot, const std::string& items)
{
   slot_of(project, name, slot);
   std::vector<std::string> names = asked::names(items);
   change_slot(project, name, slot, [&](json::Object& one)
   {
      if (names.empty())
      {
         one.remove(CombineCompiler::kItem);
         one.remove(CombineCompiler::kQuantity);
         return;
      }

      one.set(CombineCompiler::kItem, names.size() == 1 ? json::Value(names[0]) : json::Value(json::Array::of(names)));
      one.remove(kRequires);
      const std::string* after = one.text(CombineCompiler::kAfterwards);

      if (after == nullptr || !contains(slot_afterwards(true), *after))
      {
         one.remove(CombineCompiler::kAfterwards);
      }
   });
}

void set_slot_quantity(const BattleProject& project, const std::string& name, int slot, const std::string& quantity)
{
   const json::Object& one = slot_of(project, name, slot);
   json::Value value = asked::expression(quantity);

   if (value == json::Value(1))
   {
      value = {};
   }

   if (!value.is_null() && !combine_words::is_item_slot(one))
   {
      deny("slot ", slot, " takes a record: only an item slot has a quantity");
   }

   change_slot(project, name, slot, [&](json::Object& live) { put(live, CombineCompiler::kQuantity, value); });
}

void set_slot_afterwards(const BattleProject& project, const std::string& name, int slot,
                         const std::optional<std::string>& after)
{
   const json::Object& one = slot_of(project, name, slot);

   if (after)
   {
      asked::choice(*after, slot_afterwards(combine_words::is_item_slot(one)), "afterwards");
   }

   change_slot(project, name, slot, [&](json::Object& live) { put(live, CombineCompiler::kAfterwards, after); });
}

void set_slot_requires(const BattleProject& project, const std::string& name, int slot, const std::string& text)
{
   slot_of(project, name, slot);
   json::Value value = is_filled(text) ? json::Value(trimmed(text)) : json::Value();
   change_slot(project, name, slot, [&](json::Object& live) { put(live, kRequires, value); });
}

std::vector<std::string> rename_slot(BattleProject& project, const std::string& name, int slot,
                                     const std::string& role)
{
   const json::Object& method = list().entry(project, name);
   const json::Object& one = slot_of(project, name, slot);
   std::string old = battles::shown(one.get(kRole, ""));
   std::string now = trimmed(role);

   if (now != old && contains(combine_words::roles(method), now))
   {
      deny("slot role ", json::repr(now), " is taken");
   }

   std::vector<std::string> places;
   auto follow_in_logic = [&](const std::string& from, const std::string& to)
   {
      append(places, rename_input(project, from, to));
      append(places, logic_references::follow(project, {kItemRoles}, from, to, kRename));
   };
   list().change(project, [&]
   {
      if (now.empty() || now == old)
      {
         return;
      }

      at(combine_words::edit_slots(list().edit_entry(project, name)), slot)->set(kRole, now);
      append(places, combine_words::rename_slot(list().edit_entry(project, name), old, now));
      append(places, combine_words::rename_from(list().edit_entry(project, name), old, now));
      follow_in_logic(name + "." + old, name + "." + now);
      bool is_alone = std::ranges::all_of(list().all(project), [&](const json::Object* other)
      {
         return other->get(kName).is(name) || !contains(combine_words::roles(*other), old);
      });

      if (is_alone)
      {
         follow_in_logic(old, now);
      }
   });
   return places;
}

// -- Messages ---------------------------------------------------------------------------------------------------------

void set_message(const BattleProject& project, const std::string& name, const std::string& moment,
                 const std::optional<std::string>& key)
{
   asked::choice(moment, CombineCompiler::moments(), "moment");
   std::optional<std::string> wanted = key && !key->empty() ? key : std::nullopt;

   if (wanted && !contains(step_effects::message_choices(project), *wanted))
   {
      deny(json::repr(*wanted), " is not one of the battle's messages");
   }

   list().entry(project, name);
   list().change_entry(project, name, [&](json::Object& one)
   {
      json::Object given = one.child(kMessages) != nullptr ? *one.child(kMessages) : json::Object();
      json::Object ordered;
      put(given, moment, wanted);

      for (const std::string& known : CombineCompiler::moments())
      {
         if (given.contains(known))
         {
            ordered.set(known, given.get(known));
         }
      }

      put(one, kMessages, given.empty() ? json::Value() : json::Value(std::move(ordered)));
   });
}

std::vector<std::string> message_uses(const BattleProject& project, const std::string& key, const NewName& name)
{
   Follower follower(key, name);

   for (json::Object* one : edit_objects(project.live(kKey), kKey))
   {
      json::Object* messages = has_name(*one) ? one->edit_child(kMessages) : nullptr;

      for (const std::string& moment : messages != nullptr ? messages->keys() : std::vector<std::string>())
      {
         follower.follow(messages, moment,
                         message(kKey, " ", battles::shown(one->get(kName)), ": ", kMessages, ".", moment));
      }
   }

   return follower.found;
}

battles::MessageArguments message_arguments(const BattleProject& project)
{
   battles::MessageArguments found;

   for (const json::Object* one : list().all(project))
   {
      const json::Object* messages = one->child(kMessages);
      bool has_items = std::ranges::any_of(combine_words::slots(*one), [](const json::Object* slot)
      {
         return combine_words::is_item_slot(*slot);
      });

      for (const std::string& moment : messages != nullptr && has_items ? messages->keys()
                                                                        : std::vector<std::string>())
      {
         if (const std::string* key = messages->text(moment))
         {
            found[*key] = {CombineCompiler::kItem};
         }
      }
   }

   return found;
}

} // namespace jasper::battle_edits::combination
