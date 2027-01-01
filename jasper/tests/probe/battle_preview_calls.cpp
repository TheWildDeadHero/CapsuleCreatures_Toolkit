/// @file
/// The previews of a battle's data, for comparisons.
#include "battle_steps.h"
#include "battles/previews/call_preview.h"
#include "battles/previews/combine_texts.h"
#include "battles/previews/damage_trace.h"
#include "battles/previews/party_previews.h"
#include "battles/previews/record_preview.h"
#include "calls.h"
#include "compilers/battles/battle_info.h"

namespace jasper::probe
{

using namespace battle_edits;

namespace
{

template <typename T>
json::Value optional_value(const std::optional<T>& value)
{
   return value ? json::Value(*value) : json::Value();
}

std::optional<std::string> text_of(const json::Object& request, const char* key)
{
   const std::string* text = request.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

std::vector<json::Object> records_of(const json::Object& request)
{
   std::vector<json::Object> records;

   for (const json::Object* one : request.objects("records"))
   {
      records.push_back(*one);
   }

   return records;
}

Values numbers_of(const json::Object& given)
{
   Values numbers;

   for (const auto& [name, value] : given)
   {
      numbers[name] = value.integer() != nullptr ? *value.integer() : 0;
   }

   return numbers;
}

std::vector<std::string> texts_of(const json::Object& given, const char* key)
{
   return given.array(key) != nullptr ? given.array(key)->texts() : std::vector<std::string>();
}

BattlerChoice battler_of(const json::Object& given)
{
   return {.species = *given.text("species"),
           .level = given.integer("level", 1),
           .trait = text_of(given, "trait"),
           .passive = text_of(given, "passive"),
           .status = text_of(given, "status"),
           .item = text_of(given, "item"),
           .gene = given.integer("genes", 0),
           .training = given.integer("training", 0),
           .hp_percent = given.integer("hp_pct", battles::kPercent),
           .stage = given.integer("stage", 0),
           .volatiles = texts_of(given, "volatiles"),
           .side_conditions = texts_of(given, "side"),
           .active = static_cast<int>(given.integer("active", 1))};
}

} // namespace

json::Value derive_record(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   json::Array rows;

   for (const DerivedRow& row : record_previews::derived(*project, text_of(request, "species"),
                                                         *request.child("values")))
   {
      rows.add(json::Array{row.index, row.role, row.state, record_previews::text_of(row.value),
                           record_previews::text_of(row.rederived)});
   }

   return json::Object{{"roles", json::Array::of(record_previews::input_roles(*project))}, {"rows", std::move(rows)}};
}

json::Value transfer_record(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   std::optional<std::string> sender = text_of(request, "sender");
   SentRecord sent = record_previews::transfer(
      *project, text_of(request, "species"), *request.child("values"),
      sender ? std::optional<std::filesystem::path>(*sender) : std::nullopt);
   std::vector<std::string> received(sent.made.received.begin(), sent.made.received.end());
   return json::Object{{"record", sent.record}, {"received", json::Array::of(received)},
                       {"flags", json::Array::of(sent.made.flags())}, {"rederived", json::Array::of(sent.rederived)},
                       {"bytes", sent.bytes}};
}

json::Value preview_combination(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   std::vector<json::Object> records = records_of(request);
   combine_values::State state = combine_texts::read_state(request.text_or("state", ""));
   CombineOutcome outcome = combine_texts::preview(*project, *request.text("name"), records, state);
   json::Array chances;
   json::Array options;

   for (int one : outcome.chances)
   {
      chances.add(one);
   }

   for (const CombineOption& one : outcome.options)
   {
      options.add(json::Array{one.rule, optional_value(one.species), optional_value(one.group), one.level, one.fee,
                              one.weight, one.by_chance});
   }

   return json::Object{{"text", combine_texts::text_of(outcome, records)}, {"status", outcome.status},
                       {"by_chance", outcome.by_chance}, {"chances", std::move(chances)},
                       {"options", std::move(options)}};
}

json::Value preview_call(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   call_preview::Creatures creatures = {.callee = *request.child("callee")};

   if (const json::Object* caller = request.child("caller"))
   {
      creatures.caller = *caller;
   }

   return call_preview::text_of(call_preview::of(*project->compiled(), *request.text("name"), creatures,
                                                 numbers_of(*request.child("parts"))));
}

json::Value preview_party(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   std::shared_ptr<const battles::BattleInfo> battle = project->compiled();
   party_previews::Stay stay = {.level = request.integer("level", 1), .gained = request.integer("gained", 0),
                                .species = text_of(request, "species")};
   json::Object actions;
   json::Array fees;
   json::Array gains;

   for (const auto& [name, member] :
        party_previews::users_of_actions(*battle, records_of(request), numbers_of(*request.child("game"))))
   {
      actions.set(name, optional_value(member));
   }

   for (const battles::NurseryInfo& one : battle->combine.nurseries)
   {
      fees.add(party_previews::fee_of(*battle, one.name, stay));
      gains.add(party_previews::gain_of(*battle, one.name, stay));
   }

   return json::Object{{"actions", std::move(actions)}, {"fees", std::move(fees)}, {"gains", std::move(gains)}};
}

json::Value trace_damage(const json::Object& request)
{
   std::unique_ptr<BattleProject> project = opened_battle(request);
   DamageTrace made = damage_traces::of(*project, {.attacker = battler_of(*request.child("attacker")),
                                                   .defender = battler_of(*request.child("defender")),
                                                   .move = *request.text("move"),
                                                   .roll = request.integer("roll", 0),
                                                   .is_critical = request.get("crit") == json::Value(true),
                                                   .is_spread = request.get("spread") == json::Value(true),
                                                   .weather = text_of(request, "weather")});
   json::Object inputs;
   json::Array steps;

   for (const auto& [name, value] : made.inputs)
   {
      inputs.set(name, value);
   }

   for (const ShownStep& one : made.steps)
   {
      steps.add(json::Array{one.index, one.variable, optional_value(one.before), one.value, one.text});
   }

   return json::Object{{"damage", made.damage}, {"decisive", optional_value(made.decisive)},
                       {"hit_type", made.hit_type}, {"own_type", made.own_type}, {"inputs", std::move(inputs)},
                       {"steps", std::move(steps)}};
}

} // namespace jasper::probe
