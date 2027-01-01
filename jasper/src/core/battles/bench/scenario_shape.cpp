/// @file
/// See scenario_shape.h.
#include "battles/bench/scenario_shape.h"

#include <algorithm>

#include "battles/bench/scenario_files.h"
#include "battles/bench/scenario_words.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battle_edits
{

namespace
{

using namespace scenario_words;
using battles::kU16Max;
using battles::kU8Max;

constexpr const char* kTitle = "name";
constexpr const char* kDescription = "description";
constexpr const char* kSchemaKey = "schema";
constexpr const char* kMoves = "moves";
constexpr const char* kResources = "resources";
constexpr const char* kStages = "stages";
constexpr const char* kCounters = "counters";
constexpr const char* kVolatiles = "volatiles";
constexpr const char* kFlags = "flags";
constexpr const char* kController = "controller";
constexpr const char* kBag = "bag";
constexpr const char* kSpecies = "species";
constexpr const char* kLevel = "level";
constexpr const char* kTrait = "trait";
constexpr const char* kStatus = "status";
constexpr const char* kSide = "side";
constexpr const char* kRank = "rank";
constexpr const char* kAi = "ai";
constexpr const char* kParty = "party";
constexpr const char* kMember = "member";
constexpr const char* kSlot = "slot";
constexpr const char* kStepLimit = "step_limit";
constexpr const char* kRetiredPool = "pp";          ///< What members had before there were resources.
constexpr const char* kObject = "an object";
constexpr int64_t kU32Max = UINT32_MAX;
constexpr int64_t kMostSteps = INT32_MAX;

std::vector<std::string> joined_lists(std::vector<std::string> list, const std::vector<std::string>& more)
{
   append(list, more);
   return list;
}

/// The only key of an object and its value, or null.
const json::Object::Entry* only_entry(const json::Value& value)
{
   const json::Object* object = value.object();
   return object != nullptr && object->size() == 1 ? &*object->begin() : nullptr;
}

} // namespace

const std::vector<ScenarioShape::NumberKey>& ScenarioShape::member_numbers()
{
   static const std::vector<NumberKey> kNumbers = {
      {kSeed, kU32Max},          {"passive_slot", kU8Max}, {"hp", kU16Max},
      {"status_counter", kU8Max}, {"experience", kU32Max},
   };
   return kNumbers;
}

const std::vector<ScenarioShape::NumberKey>& ScenarioShape::poke_numbers()
{
   static const std::vector<NumberKey> kNumbers = {
      {kParty, kMaxParties - 1},  {kMember, kU8Max},     {"hp", kU16Max},
      {"status_counter", kU8Max}, {"status_aux", kU8Max},
   };
   return kNumbers;
}

std::vector<std::string> ScenarioShape::problems(const json::Object& scenario)
{
   ScenarioShape shape;
   shape.check(scenario);
   return std::move(shape.problems_);
}

void ScenarioShape::check(const json::Object& scenario)
{
   static const std::vector<std::string> kKeys = {
      kSchemaKey, kTitle, kDescription, kExpect, kGenerator, kFormat, kSeed, kNoEscape, kField,
      kParties, kPokes, kChoices, kAnswers, kStop, kStepLimit, kTrace, kOwnerTexts,
   };
   has_keys("", scenario, kKeys);
   require(scenario.get(kSchemaKey).is(scenario_files::kSchema), kSchemaKey, ": '", scenario_files::kSchema, "'");

   for (const char* key : {kTitle, kDescription, kExpect})
   {
      require(!scenario.contains(key) || scenario.text(key) != nullptr, key, ": a string");
   }

   require(!scenario.contains(kGenerator) || battles::is_identifier(scenario.get(kGenerator)),
           "rng: a generator name (lower-case letters, digits and _; \"default\": the engine's)");
   name_in(scenario, kFormat, "");
   require(scenario.contains(kSeed), "scenario: a scenario needs \"seed\"");
   number_in(scenario, kSeed, "", 0, kU32Max);
   flag_in(scenario, kNoEscape, "");
   flag_in(scenario, kOwnerTexts, "");
   check_field(scenario.get(kField, json::Object()));
   check_parties(scenario.get(kParties));
   each(scenario, kPokes, &ScenarioShape::check_poke);
   each(scenario, kAnswers, &ScenarioShape::check_answer);
   each(scenario, kChoices, &ScenarioShape::check_turn);
   check_stop(scenario.get(kStop, kStopEnd));
   number_in(scenario, kStepLimit, "", 1, kMostSteps);

   json::Value given = scenario.get(kTrace, json::Object());

   if (const json::Object* trace = has_keys(kTrace, given, traces()))
   {
      for (const std::string& key : trace->keys())
      {
         flag_in(*trace, key, message(kTrace, "."));
      }
   }
}

template <typename... Pieces>
void ScenarioShape::require(bool is_right, const Pieces&... pieces)
{
   if (!is_right)
   {
      problems_.push_back(message(pieces...));
   }
}

const json::Object* ScenarioShape::has_keys(const std::string& where, const json::Value& value,
                                            const std::vector<std::string>& allowed)
{
   const json::Object* given = value.object();

   if (given == nullptr)
   {
      problems_.push_back(message(where, ": ", kObject));
      return nullptr;
   }

   for (const std::string& key : without(given->keys(), allowed))
   {
      problems_.push_back(message(where, where.empty() ? "" : ".", key, ": unknown member"));
   }

   return given;
}

void ScenarioShape::number_in(const json::Object& from, const std::string& key, const std::string& where,
                              int64_t lowest, int64_t highest)
{
   if (from.contains(key))
   {
      number(where + key, from.get(key), lowest, highest);
   }
}

void ScenarioShape::flag_in(const json::Object& from, const std::string& key, const std::string& where)
{
   require(!from.contains(key) || from.get(key).flag() != nullptr, where, key, ": true or false");
}

void ScenarioShape::name_in(const json::Object& from, const std::string& key, const std::string& where, bool or_null)
{
   if (from.contains(key))
   {
      name(where + key, from.get(key), or_null);
   }
}

void ScenarioShape::number(const std::string& where, const json::Value& value, int64_t lowest, int64_t highest)
{
   const int64_t* given = value.integer();
   require(given != nullptr && *given >= lowest && *given <= highest, where, ": an integer ", lowest, "..", highest);
}

void ScenarioShape::name(const std::string& where, const json::Value& value, bool or_null)
{
   require(value.text() != nullptr || (or_null && value.is_null()), where, ": a name", or_null ? " or null" : "");
}

void ScenarioShape::each(const json::Object& scenario, const std::string& key,
                         void (ScenarioShape::*check_one)(const std::string& where, const json::Value& value))
{
   if (!scenario.contains(key))
   {
      return;
   }

   const json::Array* given = scenario.array(key);

   if (given == nullptr)
   {
      problems_.push_back(key + ": a list");
      return;
   }

   for (size_t i = 0; i < given->size(); i++)
   {
      (this->*check_one)(message(key, "[", i, "]"), (*given)[i]);
   }
}

void ScenarioShape::check_field(const json::Value& value)
{
   if (const json::Object* field = has_keys(kField, value, {kWeather, kWeatherTurns}))
   {
      std::string inside = message(kField, ".");
      name_in(*field, kWeather, inside, true);
      number_in(*field, kWeatherTurns, inside, 0, kU8Max);
   }
}

void ScenarioShape::check_parties(const json::Value& value)
{
   const json::Array* parties = value.array();

   if (parties == nullptr || parties->empty() || parties->size() > kMaxParties)
   {
      problems_.push_back(message(kParties, ": a list of 1 to ", kMaxParties, " parties"));
      return;
   }

   for (size_t i = 0; i < parties->size(); i++)
   {
      check_party(message(kParties, "[", i, "]"), (*parties)[i]);
   }
}

void ScenarioShape::check_party(const std::string& where, const json::Value& value)
{
   const json::Object* party =
      has_keys(where, value, {kSide, kController, kPartyData, kMembers, kFlags, kRank, kAi, kBag});

   if (party == nullptr)
   {
      return;
   }

   std::string inside = where + ".";
   require(party->contains(kSide), where, ": a party needs \"side\"");
   number_in(*party, kSide, inside, 0, kU8Max);
   json::Value controller = party->get(kController, kDefaultController);
   require(controller.text() != nullptr && contains(controllers(), *controller.text()), inside, kController,
           ": one of ", join(controllers(), ", "));
   number_in(*party, kRank, inside, 0, kU8Max);
   name_in(*party, kAi, inside);
   check_numbers(*party, kBag, where, "item name -> count", 1, kU16Max);

   json::Value flags = party->get(kFlags, json::Array());
   bool are_known = flags.array() != nullptr && std::ranges::all_of(*flags.array(), [](const json::Value& one)
   {
      return one.text() != nullptr && contains(party_flags(), *one.text());
   });
   require(are_known, inside, kFlags, ": a list of ", join(party_flags(), ", "));
   check_members(where, *party);
}

void ScenarioShape::check_members(const std::string& where, const json::Object& party)
{
   if (party.contains(kPartyData) == party.contains(kMembers))
   {
      problems_.push_back(where + ": either \"data\" (a party of the data) or \"members\" (records)");
      return;
   }

   if (party.contains(kPartyData))
   {
      name_in(party, kPartyData, where + ".");
      return;
   }

   const json::Array* members = party.array(kMembers);

   if (members == nullptr || members->empty())
   {
      problems_.push_back(message(where, ".", kMembers, ": a non-empty list"));
      return;
   }

   for (size_t i = 0; i < members->size(); i++)
   {
      check_member(message(where, ".", kMembers, "[", i, "]"), (*members)[i]);
   }
}

void ScenarioShape::check_member(const std::string& where, const json::Value& value)
{
   static const std::vector<std::string> kKeys =
      joined_lists({kSpecies, kLevel, kMoves, kResources, kTrait, kItem, kStatus, kRetiredPool},
                   mapped(member_numbers(), &NumberKey::key));

   if (value.object() != nullptr && value.object()->contains(kRetiredPool))
   {
      problems_.push_back(message(where, ".", kRetiredPool,
                                  ": PP is a resource now: \"resources\": {\"pp\": [n per move slot]}"));
   }

   const json::Object* member = has_keys(where, value, kKeys);

   if (member == nullptr)
   {
      return;
   }

   std::string inside = where + ".";
   require(member->contains(kSpecies) && member->contains(kLevel), where,
           ": a member needs \"species\" and \"level\"");
   name_in(*member, kSpecies, inside);
   number_in(*member, kLevel, inside, 1, kU8Max);
   name_in(*member, kTrait, inside);
   name_in(*member, kItem, inside, true);
   name_in(*member, kStatus, inside, true);

   for (const NumberKey& one : member_numbers())
   {
      number_in(*member, one.key, inside, 0, one.most);
   }

   check_names(*member, kMoves, where, "move names", true);
   check_resources(*member, where);
}

void ScenarioShape::check_names(const json::Object& from, const std::string& key, const std::string& where,
                                const std::string& what, bool or_null)
{
   if (!from.contains(key))
   {
      return;
   }

   const json::Array* list = from.array(key);

   if (list == nullptr)
   {
      problems_.push_back(message(where, ".", key, ": a list of ", what));
      return;
   }

   for (size_t i = 0; i < list->size(); i++)
   {
      name(message(where, ".", key, "[", i, "]"), (*list)[i], or_null);
   }
}

void ScenarioShape::check_numbers(const json::Object& from, const std::string& key, const std::string& where,
                                  const std::string& what, int64_t lowest, int64_t highest)
{
   if (!from.contains(key))
   {
      return;
   }

   const json::Object* given = from.child(key);

   if (given == nullptr)
   {
      problems_.push_back(message(where, ".", key, ": an object of ", what));
      return;
   }

   for (const auto& [name, value] : *given)
   {
      number(message(where, ".", key, ".", name), value, lowest, highest);
   }
}

void ScenarioShape::check_resources(const json::Object& from, const std::string& where)
{
   if (!from.contains(kResources))
   {
      return;
   }

   const json::Object* given = from.child(kResources);

   if (given == nullptr)
   {
      problems_.push_back(message(where, ".", kResources,
                                  ": an object of resource name: value (or a list, one per move slot)"));
      return;
   }

   for (const auto& [name, value] : *given)
   {
      std::string place = message(where, ".", kResources, ".", name);
      const json::Array* slots = value.array();

      if (slots == nullptr)
      {
         number(place, value, 0, kU16Max);
         continue;
      }

      for (size_t i = 0; i < slots->size(); i++)
      {
         number(message(place, "[", i, "]"), (*slots)[i], 0, kU16Max);
      }
   }
}

void ScenarioShape::check_poke(const std::string& where, const json::Value& value)
{
   static const std::vector<std::string> kKeys = joined_lists(
      {kStatus, kCounters, kItem, kVolatiles, kStages, kResources}, mapped(poke_numbers(), &NumberKey::key));

   if (const json::Object* given = value.object())
   {
      for (const auto& [old, now] : scenario_files::retired_poke_keys())
      {
         if (given->contains(old))
         {
            problems_.push_back(message(where, ".", old, ": the poke key is '", now,
                                        "' now (the engine's generic name)"));
         }
      }
   }

   const json::Object* poke = has_keys(where, value, kKeys);

   if (poke == nullptr)
   {
      return;
   }

   std::string inside = where + ".";
   require(poke->contains(kParty) && poke->contains(kMember), where, ": a poke needs \"party\" and \"member\"");

   for (const NumberKey& one : poke_numbers())
   {
      number_in(*poke, one.key, inside, 0, one.most);
   }

   name_in(*poke, kStatus, inside, true);
   name_in(*poke, kItem, inside, true);
   check_numbers(*poke, kCounters, where, "volatile name: counter value", 0, kU8Max);
   check_names(*poke, kVolatiles, where, "volatile names", false);
   check_resources(*poke, where);
   check_numbers(*poke, kStages, where, "stage name: value", -ruleset_limits::kStageLimit,
                 ruleset_limits::kStageLimit);
}

void ScenarioShape::check_answer(const std::string& where, const json::Value& value)
{
   const json::Object::Entry* answer = only_entry(value);

   if (answer == nullptr || !contains(answer_kinds(), answer->first))
   {
      problems_.push_back(message(where, ": {kind: value} with kind one of ", join(answer_kinds(), ", ")));
      return;
   }

   number(message(where, ".", answer->first), answer->second, 0, kU8Max);
}

void ScenarioShape::check_turn(const std::string& where, const json::Value& value)
{
   const json::Array* choices = value.array();

   if (choices == nullptr)
   {
      check_choice(where, value);
      return;
   }

   require(!choices->empty(), where, ": a non-empty list of choices");

   for (size_t i = 0; i < choices->size(); i++)
   {
      check_choice(message(where, "[", i, "]"), (*choices)[i]);
   }
}

void ScenarioShape::check_choice(const std::string& where, const json::Value& value)
{
   static const std::vector<std::string> kItemKeys = {kItem, kMember, kSlot, kTarget};
   static const std::vector<std::string> kChoiceKeys = {kMove, kTarget, kSwitch};

   if (value.is(kFirstMove) || value.is(kRunAway))
   {
      return;
   }

   const json::Object* choice = value.object();
   std::string inside = where + ".";

   if (choice != nullptr && choice->contains(kItem))
   {
      require(without(choice->keys(), kItemKeys).empty(), where, ": an item choice has ", join(kItemKeys, ", "));
      name_in(*choice, kItem, inside);

      for (const char* key : {kTarget, kMember, kSlot})
      {
         number_in(*choice, key, inside, 0, kU8Max);
      }

      return;
   }

   if (choice == nullptr || !without(choice->keys(), kChoiceKeys).empty() ||
       choice->contains(kMove) == choice->contains(kSwitch))
   {
      problems_.push_back(where + ": \"first\", \"run\", {\"move\": slot or name, \"target\": n} or "
                                  "{\"switch\": member}");
      return;
   }

   const json::Value& move = choice->get(kMove);
   require(!choice->contains(kMove) || move.text() != nullptr || move.integer() != nullptr, where,
           ".move: a slot or a move name");
   number_in(*choice, kTarget, inside, 0, kU8Max);
   number_in(*choice, kSwitch, inside, 0, kU8Max);
}

void ScenarioShape::check_stop(const json::Value& value)
{
   if (value.is(kStopEnd))
   {
      return;
   }

   const json::Object::Entry* stop = only_entry(value);

   if (stop == nullptr || stop->first == kStopEnd || !contains(stop_kinds(), stop->first))
   {
      problems_.push_back("stop: \"end\", {\"turns\": n} or {\"steps\": n}");
      return;
   }

   number(message(kStop, ".", stop->first), stop->second, 1, kU16Max);
}

} // namespace jasper::battle_edits
