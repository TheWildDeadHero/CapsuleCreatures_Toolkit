/// @file
/// See growth_edits.h.
#include "battles/content/growth_edits.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/guarded.h"
#include "battles/structure/level_rules.h"
#include "battles/structure/named_list.h"
#include "battles/structure/species_fields.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/when_scope.h"
#include "text.h"

namespace jasper::battle_edits::growth_edits
{

namespace
{

using battle_kinds::kSpecies;
using battles::GrowthCompiler;

constexpr const char* kTraining = "training";
constexpr const char* kYields = "yields";
constexpr const char* kBlocked = "blocked";
constexpr const char* kSection = "transformation";
constexpr const char* kFormRole = "form_role";

const std::vector<std::string>& all_triggers()
{
   return battles::WhenScope::triggers();
}

const json::Object& entry(const BattleProject& project, const std::string& species)
{
   return battle_entries::entry(project, kSpecies, species);
}

json::Object& edit_species(const BattleProject& project, const std::string& species)
{
   return battle_entries::edit_entry(project, kSpecies, species);
}

bool same(const std::string& a, const std::string& b)
{
   return lowered(a) == lowered(b);
}

bool is_own(const std::string& name)
{
   return same(name, GrowthCompiler::kBaseForm);
}

std::vector<std::string> triggers_of(int bits)
{
   std::vector<std::string> found;

   for (int i = 0; i < count_of(all_triggers()); i++)
   {
      if (((bits >> i) & 1) != 0)
      {
         found.push_back(at(all_triggers(), i));
      }
   }

   return found;
}

std::optional<std::vector<std::string>> stated_triggers(const json::Object& one)
{
   return one.array(kOn) != nullptr ? std::optional(one.texts(kOn)) : std::nullopt;
}

/// The place in the list, comments counted, of an entry.
int place_of_entry(const json::Object& species, const char* key, int index)
{
   const json::Array& list = *species.array(key);
   int number = 0;

   for (int i = 0; i < count_of(list); i++)
   {
      if (list[static_cast<size_t>(i)].object() != nullptr && number++ == index)
      {
         return i;
      }
   }

   return -1;
}

json::Object& edit_part(const BattleProject& project, const std::string& species, const char* key, int index)
{
   json::Object& one = edit_species(project, species);
   int place = place_of_entry(one, key, index);
   return *edit_object_at(*one.edit_array(key), place);
}

void remove_part(const BattleProject& project, const std::string& species, const char* key, int index)
{
   json::Object& one = edit_species(project, species);
   int place = place_of_entry(one, key, index);
   json::Array& list = *one.edit_array(key);
   list.remove_at(static_cast<size_t>(place));

   if (list.empty())
   {
      one.remove(key);
   }
}

void check_context(const std::vector<battles::ContextValue>& known, const json::Object& given)
{
   for (const auto& [name, value] : given)
   {
      auto one = std::ranges::find(known, name, &battles::ContextValue::name);

      if (one == known.end())
      {
         deny("no context value ", json::repr(name), " (Structure > Growth: ",
              battles::listed(mapped(known, &battles::ContextValue::name)), ")");
      }

      if (value.text() != nullptr && !contains(one->values, *value.text()))
      {
         deny(name, ": one of ", join(one->values, ", "), " (got ", json::repr(value), ")");
      }
   }
}

void check_species(const BattleProject& project, const json::Value& name, const std::string& what)
{
   if (name.text() == nullptr || !contains(project.names(kSpecies), *name.text()))
   {
      deny(what, ": a species of the battle (got ", json::repr(name), ")");
   }
}

void check_transform(const BattleProject& project, const std::string& species, int index)
{
   int count = count_of(entry(project, species).objects(kTransforms));

   if (index < 0 || index >= count)
   {
      deny(species, " has ", count, " rule(s): no rule ", index);
   }
}

int form_index(const BattleProject& project, const std::string& species, const std::string& name)
{
   std::vector<std::string> names = mapped(forms(project, species), [](const FormRow& row)
   {
      return lowered(row.name);
   });
   int at = index_of(names, lowered(name));

   if (at < 0)
   {
      deny(species, " has no form ", json::repr(name), " (forms: ", battles::listed(names), ")");
   }

   return at;
}

json::Value checked_triggers(const std::vector<std::string>& on)
{
   if (on.empty())
   {
      return {};
   }

   if (!without(on, all_triggers()).empty())
   {
      deny("on: triggers among ", join(all_triggers(), ", "), " (got ", json::repr(json::Array::of(on)), ")");
   }

   return json::Array::of(distinct(on));
}

std::vector<std::string> texts_of(const json::Value& value)
{
   return value.array() != nullptr ? value.array()->texts() : std::vector<std::string>();
}

/// A condition without its blanks, or null for an empty one.
json::Value condition_of(const json::Value& value)
{
   return value.text() != nullptr && is_filled(*value.text()) ? json::Value(trimmed(*value.text())) : json::Value();
}

using VisitRule = std::function<void(const std::string& label, json::Object& rule, int index)>;

void each_rule(const LiveData& data, const char* key, const VisitRule& visit)
{
   for (json::Object* species : data.objects(kSpecies))
   {
      std::string label = "species " + battles::shown(species->get(kName));
      int index = 0;

      for (json::Object* one : edit_objects(*species, key))
      {
         visit(label, *one, index++);
      }
   }
}

/// Finds an item's word in conditions, where it may stand after "item.", and writes another one there.
class ItemWord
{
public:
   explicit ItemWord(const Follower& follower)
      : old_(word_of(follower.old())), now_(word_of(follower.now()))
   {
   }

