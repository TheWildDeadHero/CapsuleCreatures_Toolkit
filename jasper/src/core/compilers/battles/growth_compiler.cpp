/// @file
/// See growth_compiler.h.
#include "compilers/battles/growth_compiler.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/when_rules.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kTransformation = "transformation";
constexpr const char* kForms = "forms";
constexpr const char* kWhen = "when";
constexpr const char* kOn = "on";
constexpr const char* kTimeOfDay = "time_of_day";
constexpr int kMaxContexts = 8;
constexpr int kMaxFormNames = 0xFE;
constexpr int64_t kMaxTraining = UINT8_MAX;
constexpr int kContextLimit = (1 << 30) - 1;
constexpr Bounds kByteRange = {0, kU8Max};

const Keys kTransformationKeys = {"context_values", "cancel", "blocked", "learn", "form_role", "allow_eggs"};
const Keys kContextKeys = {"name", "values", "range", "default"};
const Keys kTrainingKeys = {"gain", "stat_cap", "total_cap", "yields", "point"};
const Keys kTransformKeys = {"into", kWhen, kOn, "takes_item", "also"};
const Keys kFormKeys = {"name", "types", "base", "passives", "front", "back", kWhen, kOn};

std::vector<std::string> value_names(const json::Value& value, const std::string& where)
{
   const json::Array* names = value.array();

   if (names == nullptr || names->empty() || !std::ranges::all_of(*names, is_identifier))
   {
      refuse(where, ".values: a list of lower-case identifiers (value 0 first)");
   }

   if (distinct(names->texts()).size() != names->size())
   {
      refuse(where, ".values: a name is given twice");
   }

   return names->texts();
}

Bounds context_range(const json::Value& value, const std::string& where)
{
   std::string place = where + ".range";
   const json::Array* ends = value.array();
   auto is_number = [](const json::Value& end)
   {
      return end.integer() != nullptr || end.flag() != nullptr || end.big() != nullptr;
   };

   if (ends == nullptr || ends->size() != kPair || !std::ranges::all_of(*ends, is_number))
   {
      refuse(place, ": [lo, hi]");
   }

   int low = integer((*ends)[0], -kContextLimit, kContextLimit, place);
   int high = integer((*ends)[1], -kContextLimit, kContextLimit, place);

   if (low > high)
   {
      refuse(place, ": [lo, hi]");
   }

   return {low, high};
}

ContextValue compile_context(const json::Value& entry, const std::string& where,
                             const std::vector<ContextValue>& before)
{
   const json::Object& given = check_keys(entry, kContextKeys, where);

   if (!is_identifier(given.get("name")))
   {
      refuse(where, ".name: a lower-case identifier");
   }

   ContextValue made = {};
   made.name = *given.text("name");

   if (std::ranges::find(before, made.name, &ContextValue::name) != before.end() || made.name == WhenScope::kTrigger ||
       made.name == WhenScope::kItem)
   {
      refuse(where, ".name: ", quote(made.name), " is taken");
   }

   if (given.contains("values") && given.contains("range"))
   {
      refuse(where, ": give values (names) or range, not both");
   }

   made.range = kByteRange;

   if (given.contains("values"))
   {
      made.values = value_names(given.get("values"), where);
      made.range = {0, count_of(made.values) - 1};
   }
   else if (given.contains("range"))
   {
      made.range = context_range(given.get("range"), where);
   }

   bool is_clock = made.name == kTimeOfDay;

   if (is_clock && !kByteRange.holds(made.range))
   {
      refuse(where, ": the clock's time of day is 0 to ", kByteRange.high);
   }

   json::Value usual = given.get("default", made.range.low);

   if (usual.text() != nullptr)
   {
      int index = position(made.values, usual);

      if (index < 0)
      {
         refuse(where, ".default: one of ", listed(made.values, "its values (none named)"));
      }

      usual = index;
   }

   made.usual = integer(usual, made.range.low, made.range.high, where + ".default");
   made.source = is_clock ? 1 : 0;
   return made;
}

