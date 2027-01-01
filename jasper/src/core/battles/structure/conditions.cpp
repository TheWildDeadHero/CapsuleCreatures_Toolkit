/// @file
/// See conditions.h.
#include "battles/structure/conditions.h"

#include <algorithm>
#include <utility>

#include "battles/battle_kinds.h"
#include "battles/bench/scenario_files.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/condition_kinds.h"
#include "battles/structure/guarded.h"
#include "battles/structure/recruit.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/battle_compiler.h"
#include "compilers/battles/battle_texts.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/volatile_compiler.h"
#include "text.h"

namespace jasper::battle_edits
{

std::string ConditionBudget::text() const
{
   return message(label, " ", used, "/", most, used > most ? " OVER" : "", note.empty() ? "" : " (" + note + ")");
}

namespace conditions
{

namespace
{

using battles::VolatileCompiler;
using battles::is_true;
using condition_kinds::of;

constexpr const char* kLayout = "monster_layout";
constexpr const char* kStatusBits = "status_bits";
constexpr const char* kAuto = "auto";
constexpr const char* kTags = "tags";
constexpr const char* kMoveFlags = "move_flags";

const std::string& usual_duration()
{
   return VolatileCompiler::durations()[1];
}

int most_of(const std::string& kind)
{
   return of(kind).most;
}

std::string checked_name(const BattleProject& project, const std::string& kind, const std::string& name,
                         const std::optional<std::string>& current = std::nullopt)
{
   if (std::optional<std::string> problem = name_problem(project, kind, name, current))
   {
      throw DocumentError(*problem);
   }

   return trimmed(name);
}

/// [a-z_][a-z0-9_]*
bool is_slot_name(const std::string& slot)
{
   auto is_letter = [](char c) { return (c >= 'a' && c <= 'z') || c == '_'; };
   return !slot.empty() && is_letter(slot[0]) && std::ranges::all_of(slot, [&](char c)
   {
      return is_letter(c) || (c >= '0' && c <= '9');
   });
}

/// Checks a field's value and drops what says nothing.
class FieldValue
{
public:
   FieldValue(const BattleProject& project, const json::Object& one, std::string what);

   json::Value normal(ConditionField field, const json::Value& value) const;

private:
   json::Value of_volatile(ConditionField field, const json::Value& value) const;
   json::Value escalating(const json::Value& value) const;
   json::Value chain(const json::Value& value) const;
   json::Array pair(const json::Value& value) const;
   json::Value several(const json::Value& value, const std::vector<std::string>& allowed, const std::string& kinds,
                       const std::string& where) const;
   json::Value one_name(const json::Value& value, const std::vector<std::string>& allowed, const std::string& kinds,
                        const std::string& where) const;
   void one_of(const json::Value& value, const std::vector<std::string>& choices, const std::string& rest) const;

   static int64_t number(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where);
   static json::Value without_blanks(const json::Value& value);

   template <typename Parse>
   static auto read(const Parse& parse)
   {
      try
      {
         return parse();
      }
      catch (const ManifestError& error)
      {
         throw DocumentError(error.what());
      }
   }

