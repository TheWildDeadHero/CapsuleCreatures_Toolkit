/// @file
/// See nursery_compiler.h.
#include "compilers/battles/nursery_compiler.h"

#include <algorithm>
#include <tuple>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/method_records.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kAllowEggs = "allow_eggs";
constexpr const char* kValue = "value";
constexpr const char* kMethod = "method";
constexpr const char* kSlots = "slots";

const Keys kValueKeys = {kValue};
const Keys kEggKeys = {"role", "counter", "cycles_field", "step_effect", "hatch_script", "name", "sprite",
                       "sprite_field"};
const Keys kNurseryKeys = {kSlots, kMethod, "check", "odds_scale", "gain", "fee"};
const Keys kNamedKeys = {kSlots, kMethod, "check", "odds_scale", "gain", "fee", "name"};

/// The sections that say whether eggs take part, in the order of the engine's flags.
const std::vector<std::string> kEggSections = {"rules", "recruit", "lead", "transformation"};

int number_of(const std::vector<std::string>& names, const json::Value& name, const std::string& what,
              const std::string& where)
{
   int index = position(names, name);

   if (index < 0)
   {
      refuse(where, ": ", quote(name), " is not a ", what, " (", listed(names, "none declared"), ")");
   }

   return index;
}

bool allows_eggs(const json::Value& value, const std::string& place)
{
   return value.is_truthy() && flag(object_in(value), kAllowEggs, false, place);
}

/// Checks that the counter can hold the steps of every egg.
void check_counter(const std::vector<CombineMethod>& methods, int64_t most, const json::Value& counter, int64_t top,
                   const std::string& place)
{
   for (const CombineMethod& method : methods)
   {
      int64_t steps = most * method.cycle_steps;

      if (method.lays_eggs() && steps > top)
      {
         refuse(place, ".counter: ", quote(counter), " holds up to ", top, "; ", quote(method.record.name),
                " seeds up to ", most, " x ", method.cycle_steps, " = ", steps, " steps");
      }
   }
}

} // namespace

const std::vector<std::string>& NurseryCompiler::transfer_rules()
{
   static const std::vector<std::string> kRules = {"refuse", "hatch"};
   return kRules;
}

const std::vector<std::string>& NurseryCompiler::stay_parts()
{
   static const std::vector<std::string> kParts = {"level", "levels_gained", "count", "slot"};
   return kParts;
}

std::pair<int, int64_t> NurseryCompiler::single_role(const RecordLayout& layout, const json::Value& name,
                                                     const std::string& where)
{
   if (position(mapped(layout.custom, &CustomRole::name), name) < 0)
   {
      refuse(where, ": ", quote(name), " is not a stored custom role of the layout");
   }

   RoleShape shape = layout.find(*name.text()).value();

   if (shape.count != 1)
   {
      refuse(where, ": ", quote(name), " must be a custom role of one element");
   }

   return {shape.id, layout.highest_value(*name.text())};
}

int NurseryCompiler::step_number(const std::vector<StepEffect>& steps, const json::Value& name,
                                 const std::string& where)
{
   return number_of(mapped(steps, &StepEffect::name), name, "step effect", where);
}

std::vector<std::string> NurseryCompiler::expression_texts(const json::Object& manifest)
{
   std::vector<std::string> texts;
   auto add = [&](const json::Value& source)
   {
      for (const char* key : {"gain", "fee"})
      {
         method_records::add_text(texts, value_in(value_in(source, key), kValue));
      }
   };
   add(manifest.get(kNursery));
   std::ranges::for_each(method_records::rows(manifest.get(kNurseries)), add);
   return texts;
}

NurseryCompiler::NurseryCompiler(BattleInfo& battle, const json::Object& manifest) :
   battle_(battle), manifest_(manifest), where_(battle.structure_name)
{
}

int NurseryCompiler::field_number(const json::Value& name, const std::string& place) const
{
   return number_of(mapped(battle_.species_fields, &SpeciesField::name), name, "species field", place);
}