std::pair<std::optional<int>, bool> form_role(const json::Value& value, const RecordLayout& layout,
                                              const std::string& place)
{
   if (value.is_null())
   {
      return {std::nullopt, false};
   }

   std::vector<std::string> names = mapped(layout.every_custom(), &CustomRole::name);

   if (position(names, value) < 0)
   {
      refuse(place, ".form_role: a custom role of the layout (the record's form)");
   }

   const std::string& name = *value.text();
   std::optional<RoleShape> stored = layout.find(name);
   RoleShape role = stored ? *stored : layout.find_unstored(name).value();

   if (role.count != 1)
   {
      refuse(place, ".form_role: ", quote(name), " holds ", role.count, " elements; a form is one value");
   }

   return {role.id, stored.has_value()};
}

bool is_form_name(const std::string& name)
{
   auto is_letter = [](char c) { return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'); };
   return !name.empty() && is_letter(name[0]) && std::ranges::all_of(name, [&](char c)
   {
      return is_letter(c) || (c >= '0' && c <= '9') || c == '_';
   });
}

uint32_t picture(const json::Object& form, const std::string& side, uint32_t usual, const std::string& place)
{
   if (!form.contains(side))
   {
      return usual;
   }

   return form.get(side).is_truthy() ? asset_key(form.get(side), place + "." + side) : 0;
}

} // namespace

const std::vector<std::string>& GrowthCompiler::gain_arguments()
{
   static const std::vector<std::string> kArguments = {"yield", "value", "total", "level"};
   return kArguments;
}

std::vector<ContextValue> GrowthCompiler::compile_contexts(const json::Value& value, const std::string& where)
{
   std::vector<ContextValue> found;

   if (value.is_null())
   {
      return found;
   }

   if (value.array() == nullptr || value.array()->size() > kMaxContexts)
   {
      refuse(where, ": a list of at most ", kMaxContexts, " context values");
   }

   for (const json::Value& entry : *value.array())
   {
      found.push_back(compile_context(entry, message(where, "[", found.size(), "]"), found));
   }

   return found;
}

std::vector<std::string> GrowthCompiler::form_names(const json::Array& species)
{
   std::vector<std::string> names = {kBaseForm};

   for (const json::Object* entry : species.objects())
   {
      for (const json::Object* form : entry->objects(kForms))
      {
         const std::string* name = form->text("name");

         if (name != nullptr && lowered(*name) != kBaseForm)
         {
            names.push_back(*name);
         }
      }
   }

   return distinct(names);
}

TransformationInfo GrowthCompiler::compile_transformation(const json::Value& value, const RecordLayout& layout,
                                                          const std::string& where)
{
   const std::vector<std::string>& triggers = WhenScope::triggers();
   std::string place = message(where, ": ", kTransformation);
   json::Value whole_value = value.is_null() ? json::Value(json::Object()) : value;
   const json::Object& given = check_keys(whole_value, kTransformationKeys, place);
   json::Value cancel = given.get("cancel", json::Array());
   auto is_unknown = [&](const json::Value& trigger) { return position(triggers, trigger) < 0; };

   if (cancel.array() == nullptr || std::ranges::any_of(*cancel.array(), is_unknown))
   {
      refuse(place, ".cancel: a list of triggers (", join(triggers, ", "), ")");
   }

   if (cancel.array()->contains("item_use"))
   {
      refuse(place, ".cancel: 'item_use' is the item's own logic (it transforms or fails); a player cannot stop it");
   }

   TransformationInfo found = {};
   found.learn = flag(given, "learn", true, place);
   std::tie(found.form_role, found.form_stored) = form_role(given.get("form_role"), layout, place);
   found.contexts = compile_contexts(given.get("context_values"), place + ".context_values");

   for (const std::string& trigger : cancel.array()->texts())
   {
      found.cancel |= 1 << index_of(triggers, trigger);
   }

   if (const std::string* role = given.text("form_role"))
   {
      found.form_role_name = *role;
   }

   found.blocked = given.get("blocked");
   return found;
}

GrowthCompiler::GrowthCompiler(const BattleInfo& battle, const json::Object& manifest, const NameIndex& types,
                               const NameIndex& passives) :
   battle_(battle), manifest_(manifest), types_(types), passives_(passives)
{
}