   /// @return the condition with the new word, or nothing when it doesn't name the item
   std::optional<std::string> in(const std::string& text) const
   {
      constexpr std::string_view kPrefix = "item.";
      std::string made;
      size_t done = 0;

      for (size_t i = 0; i < text.size(); i++)
      {
         if (i > 0 && (is_word(text[i - 1]) || text[i - 1] == '.'))
         {
            continue;
         }

         size_t start = text.compare(i, kPrefix.size(), kPrefix) == 0 ? i + kPrefix.size() : i;
         start = is_at(text, start) ? start : i;

         if (is_at(text, start))
         {
            made += text.substr(done, start - done) + now_;
            done = start + old_.size();
            i = done - 1;
         }
      }

      return done > 0 ? std::optional(made + text.substr(done)) : std::nullopt;
   }

private:
   static std::string word_of(const std::string& name)
   {
      return lowered(battles::ident(name));
   }

   static bool is_word(char c)
   {
      return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_';
   }

   bool is_at(const std::string& text, size_t at) const
   {
      size_t end = at + old_.size();
      return !old_.empty() && text.compare(at, old_.size(), old_) == 0 && (end == text.size() || !is_word(text[end]));
   }

   std::string old_;
   std::string now_;
};

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

const std::vector<std::string>& overrides()
{
   static const std::vector<std::string> kOverrides = {"types", "base", "passives", "front", "back"};
   return kOverrides;
}

std::vector<std::string> form_names(const BattleProject& project)
{
   const json::Array* species = project.battle().data().array(kSpecies);
   return GrowthCompiler::form_names(species != nullptr ? *species : json::Array());
}

std::vector<TransformRow> transforms(const BattleProject& project, const std::string& species)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;
   const battles::SpeciesGrowth* compiled = nullptr;

   if (battle)
   {
      int place = place_of_first(battle->growth_rules.species, [&](const auto& one) { return one.name == species; });
      compiled = place >= 0 ? &at(battle->growth_rules.species, place) : nullptr;
   }

   std::vector<TransformRow> found;

   for (const json::Object* one : entry(project, species).objects(kTransforms))
   {
      int i = count_of(found);
      int bits = compiled != nullptr && i < count_of(compiled->transforms) ? at(compiled->transforms, i).triggers : 0;
      found.push_back({i, battles::shown(one->get(kInto, "")), battles::shown(one->get(kWhen, "")),
                       stated_triggers(*one), triggers_of(bits), one->get(kTakesItem) == json::Value(true),
                       text_in(*one, kAlso)});
   }