std::optional<EggInfo> NurseryCompiler::compile_eggs(const BattleTexts& texts) const
{
   const std::vector<CombineMethod>& methods = battle_.combine.methods;
   const json::Value& given = manifest_.get(kEggs);

   if (given.is_null())
   {
      if (auto laying = std::ranges::find_if(methods, &CombineMethod::lays_eggs); laying != methods.end())
      {
         refuse(where_, ": combine_methods ", quote(laying->record.name), " delivers eggs: the structure needs its ",
                kEggs, " section");
      }

      return std::nullopt;
   }

   std::string place = message(where_, ": ", kEggs);
   const json::Object& eggs = check_keys(given, kEggKeys, place);
   EggInfo made = {};
   int64_t role_top = 0;
   std::tie(made.role, role_top) = single_role(battle_.layout, eggs.get("role"), place + ".role");
   std::tie(made.counter, made.counter_max) = single_role(battle_.layout, eggs.get("counter"), place + ".counter");
   made.role_name = *eggs.text("role");
   made.counter_name = *eggs.text("counter");

   if (made.role_name == made.counter_name)
   {
      refuse(place, ": role and counter must be two roles");
   }

   made.cycles_field = field_number(eggs.get("cycles_field"), place + ".cycles_field");
   made.step_effect = step_number(battle_.step_effects, eggs.get("step_effect"), place + ".step_effect");
   made.cycles_name = at(battle_.species_fields, made.cycles_field).name;
   int most = 0;

   for (const SpeciesInfo& one : battle_.species)
   {
      most = std::max(most, one.fields.at(made.cycles_name));
   }

   check_counter(methods, most, eggs.get("counter"), made.counter_max, place);
   const json::Value& script = eggs.get("hatch_script");

   if (!script.is_null() && script.text() == nullptr)
   {
      refuse(place, ".hatch_script: a script name (or leave it out)");
   }

   json::Value name = eggs.get("name", kDefaultEggName);
   size_t length = name.text() != nullptr ? character_count(*name.text()) : 0;

   if (length < 1 || length > static_cast<size_t>(kMaxEggName))
   {
      refuse(place, ".name: 1 to ", kMaxEggName, " letters");
   }

   const json::Value& sprite = eggs.get("sprite");

   if (!sprite.is_null() && (sprite.text() == nullptr || sprite.text()->empty()))
   {
      refuse(place, ".sprite: an asset name (or leave it out)");
   }

   const json::Value& sprite_field = eggs.get("sprite_field");
   made.sprite_field = sprite_field.is_null() ? kNone8 : field_number(sprite_field, place + ".sprite_field");
   made.flags = egg_flags();
   made.hatch_script = script.is_null() ? std::nullopt : std::optional(*script.text());
   made.field_actions = allowed(field_compiler::kActions);
   made.step_effects = allowed(field_compiler::kSteps);
   made.name = texts.text(name, place + ".name");
   made.sprite = sprite.is_null() ? 0 : asset_key(sprite, place + ".sprite");
   return made;
}

int NurseryCompiler::egg_flags() const
{
   int flags = transfer_flags();

   for (size_t i = 0; i < kEggSections.size(); i++)
   {
      if (allows_eggs(manifest_.get(kEggSections[i]), message(where_, ": ", kEggSections[i])))
      {
         flags |= 1 << i;
      }
   }

   return flags;
}

uint32_t NurseryCompiler::allowed(const std::string& key) const
{
   uint32_t bits = 0;
   json::Array entries = method_records::rows(manifest_.get(key));

   for (size_t i = 0; i < entries.size(); i++)
   {
      if (entries[i].object() != nullptr && allows_eggs(entries[i], message(where_, ": ", key, "[", i, "]")))
      {
         bits |= uint32_t{1} << i;
      }
   }

   return bits;
}

int NurseryCompiler::transfer_flags() const
{
   std::string rule = one_of(manifest_.get(kTransferEggs, transfer_rules()[0]), transfer_rules(),
                             message(where_, ": ", kTransferEggs));
   return rule == transfer_rules()[1] ? kTransferHatch : 0;
}

void NurseryCompiler::check_egg_key(const std::optional<EggInfo>& eggs) const
{
   bool is_taken = eggs && eggs->role_name != TransferTable::kEggRole &&
                   contains(mapped(battle_.layout.custom, &CustomRole::name), TransferTable::kEggRole);

   if (is_taken)
   {
      std::string role = quote(TransferTable::kEggRole);
      refuse(where_, ": monster_layout: the custom role ", role, " has the egg role's transfer key (the name ", role,
             "); rename it or make it the egg role");
   }
}

std::vector<NurseryCompiler::Source> NurseryCompiler::sources(const json::Object& manifest, const std::string& where)
{
   const json::Value& one = manifest.get(kNursery);
   const json::Value& several = manifest.get(kNurseries);
   std::vector<Source> found;

   if (several.is_null())
   {
      if (!one.is_null())
      {
         found.push_back({kNursery, one, message(where, ": ", kNursery)});
      }

      return found;
   }

   if (!one.is_null())
   {
      refuse(where, ": ", kNursery, " or ", kNurseries, ", not both");
   }

   if (several.array() == nullptr || several.array()->empty())
   {
      refuse(where, ": ", kNurseries, ": a list of one or more nurseries");
   }

   for (const json::Value& entry : *several.array())
   {
      std::string place = message(where, ": ", kNurseries, "[", found.size(), "]");
      const json::Object& source = check_keys(entry, kNamedKeys, place);
      const json::Value& name = source.get("name");

      if (!is_identifier(name) || count_of(*name.text()) > kMaxName)
      {
         refuse(place, ".name: 1 to ", kMaxName, " lower-case letters, digits and _ (a letter first)");
      }

      if (position(mapped(found, &Source::name), name) >= 0)
      {
         refuse(place, ".name: ", quote(name), " is the name of two nurseries");
      }

      found.push_back({*name.text(), entry, place});
   }

   return found;
}