GrowthInfo GrowthCompiler::compile()
{
   std::string place = message(battle_.structure_name, ": ", kTransformation);
   found_ = {};
   found_.transformation = compile_transformation(manifest_.get(kTransformation), battle_.layout,
                                                  battle_.structure_name);
   found_.scope = std::make_shared<WhenScope>(battle_, found_.transformation.contexts, place);
   const json::Array* given = manifest_.array("species");
   std::vector<const json::Object*> entries = manifest_.objects("species");
   std::vector<std::string> names = form_names(given != nullptr ? *given : json::Array());

   for (const SpeciesInfo& one : battle_.species)
   {
      // The creatures are in the order of their keys, the entries in that of the file.
      int index = place_of_first(entries, [&](const json::Object* entry) { return entry->get("name").is(one.name); });
      found_.species.push_back(compile_species(
         one, *at(entries, index), message(battle_.name, ": species[", index, "] (", one.name, ")"), names));
   }

   if (!found_.transformation.blocked.is_null())
   {
      found_.blocked = add(when_rules::compile(found_.transformation.blocked, {}, found_.scope, place + ".blocked",
                                               "blocked"));
   }

   if (found_.rules.size() > kMaxRules)
   {
      refuse(battle_.name, ": more than ", kMaxRules, " growth rules");
   }

   if (names.size() > kMaxFormNames)
   {
      refuse(battle_.name, ": more than ", kMaxFormNames, " distinct form names");
   }

   found_.form_names = std::move(names);
   found_.training = compile_training(manifest_.get("training"));
   found_.rederive = rederived_roles();
   return std::move(found_);
}

int GrowthCompiler::add(GrowthRule rule)
{
   return found_.add(std::move(rule));
}

std::vector<std::string> GrowthCompiler::rederived_roles() const
{
   std::vector<std::string> roles;

   for (const GenerationEntry& one : battle_.generation)
   {
      bool reads = one.formula && std::ranges::any_of(one.formula->inputs, [&](const std::string& name)
      {
         return name.starts_with(kSpeciesPrefix) || name == found_.transformation.form_role_name;
      });

      if (reads && battle_.layout.find(one.role))
      {
         roles.push_back(one.role);
      }
   }

   return roles;
}

SpeciesGrowth GrowthCompiler::compile_species(const SpeciesInfo& species, const json::Object& entry,
                                              const std::string& place, const std::vector<std::string>& names)
{
   SpeciesGrowth growth = {species.name, {}, {}, {}, 0};
   json::Value transforms = entry.get("transforms", json::Array());

   if (transforms.array() == nullptr || transforms.array()->size() > kMaxTransforms)
   {
      refuse(place, ".transforms: a list of at most ", kMaxTransforms, " rules");
   }

   for (const json::Value& one : *transforms.array())
   {
      growth.transforms.push_back(compile_transform(one, species,
                                                    message(place, ".transforms[", growth.transforms.size(), "]")));
   }

   json::Value forms = entry.get(kForms, json::Array());

   if (forms.array() == nullptr || forms.array()->size() > kMaxForms)
   {
      refuse(place, ".forms: a list of at most ", kMaxForms, " forms");
   }

   if (!forms.array()->empty() && !found_.transformation.form_role)
   {
      refuse(place, ".forms: the structure's transformation.form_role names no record role for the form");
   }

   for (size_t i = 0; i < forms.array()->size(); i++)
   {
      std::string form_place = message(place, ".forms[", i, "]");
      const json::Object& form = check_keys((*forms.array())[i], kFormKeys, form_place);

      if (lowered(form.text_or("name", "")) == kBaseForm)
      {
         growth.base_rule = compile_base(form, species, growth.base_rule.has_value(), form_place);
      }
      else
      {
         growth.forms.push_back(compile_form(form, species, growth.forms, names, form_place));
      }
   }

   growth.base_triggers = growth.base_rule ? at(found_.rules, *growth.base_rule).triggers : 0;
   return growth;
}

TransformInfo GrowthCompiler::compile_transform(const json::Value& value, const SpeciesInfo& species,
                                                const std::string& place)
{
   const json::Object& given = check_keys(value, kTransformKeys, place);
   std::vector<std::string> names = battle_.species_names();
   TransformInfo made = {};
   made.into = position(names, given.get("into"));

   if (made.into < 0 || &at(battle_.species, made.into) == &species)
   {
      refuse(place, ".into: another species");
   }

   made.also = given.get("also").is_null() ? kNone16 : position(names, given.get("also"));

   if (made.also < 0)
   {
      refuse(place, ".also: a species (made beside it into a free party slot)");
   }

   made.takes_item = flag(given, "takes_item", false, place);

   if (!given.contains(kWhen))
   {
      refuse(place, ".when: required (the rule's expression)");
   }

   made.into_name = *given.text("into");
   made.also_name = made.also == kNone16 ? std::nullopt : std::optional(*given.text("also"));
   made.rule = add(when_rules::compile(given.get(kWhen), given.get(kOn), found_.scope, place,
                                       message(species.name, " -> ", made.into_name)));
   made.triggers = at(found_.rules, made.rule).triggers;
   return made;
}