   return found;
}

std::vector<FormRow> forms(const BattleProject& project, const std::string& species)
{
   std::vector<FormRow> rows;
   int number = 0;

   for (const json::Object* one : entry(project, species).objects(kForms))
   {
      std::string name = battles::shown(one->get(kName, ""));
      bool is_base = is_own(name);
      number += is_base ? 0 : 1;
      rows.push_back({is_base ? 0 : number, name, is_base,
                      kept(overrides(), [&](const std::string& key) { return one->contains(key); }),
                      text_in(*one, kWhen), stated_triggers(*one)});
   }

   return rows;
}

const json::Object& form(const BattleProject& project, const std::string& species, const std::string& name)
{
   return *at(entry(project, species).objects(kForms), form_index(project, species, name));
}

std::vector<YieldRow> yields(const BattleProject& project, const std::string& species)
{
   const json::Object* training = project.data_of(kTraining).child(kTraining);
   const json::Object* given = training != nullptr ? training->child(kYields) : nullptr;
   std::vector<FieldValue> values = species_fields::values_of(project, species);
   std::vector<YieldRow> found;

   for (const std::string& stat : given != nullptr ? given->keys() : std::vector<std::string>())
   {
      int place = place_of_first(values, [&](const FieldValue& one) { return given->get(stat).is(one.field.name); });

      if (place >= 0)
      {
         const FieldValue& one = at(values, place);
         found.push_back({stat, one.field.name, growth_values::number(one.value), one.field.max(), one.is_own});
      }
   }

   return found;
}

std::optional<std::string> removal_warning(const BattleProject& project, const std::string& species,
                                           const std::string& name)
{
   std::vector<std::string> numbered;

   for (const FormRow& row : forms(project, species))
   {
      if (!row.is_base)
      {
         numbered.push_back(row.name);
      }
   }

   int number = index_of(numbered, name) + 1;
   const json::Object* section = project.data_of(kSection).child(kSection);
   std::string role = section != nullptr ? section->text_or(kFormRole, "") : "";

   if (number == 0 || role.empty())
   {
      return std::nullopt;
   }

   std::vector<std::string> after;

   for (int i = number; i < count_of(numbered); i++)
   {
      after.push_back(message(json::repr(at(numbered, i)), " (", i + 1, " -> ", i, ")"));
   }

   return message("Saved ", species, " records keep their form number in the ", json::repr(role), " role: number ",
                  number, " (", json::repr(name), ") then names ",
                  after.empty() ? "no form" : json::repr(at(numbered, number)),
                  after.empty() ? "" : "; the forms after it move down: " + join(after, ", "));
}

std::vector<std::string> form_users(const BattleProject& project, const std::string& name)
{
   return logic_references::follow(project, {kForms}, name);
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set_yield(const BattleProject& project, const std::string& species, const std::string& stat,
               std::optional<int64_t> value)
{
   std::vector<YieldRow> rows = yields(project, species);
   auto row = std::ranges::find(rows, stat, &YieldRow::stat);

   if (row == rows.end())
   {
      deny("the training names no yield for ", json::repr(stat), " (Structure > Growth: training yields)");
   }

   species_fields::set_value(project, species, row->field, value ? json::Value(*value) : json::Value());
}

void add_transform(const BattleProject& project, const std::string& species, const NewTransform& wanted)
{
   const json::Object& one = entry(project, species);
   check_species(project, wanted.into, kInto);

   if (wanted.also)
   {
      check_species(project, *wanted.also, kAlso);
   }

   if (!is_filled(wanted.when))
   {
      deny("when: the rule's expression (e.g. level >= 16)");
   }

   if (count_of(one.objects(kTransforms)) >= GrowthCompiler::kMaxTransforms)
   {
      deny("at most ", GrowthCompiler::kMaxTransforms, " rules per species (the engine's limit)");
   }

   json::Object rule = {{kInto, wanted.into}, {kWhen, trimmed(wanted.when)}};
   put(rule, kOn, checked_triggers(wanted.on));
   put(rule, kTakesItem, wanted.takes_item ? json::Value(true) : json::Value());
   put(rule, kAlso, wanted.also);
   guarded(project, [&] { edit_species(project, species).array_or_new(kTransforms).add(rule); });
}

void remove_transform(const BattleProject& project, const std::string& species, int index)
{
   check_transform(project, species, index);
   guarded(project, [&] { remove_part(project, species, kTransforms, index); });
}

void move_transform(const BattleProject& project, const std::string& species, int index, int by)
{
   check_transform(project, species, index);
   guarded(project, [&]
   {
      json::Object& one = edit_species(project, species);
      int place = place_of_entry(one, kTransforms, index);
      move_entry(*one.edit_array(kTransforms), place, by);
   });
}

void set_transform(const BattleProject& project, const std::string& species, int index, const std::string& field,
                   const json::Value& value)
{
   check_transform(project, species, index);
   bool is_empty = value.is("") || value == json::Value(false);

   if (field == kInto || (field == kAlso && value.text() != nullptr && !is_empty))
   {
      check_species(project, value, field);
   }

   json::Value made = is_empty ? json::Value() : value;

   if (field == kWhen)
   {
      made = condition_of(value);

      if (made.is_null())
      {
         deny("when: the rule's expression");
      }
   }

   if (field == kOn)
   {
      made = checked_triggers(texts_of(value));
   }

   guarded(project, [&] { put(edit_part(project, species, kTransforms, index), field, made); });
}

void add_form(const BattleProject& project, const std::string& species, const NewForm& wanted)
{
   std::vector<std::string> names = mapped(forms(project, species), &FormRow::name);
   std::string name = trimmed(wanted.name);

   if (name.empty())
   {
      deny("a form's name is a word");
   }

   if (std::ranges::any_of(names, [&](const std::string& taken) { return same(taken, name); }))
   {
      deny(species, " already has a form ", json::repr(name));
   }

   auto others = std::ranges::count_if(names, [](const std::string& taken) { return !is_own(taken); });

   if (others >= GrowthCompiler::kMaxForms && !is_own(name))
   {
      deny("at most ", GrowthCompiler::kMaxForms, " forms per species (the engine's limit)");
   }

   json::Object made = {{kName, name}};

   for (const auto& [key, value] : wanted.overrides)
   {
      made.set(key, value);
   }

   put(made, kWhen, condition_of(wanted.when));
   put(made, kOn, checked_triggers(wanted.on));
   guarded(project, [&] { edit_species(project, species).array_or_new(kForms).add(made); });
}

void remove_form(const BattleProject& project, const std::string& species, const std::string& name)
{
   int index = form_index(project, species, name);
   guarded(project, [&] { remove_part(project, species, kForms, index); });
}

int rename_form(const BattleProject& project, const std::string& species, const std::string& old,
                const std::string& name)
{
   int index = form_index(project, species, old);
   std::string now = trimmed(name);

   if (is_own(old) || is_own(now))
   {
      deny(json::repr(GrowthCompiler::kBaseForm), " is the species' own form: it is not renamed");
   }

   const json::Object& one = entry(project, species);

   if (std::ranges::any_of(forms(project, species), [&](const FormRow& form) { return same(form.name, now); }))
   {
      deny(species, " already has a form ", json::repr(now));
   }

   std::vector<std::string> shared;

   for (const json::Object* other : project.battle().data().objects(kSpecies))
   {
      if (other != &one && contains(names(*other, kForms), old))
      {
         shared.push_back(battles::shown(other->get(kName)));
      }
   }

   std::vector<std::string> users = shared.empty() ? std::vector<std::string>() : form_users(project, old);

   if (!users.empty())
   {
      deny("other species (", join(shared, ", "), ") have a form ", json::repr(old),
           " too and the effect logic names it (", join(users, ", "),
           "): rename it in each species and the logic together, or give this species' form a name of its own in the "
           "logic first");
   }

   int count = 0;
   guarded(project, [&]
   {
      count = shared.empty() ? count_of(logic_references::follow(project, {kForms}, old, now, "Rename form")) : 0;
      edit_part(project, species, kForms, index).set(kName, now);
   });
   return count;
}

void set_form(const BattleProject& project, const std::string& species, const std::string& name,
              const std::string& field, const json::Value& value)
{
   int index = form_index(project, species, name);
   json::Value made = field == kOn     ? checked_triggers(texts_of(value))
                      : field == kWhen ? condition_of(value)
                                       : value;
   guarded(project, [&]
   {
      json::Object& one = edit_part(project, species, kForms, index);
      put(one, field, made);

      if (field == kWhen && made.is_null())
      {
         one.remove(kOn);   // A form without a rule has no moments.
      }
   });
}

// -- Previews ---------------------------------------------------------------------------------------------------------

std::pair<std::optional<GrowthChange>, std::vector<RuleRow>> preview(const BattleProject& project,
                                                                     const std::string& species,
                                                                     const json::Object& roles,
                                                                     const growth_values::Moment& moment)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compiled();
   const battles::GrowthInfo& growth = battle->growth_rules;
   asked::choice(moment.trigger, all_triggers(), "trigger");

   if (moment.item && !contains(battle->names[battle_kinds::kItems], *moment.item))
   {
      deny("no item ", json::repr(*moment.item));
   }

   auto own = std::ranges::find(growth.species, species, &battles::SpeciesGrowth::name);

   if (own == growth.species.end())
   {
      deny("no species ", json::repr(species));
   }

   check_context(growth.transformation.contexts, moment.context);
   json::Object record = {{"species", species}, {"level", 1}};

   for (const auto& [role, value] : roles)
   {
      record.set(role, value);
   }

   Values values = growth_values::of(*battle, record, moment);
   int bit = 1 << battles::position(all_triggers(), moment.trigger);
   std::vector<std::pair<int, int>> rules;   // A rule and the triggers it is asked on.

   if (growth.blocked)
   {
      rules.emplace_back(*growth.blocked, at(growth.rules, *growth.blocked).triggers);
   }

   for (const battles::TransformInfo& one : own->transforms)
   {
      rules.emplace_back(one.rule, one.triggers);
   }

   for (const battles::FormInfo& one : own->forms)
   {
      if (one.rule)
      {
         rules.emplace_back(*one.rule, one.triggers);
      }
   }

   if (own->base_rule)
   {
      rules.emplace_back(*own->base_rule, own->base_triggers);
   }

   return {growth_values::change_of(*battle, record, moment), mapped(rules, [&](const std::pair<int, int>& one)
   {
      const battles::GrowthRule& rule = at(growth.rules, one.first);
      return RuleRow{rule.owner, rule.expr, triggers_of(rule.triggers), (one.second & bit) != 0, rule.holds(values)};
   })};
}

std::vector<int64_t> trained(const BattleProject& project, const std::string& foe, int64_t level,
                             const std::optional<std::vector<int64_t>>& training)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compiled();