std::vector<NurseryInfo> NurseryCompiler::compile(const PlatformLimits& limits) const
{
   std::vector<Source> given = sources(manifest_, where_);

   if (count_of(given) > limits.max_nurseries)
   {
      refuse(where_, ": ", kNurseries, ": ", given.size(), " nurseries (at most ", limits.max_nurseries,
             " on this platform)");
   }

   std::vector<NurseryInfo> found;

   for (const Source& source : given)
   {
      NurseryInfo one = compile(source, limits);

      if (std::ranges::find(found, one.key, &NurseryInfo::key) != found.end())
      {
         refuse(source.place, ".name: ", quote(source.name), " has another nursery's save key; rename one");
      }

      found.push_back(std::move(one));
   }

   return found;
}

NurseryInfo NurseryCompiler::compile(const Source& source, const PlatformLimits& limits) const
{
   const std::string& place = source.place;
   const json::Object& given = check_keys(source.given, manifest_.contains(kNurseries) ? kNamedKeys : kNurseryKeys,
                                          place);
   const std::vector<CombineMethod>& methods = battle_.combine.methods;
   auto name_of = [](const CombineMethod& method) { return method.record.name; };
   int method = position(mapped(methods, name_of), given.get(kMethod));

   if (method < 0 || !at(methods, method).is_nursery())
   {
      std::vector<CombineMethod> nurseries = kept(methods, [](const CombineMethod& one) { return one.is_nursery(); });
      refuse(place, ".method: a combination method of kind ", quote(CombineCompiler::kNursery), " (",
             listed(mapped(nurseries, name_of), "none declared"), ")");
   }

   const MethodRecord& record = at(methods, method).record;
   NurseryInfo made = {};
   made.name = source.name;
   made.key = layout_compiler::name_hash("nursery:" + source.name);
   made.slots = integer(given.get(kSlots, record.max), record.min, limits.max_nursery_slots, place + ".slots");

   if (made.slots < record.max)
   {
      refuse(place, ".slots: ", made.slots, " slots; ", quote(record.name), " takes up to ", record.max, " inputs");
   }

   made.method = method;
   made.method_name = record.name;
   made.check = step_number(battle_.step_effects, given.get("check"), place + ".check");
   made.odds_scale = integer(given.get("odds_scale", kDefaultOddsScale), 1, kU16Max, place + ".odds_scale");
   std::tie(made.gains, made.gain) = compile_value(given, "gain", limits, source.name, place);
   std::tie(made.charges, made.fee) = compile_value(given, "fee", limits, source.name, place);
   return made;
}

std::pair<bool, int> NurseryCompiler::compile_value(const json::Object& source, const std::string& key,
                                                    const PlatformLimits& limits, const std::string& owner,
                                                    const std::string& place) const
{
   if (source.child(key) == nullptr)
   {
      return {flag(source, key, false, place), kNone16};
   }

   std::string value_place = message(place, ".", key);
   const json::Object& given = check_keys(source.get(key), kValueKeys, value_place);
   ValueScope scope(battle_, {kStay}, {0}, 1, battle_.combine.scope, where_);
   Bounds level = {0, battle_.rules.level_max};
   std::vector<Bounds> ranges = {level, level, {1, limits.max_nursery_slots}, {0, limits.max_nursery_slots - 1}};

   for (size_t i = 0; i < ranges.size(); i++)
   {
      scope.replace(stay_parts()[i], ranges[i], "in.stay." + stay_parts()[i]);
   }

   ValueCompiler values(battle_.combine.expressions, std::move(scope));
   return {true, values.compile(given.get(kValue), ValueKind::Stay, message(owner, " ", key), value_place + ".value")};
}

void NurseryCompiler::check_methods() const
{
   std::vector<std::string> run = mapped(battle_.combine.nurseries, &NurseryInfo::method_name);

   for (const CombineMethod& method : battle_.combine.methods)
   {
      if (method.is_nursery() && !contains(run, method.record.name))
      {
         refuse(where_, ": combine_methods ", quote(method.record.name),
                " is a nursery method: the structure's ", kNursery, " must run it (or one of its ", kNurseries, ")");
      }
   }
}

} // namespace jasper::battles