int GrowthCompiler::compile_base(const json::Object& form, const SpeciesInfo& species, bool is_known,
                                 const std::string& place)
{
   if (is_known || !form.contains(kWhen) || !without(form.keys(), {"name", kWhen, kOn}).empty())
   {
      refuse(place, ": a ", quote(kBaseForm),
             " entry gives the rule back to the species' own form: only when (and on), once");
   }

   return compile_form_rule(form, species, kBaseForm, place);
}

int GrowthCompiler::compile_form_rule(const json::Object& form, const SpeciesInfo& species, const std::string& name,
                                      const std::string& place)
{
   if (!found_.transformation.form_stored)
   {
      refuse(place, ".when: a form chosen by rules is written to the record: the form role ",
             quote(found_.transformation.form_role_name.value_or("")), " must be stored");
   }

   return add(when_rules::compile(form.get(kWhen), form.get(kOn), found_.scope, place,
                                  message(species.name, " form ", name)));
}

FormInfo GrowthCompiler::compile_form(const json::Object& form, const SpeciesInfo& species,
                                      const std::vector<FormInfo>& before, const std::vector<std::string>& names,
                                      const std::string& place)
{
   const std::string* name = form.text("name");
   bool is_taken = name != nullptr && std::ranges::any_of(before, [&](const FormInfo& one)
   {
      return lowered(one.name) == lowered(*name);
   });

   if (name == nullptr || !is_form_name(*name) || is_taken)
   {
      refuse(place, ".name: a new word (", quote(kBaseForm), " is the species itself)");
   }

   FormInfo made = {};
   made.name = *name;
   made.name_id = index_of(names, *name);
   made.types = form.contains("types") ? form_types(form.get("types"), species, place) : species.types;
   made.base_stats = form.contains("base") ? form_base(form.get("base"), place) : species.base_stats;
   made.passives = form.contains("passives") ? form_passives(form.get("passives"), place) : species.passives;
   made.front = picture(form, "front", species.front, place);
   made.back = picture(form, "back", species.back, place);

   if (form.contains(kWhen))
   {
      made.rule = compile_form_rule(form, species, *name, place);
      made.triggers = at(found_.rules, *made.rule).triggers;
   }
   else if (form.contains(kOn))
   {
      refuse(place, ".on: only a form with `when` has triggers");
   }

   return made;
}

std::vector<int> GrowthCompiler::form_types(const json::Value& value, const SpeciesInfo& species,
                                            const std::string& place) const
{
   const json::Array* given = value.array();

   if (given == nullptr || given->empty() || static_cast<int>(given->size()) > battle_.chart.types_per_species)
   {
      refuse(place, ".types: 1 to ", battle_.chart.types_per_species, " types");
   }

   std::vector<int> types = mapped(*given, [&](const json::Value& type) { return types_.of(type, place + ".types"); });
   types.resize(std::max(types.size(), species.types.size()), kNone8);
   return types;
}

std::vector<int> GrowthCompiler::form_base(const json::Value& value, const std::string& place) const
{
   const json::Array* given = value.array();

   if (given == nullptr || given->size() != battle_.stats.size())
   {
      refuse(place, ".base: ", battle_.stats.size(), " base stats (", join(mapped(battle_.stats, &StatInfo::name), " "),
             ")");
   }

   return mapped(*given, [&](const json::Value& one) { return integer(one, 1, kU16Max, place + ".base"); });
}

std::vector<int> GrowthCompiler::form_passives(const json::Value& value, const std::string& place) const
{
   const json::Array* given = value.array();
   size_t slots = battle_.passive_slots.size();

   if (given == nullptr || given->size() > slots)
   {
      refuse(place, ".passives: up to ", slots, ", one per passive slot");
   }

   std::vector<int> found = mapped(*given, [&](const json::Value& one)
   {
      return one.is_null() ? kNone8 : passives_.of(one, place + ".passives");
   });
   found.resize(slots, kNone8);
   return found;
}