   if (!battle->growth_rules.training)
   {
      deny("the structure has no training (Structure > Growth)");
   }

   if (!contains(battle->species_names(), foe))
   {
      deny("no species ", json::repr(foe));
   }

   std::vector<int64_t> now = training ? *training : std::vector<int64_t>(battle->stats.size(), 0);

   if (now.size() != battle->stats.size())
   {
      deny("one training value per stat (", join(mapped(battle->stats, &battles::StatInfo::name), " "), ")");
   }

   level_rules::check(project, level);
   return growth_values::trained(*battle, now, foe, level);
}

// -- What follows -----------------------------------------------------------------------------------------------------

void follow_species(const LiveData& data, Follower& follower)
{
   each_rule(data, kTransforms, [&](const std::string& label, json::Object& rule, int i)
   {
      follower.follow(&rule, kInto, message(label, " transforms[", i, "].", kInto));
      follower.follow(&rule, kAlso, message(label, " transforms[", i, "].", kAlso));
   });
}

void follow_item(const LiveData& data, Follower& follower)
{
   ItemWord word(follower);
   auto fix = [&](json::Object* holder, const char* key, const std::string& label)
   {
      std::optional<std::string> text = holder != nullptr ? text_in(*holder, key) : std::nullopt;
      std::optional<std::string> made = text ? word.in(*text) : std::nullopt;

      if (made)
      {
         follower.found.push_back(label);

         if (follower.name())
         {
            holder->set(key, *made);
         }
      }
   };
   each_rule(data, kTransforms, [&](const std::string& label, json::Object& rule, int i)
   {
      fix(&rule, kWhen, message(label, " transforms[", i, "].when"));
   });
   each_rule(data, kForms, [&](const std::string& label, json::Object& one, int)
   {
      fix(&one, kWhen, message(label, " form ", battles::shown(one.get(kName)), " when"));
   });
   fix(data.child(kSection), kBlocked, "transformation.blocked");
}

} // namespace jasper::battle_edits::growth_edits