   const BattleProject& project_;
   const json::Object& one_;
   std::string what_;
};

FieldValue::FieldValue(const BattleProject& project, const json::Object& one, std::string what)
   : project_(project), one_(one), what_(std::move(what))
{
}

json::Value FieldValue::normal(ConditionField field, const json::Value& value) const
{
   switch (field)
   {
   case ConditionField::Switch:
      if (!(value == json::Value(true)) && !(value == json::Value(false)))
      {
         deny(what_, " is true or false");
      }

      return value == json::Value(true) ? value : json::Value();
   case ConditionField::Byte:
      return number(value, 0, battles::kU8Max, what_);
   case ConditionField::Layers:
      return number(value, 1, battles::kU8Max, what_);
   case ConditionField::Share:
   {
      json::Value given = without_blanks(value);
      bool is_nothing = given.is("") || read([&] { return battles::q8(given, what_, 0, battles::kU8Max); }) == 0;
      return is_nothing ? json::Value() : given;
   }
   case ConditionField::Odds:
   case ConditionField::Skip:
   {
      json::Value given = without_blanks(value);

      if (given == json::Value(true) && field == ConditionField::Skip)
      {
         return given;
      }

      bool is_nothing = given.is("") || given == json::Value(false) ||
                        read([&] { return battles::odds(given, what_, battles::kU8Max); }).number == 0;
      return is_nothing ? json::Value() : given;
   }
   case ConditionField::Turns:
   {
      json::Array ends = pair(value);
      return ends[1] == json::Value(0) ? json::Value() : json::Value(ends);
   }
   case ConditionField::Types:
      return several(value, project_.names(battle_kinds::kTypes), "types", what_);
   case ConditionField::Type:
      return one_name(value, project_.names(battle_kinds::kTypes), "types", what_);
   case ConditionField::MoveFlag:
      return one_name(value, project_.data_of(kMoveFlags).texts(kMoveFlags), "move flags", what_);
   case ConditionField::Tags:
      return several(value, project_.data_of(kTags).texts(kTags), kTags, what_);
   case ConditionField::Clears:
   {
      std::vector<std::string> all = mapped(VolatileCompiler::clears_on(), [](const auto& one) { return one.first; });
      json::Value events = several(value, all, "events", what_);

      if (events.is_null())
      {
         return json::Array();
      }

      return events.array()->size() == all.size() ? json::Value() : events;
   }
   default:
      return of_volatile(field, value);
   }
}

json::Value FieldValue::of_volatile(ConditionField field, const json::Value& value) const
{
   switch (field)
   {
   case ConditionField::Escalating:
      return escalating(value);
   case ConditionField::Duration:
      if (value.array() != nullptr)
      {
         return pair(value);
      }

      one_of(value, VolatileCompiler::durations(), " or [min, max]");
      return value.is(usual_duration()) ? json::Value() : value;
   case ConditionField::Counts:
      one_of(value, VolatileCompiler::counts(), "");

      if (one_.array(kDuration) == nullptr)
      {
         deny(what_, " goes with a [min, max] duration");
      }

      return value.is(VolatileCompiler::counts()[0]) ? json::Value() : value;
   case ConditionField::Bound:
      if (value.text() != nullptr && !is_filled(*value.text()))
      {
         return {};
      }

      one_of(value, VolatileCompiler::bound_to(), " (or left out)");
      return value;
   default:
      return chain(value);
   }
}

json::Value FieldValue::escalating(const json::Value& value) const
{
   if (value == json::Value(true) || value == json::Value(false))
   {
      return value == json::Value(true) ? value : json::Value();
   }

   json::Value given = value.object() != nullptr ? value.object()->get(kCap) : value;
   int64_t cap = number(given, 1, battles::kU8Max, what_ + "." + kCap);
   return cap == battles::kU8Max ? json::Value(true) : json::Value(json::Object{{kCap, cap}});
}

json::Value FieldValue::chain(const json::Value& value) const
{
   const json::Object* given = value.object();
   const std::vector<std::string> known = {kDen, kCap, kKeptBy};

   if (given == nullptr || !without(given->keys(), known).empty())
   {
      deny(what_, " is {den, cap, kept_by}");
   }

   int64_t den = number(given->get(kDen), kMinChainDen, battles::kU8Max, what_ + "." + kDen);
   int64_t cap = number(given->get(kCap), 1, VolatileCompiler::kMaxChainCap, what_ + "." + kCap);
   int64_t power = 1;

   for (int64_t i = 0; i < cap && power <= INT32_MAX; i++)
   {
      power *= den;
   }

   if (power > INT32_MAX)
   {
      deny(what_, ": den^cap must stay below 2^31");
   }

   json::Object made = {{kDen, den}, {kCap, cap}};

   if (!given->get(kKeptBy).is_null())
   {
      made.set(kKeptBy, one_name(given->get(kKeptBy), project_.data_of(kMoveFlags).texts(kMoveFlags), "move flags",
                                 what_ + "." + kKeptBy));
   }

   return made;
}

json::Array FieldValue::pair(const json::Value& value) const
{
   const json::Array* ends = value.array();

   if (ends == nullptr || ends->size() != battles::kPair)
   {
      deny(what_, " is [min, max]");
   }

   int64_t low = number((*ends)[0], 0, battles::kU8Max, what_);
   int64_t high = number((*ends)[1], 0, battles::kU8Max, what_);

   if (low > high)
   {
      deny(what_, ": min ", low, " is above max ", high);
   }

   json::Array made;
   made.add(low);
   made.add(high);
   return made;
}

json::Value FieldValue::several(const json::Value& value, const std::vector<std::string>& allowed,
                                const std::string& kinds, const std::string& where) const
{
   const json::Array* list = value.array();
   std::vector<std::string> given = list != nullptr ? list->texts() : std::vector<std::string>();

   if (list == nullptr || given.size() != list->size() || distinct(given).size() != given.size())
   {
      deny(where, " is a list of distinct names");
   }

   std::vector<std::string> unknown = without(given, allowed);

   if (!unknown.empty())
   {
      deny(where, ": ", join(unknown, ", "), " not among the ", kinds, " (", battles::listed(allowed), ")");
   }

   return given.empty() ? json::Value() : value;
}

json::Value FieldValue::one_name(const json::Value& value, const std::vector<std::string>& allowed,
                                 const std::string& kinds, const std::string& where) const
{
   json::Array list;
   list.add(value);
   several(std::move(list), allowed, kinds, where);
   return value;
}

void FieldValue::one_of(const json::Value& value, const std::vector<std::string>& choices,
                        const std::string& rest) const
{
   if (value.text() == nullptr || !contains(choices, *value.text()))
   {
      deny(what_, " is one of ", join(choices, ", "), rest);
   }
}

int64_t FieldValue::number(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where)
{
   const int64_t* given = value.integer();

   if (given == nullptr || *given < lowest || *given > highest)
   {
      deny(where, " is a whole number from ", lowest, " to ", highest, " (got ", json::repr(value), ")");
   }

   return *given;
}

json::Value FieldValue::without_blanks(const json::Value& value)
{
   return value.text() != nullptr ? json::Value(trimmed(*value.text())) : value;
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::pair<std::string, std::string>>& lists()
{
   static const auto kLists = mapped(condition_kinds::all(), [](const ConditionKind& kind)
   {
      return std::pair(kind.list, kind.name);
   });
   return kLists;
}

std::vector<std::string> names(const BattleProject& project, const std::string& kind)
{
   const std::string& list = of(kind).list;
   return battle_edits::names(project.data_of(list), list);
}

const json::Object& record(const BattleProject& project, const std::string& kind, const std::string& name)
{
   const std::string& list = of(kind).list;
   const json::Object* found = named(project.data_of(list), list, name);

   if (found == nullptr)
   {
      deny("no ", kind, " ", json::repr(name), " (", list, ": ", battles::listed(names(project, kind)), ")");
   }

   return *found;
}

ConditionDuration duration_of(const json::Object& one)
{
   const json::Value& given = one.get(kDuration);

   if (const json::Array* turns = given.array())
   {
      auto end = [&](size_t i, int64_t missing)
      {
         return i < turns->size() && (*turns)[i].integer() != nullptr ? *(*turns)[i].integer() : missing;
      };
      int64_t low = end(0, 0);
      return {kRangeDuration, low, end(1, low)};
   }

   return {given.text() != nullptr ? *given.text() : usual_duration()};
}

bool has_counter(const json::Object& one)
{
   return is_true(one.get(kCounter)) || one.array(kDuration) != nullptr || !one.get(kChain).is_null();
}

std::pair<json::Value, std::optional<int>> status_bits(const BattleProject& project)
{
   const json::Object* layout = project.data_of(kLayout).child(kLayout);
   json::Value choice = layout != nullptr ? layout->get(kStatusBits, kAuto) : json::Value(kAuto);

   if (choice.is_null())
   {
      choice = kAuto;
   }

   try
   {
      int count = count_of(names(project, condition_kinds::kStatus));
      return {choice, battles::layout_compiler::status_id_bits(choice, count, kStatusBits)};
   }
   catch (const ManifestError&)
   {
      return {choice, std::nullopt};
   }
}

std::vector<ConditionBudget> budget(const BattleProject& project)
{
   constexpr const char* kVolatiles = "volatiles";
   std::vector<const json::Object*> volatiles = project.data_of(kVolatiles).objects(kVolatiles);
   auto counted = [&](const auto& has)
   {
      return static_cast<int>(std::ranges::count_if(volatiles, [&](const json::Object* one) { return has(*one); }));
   };
   auto [choice, bits] = status_bits(project);
   bool is_auto = choice.is(kAuto);
   int most = most_of(condition_kinds::kStatus);
   std::string note = "too many for the status id bits";

   if (bits)
   {
      most = is_auto ? most : std::min(most, (1 << *bits) - 1);
      note = is_auto ? message(*bits, " id bits (auto: up to ", battles::layout_compiler::kMaxStatusBits, ")")
                     : message(*bits, " id bits (status_bits ", battles::shown(choice), ")");
   }

   auto used = [&](const char* kind) { return count_of(names(project, kind)); };
   return {
      {"volatile bits", count_of(volatiles), VolatileCompiler::kMaxVolatiles},
      {"volatile counters", counted(has_counter), VolatileCompiler::kMaxCounters},
      {"volatile words", counted([](const json::Object& one) { return is_true(one.get(kWord)); }),
       VolatileCompiler::kMaxWords},
      {"bound volatiles", counted([](const json::Object& one) { return !one.get(kBound).is_null(); }),
       VolatileCompiler::kMaxBound},
      {"status ids", used(condition_kinds::kStatus), most, note},
      {"weathers", used(condition_kinds::kWeather), most_of(condition_kinds::kWeather)},
      {"side conditions", used(condition_kinds::kSide), VolatileCompiler::kMaxSideConditions},
      {"field conditions", used(condition_kinds::kField), VolatileCompiler::kMaxFieldConditions},
   };
}

std::optional<std::string> text_problem(const BattleProject& project, const std::string& kind, const std::string& text)
{
   return problem_of([&] { project.texts().term_text(text, "text", of(kind).arguments); });
}

std::optional<std::string> name_problem(const BattleProject& project, const std::string& kind, const std::string& name,
                                        const std::optional<std::string>& current)
{
   if (!is_filled(name))
   {
      return "names can't be empty";
   }

   std::string given = trimmed(name);

   if (given != current && contains(names(project, kind), given))
   {
      return message("there is already a ", kind, " ", json::repr(given));
   }

   return problem_of([&] { project.texts().text(given, "name"); });
}

std::vector<std::string> users(const BattleProject& project, const std::string& kind, const std::string& name)
{
   return logic_references::follow(project, {of(kind).list}, name);
}

std::vector<std::pair<std::string, json::Value>> texts_of(const BattleProject& project, const std::string& kind,
                                                          const std::string& name)
{
   static const json::Object kNothing;
   const json::Object* texts = record(project, kind, name).child(kTexts);
   const json::Object& given = texts != nullptr ? *texts : kNothing;
   const ConditionKind& wanted = of(kind);
   std::vector<std::string> order = kept(wanted.slots, [&](const std::string& slot)
   {
      return wanted.has_slots || given.contains(slot);
   });
   append(order, without(given.keys(), order));
   return mapped(order, [&](const std::string& slot) { return std::pair(slot, given.get(slot)); });
}

std::vector<std::string> bench_users(const BattleProject& project, const std::string& kind, const std::string& name)
{
   const std::string& list = of(kind).list;
   std::vector<std::string> found;

   for (const std::filesystem::path& path : scenario_files::all(project))
   {
      std::optional<json::Object> scenario;

      try
      {
         scenario = json::load(path);
      }
      catch (const std::exception&)
      {
         continue;   // A file that can't be read uses nothing.
      }

      for (const ScenarioName& one : scenario_files::names_in(*scenario))
      {
         if (one.list == list && one.name == name)
         {
            found.push_back(scenario_files::relative(project, path) + ": " + one.where);
         }
      }
   }

   return found;
}

std::string line_of(const std::string& kind, const json::Object& one)
{
   std::vector<std::string> parts;

   for (const std::string& key : of(kind).field_names())
   {
      if (one.contains(key))
      {
         const json::Value& value = one.get(key);
         parts.push_back(key + " " + (value.text() != nullptr ? *value.text() : json::format_flat(value)));
      }
   }

   if (kind == condition_kinds::kVolatile)
   {
      std::vector<std::string> slots;

      if (has_counter(one))
      {
         slots.push_back(kCounter);
      }

      if (is_true(one.get(kWord)))
      {
         slots.push_back(kWord);
      }

      parts.push_back("slots: " + battles::listed(slots));
   }

   const json::Object* texts = one.child(kTexts);
   const json::Array* handlers = one.array("handlers");

   if (texts != nullptr && !texts->empty())
   {
      parts.push_back("texts " + join(texts->keys(), ", "));
   }

   if (handlers != nullptr && !handlers->empty())
   {
      parts.push_back(message(handlers->size(), " point handler(s)"));
   }

   return parts.empty() ? "no fields" : join(parts, "; ");
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const std::string& kind, const std::string& name,
         const std::optional<std::string>& copy_of, std::optional<int> at)
{
   const ConditionKind& wanted = of(kind);
   std::string given = checked_name(project, kind, name);

   if (count_of(names(project, kind)) >= wanted.most)
   {
      deny("at most ", wanted.most, " ", wanted.list, " (the engine's limit)");
   }

   json::Object made = copy_of ? record(project, kind, *copy_of) : battle_kinds::new_entry(wanted.list);
   put_first(made, kName, given);
   insert_entry(project.live(wanted.list).array_or_new(wanted.list), std::move(made), at);
}

void remove(const BattleProject& project, const std::string& kind, const std::string& name)
{
   record(project, kind, name);
   const std::string& list = of(kind).list;
   std::vector<std::string> found = logic_references::per_owner(users(project, kind, name));

   if (!found.empty())
   {
      deny(kind, " ", json::repr(name), " is still named by: ", users_text(found));
   }

   std::optional<std::string> before = ruleset_problem(project);
   json::Array& all = *project.live(list).edit_array(list);
   all.remove_at(static_cast<size_t>(place_of_named(all, name)));
   check_ruleset_kept(project, kind + " " + json::repr(name), before);
}

int rename(const BattleProject& project, const std::string& kind, const std::string& old, const std::string& name)
{
   record(project, kind, old);
   const std::string& list = of(kind).list;
   std::string now = checked_name(project, kind, name, old);

   if (now == old)
   {
      return 0;
   }

   int count = count_of(logic_references::follow(project, {list}, old, now, "Rename " + kind));

   if (kind == condition_kinds::kStatus && recruit::follow_status(project, old, now))
   {
      count++;
   }

   edit_named(project.live(list), list, old)->set(kName, now);
   return count;
}

bool move(const BattleProject& project, const std::string& kind, const std::string& name, int by)
{
   record(project, kind, name);
   const std::string& list = of(kind).list;
   json::Array& all = *project.live(list).edit_array(list);
   return move_entry(all, place_of_named(all, name), by);
}

void set(const BattleProject& project, const std::string& kind, const std::string& name, const std::string& key,
         const json::Value& value)
{
   const json::Object& one = record(project, kind, name);
   const ConditionKind& wanted = of(kind);
   auto field = std::ranges::find(wanted.fields, key, &std::pair<std::string, ConditionField>::first);

   if (field == wanted.fields.end())
   {
      deny("unknown ", kind, " field ", json::repr(key), " (fields: ", join(wanted.field_names(), ", "),
           "; the name: rename; texts: text)");
   }

   json::Value made = value.is_null() ? value
                                      : FieldValue(project, one, kind + "." + key).normal(field->second, value);
   json::Object& live = *edit_named(project.live(wanted.list), wanted.list, name);
   put(live, key, made);

   if (key == kDuration && made.array() == nullptr)
   {
      live.remove(kCounts);   // Where a duration counts down only goes with [min, max].
   }
}

void set_text(const BattleProject& project, const std::string& kind, const std::string& name, const std::string& slot,
              const std::optional<std::string>& text, bool is_message)
{
   record(project, kind, name);
   const ConditionKind& wanted = of(kind);
   auto live = [&]() -> json::Object& { return *edit_named(project.live(wanted.list), wanted.list, name); };

   if (wanted.has_slots && !contains(wanted.slots, slot))
   {
      deny("a ", kind, "'s text slots are ", join(wanted.slots, ", "), " (got ", json::repr(slot), ")");
   }

   if (!wanted.has_slots && !is_slot_name(slot))
   {
      deny("a text slot is a lower-case name (got ", json::repr(slot), ")");
   }

   if (!text)
   {
      json::Object& one = live();

      if (json::Object* texts = one.edit_child(kTexts))
      {
         texts->remove(slot);

         if (texts->empty())
         {
            one.remove(kTexts);
         }
      }

      return;
   }

   if (is_message && wanted.has_slots)
   {
      deny("a ", kind, "'s texts are texts (engine messages: volatiles, side and field conditions)");
   }

   if (is_message && !contains(step_effects::message_choices(project), *text))
   {
      deny("{\"message\": KEY} names an engine message the battle data gives (an optional one needs its text in the "
           "messages first)");
   }

   std::optional<std::string> problem = is_message ? std::nullopt : text_problem(project, kind, *text);

   if (problem)
   {
      throw DocumentError(*problem);
   }

   live().child_or_new(kTexts).set(slot, is_message ? json::Value(json::Object{{kMessage, *text}})
                                                    : json::Value(*text));
}

} // namespace conditions
} // namespace jasper::battle_edits