std::optional<TrainingInfo> GrowthCompiler::compile_training(const json::Value& value) const
{
   if (value.is_null())
   {
      return std::nullopt;
   }

   std::string place = battle_.structure_name + ": training";
   const json::Object& given = check_keys(value, kTrainingKeys, place);

   if (!battle_.layout.find(kTrainingRole))
   {
      refuse(place, ": training values live in the stat_training role, which the layout does not hold");
   }

   TrainingInfo found = {};
   int64_t top = std::min(battle_.layout.highest_value(kTrainingRole), kMaxTraining);
   found.stat_cap = integer(given.get("stat_cap", top), 0, top, place + ".stat_cap");
   int64_t usual = std::min<int64_t>(found.stat_cap * count_of(battle_.stats), kU16Max);
   found.total_cap = integer(given.get("total_cap", usual), 0, kU16Max, place + ".total_cap");
   OrderedMap<Formula> formulas = battle_.ruleset.named_formulas();
   const Formula& gain = gain_formula(formulas, given.get("gain"), place);
   found.gain = gain.name;
   int most = 0;
   found.yields = compile_yields(given.get("yields", json::Object()), place, most);
   check_gain(gain, {{0, most}, {0, found.stat_cap}, {0, found.total_cap}, {1, battle_.rules.level_max}});
   const json::Value& point = given.get("point");

   if (!point.is_null())
   {
      std::vector<std::string> points = battle_.ruleset.points.names();

      if (position(points, point) < 0)
      {
         refuse(place, ".point: names a point of ", battle_.ruleset_name, " (", listed(points, "none declared"),
                "), got ", quote(point));
      }

      found.point = *point.text();
   }

   return found;
}

const Formula& GrowthCompiler::gain_formula(const OrderedMap<Formula>& formulas, const json::Value& value,
                                            const std::string& place) const
{
   std::string arguments = join(gain_arguments(), ", ");
   const Formula* formula = value.text() != nullptr ? formulas.find(*value.text()) : nullptr;

   if (formula == nullptr)
   {
      refuse(place, ".gain: names a formula of ", battle_.ruleset_name, " with \"args\" (", arguments,
             "); its named formulas: ", listed(formulas.names()));
   }

   if (formula->inputs.size() != gain_arguments().size())
   {
      refuse(battle_.ruleset_name, ": ", *value.text(), " takes ", formula->inputs.size(),
             " args; the training gain takes (", arguments, ")");
   }

   return *formula;
}

std::vector<int> GrowthCompiler::compile_yields(const json::Value& value, const std::string& place, int& most) const
{
   if (value.object() == nullptr)
   {
      refuse(place, ".yields: {stat: species field}");
   }

   std::vector<std::string> stats = mapped(battle_.stats, &StatInfo::name);
   std::vector<std::string> fields = mapped(battle_.species_fields, &SpeciesField::name);
   std::vector<int> yields(stats.size(), kNone8);

   for (const auto& [stat, field] : *value.object())
   {
      int stat_index = index_of(stats, stat);
      int index = position(fields, field);

      if (stat_index < 0)
      {
         refuse(place, ".yields.", stat, ": not a stat (", join(stats, ", "), ")");
      }

      if (index < 0)
      {
         refuse(place, ".yields.", stat, ": ", quote(field), " is not a species field (",
                listed(fields, "none declared"), "; species_fields)");
      }

      yields[static_cast<size_t>(stat_index)] = index;
      most = std::max(most, at(battle_.species_fields, index).max());
   }

   return yields;
}

void GrowthCompiler::check_gain(const Formula& gain, const std::vector<Bounds>& need) const
{
   constexpr Bounds kGains = {-kMaxTraining, kMaxTraining};
   std::string place = message(battle_.ruleset_name, ": ", gain.name, " (training gain)");

   for (size_t i = 0; i < gain.inputs.size(); i++)
   {
      const Bounds& declared = gain.ranges.at(gain.inputs[i]);

      if (!declared.holds(need[i]))
      {
         refuse(place, ": input ", quote(gain.inputs[i]), " (", gain_arguments()[i], ") must cover ", need[i].text(),
                " (the engine passes values in that range); it declares ", declared.text());
      }
   }

   if (!kGains.holds(gain.range))
   {
      refuse(place, ": range must lie within ", kGains.text());
   }
}

} // namespace jasper::battles
