/// @file
/// What species become: their transformations, forms and what beating them trains.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/follower.h"
#include "battles/previews/growth_values.h"

namespace jasper::battle_edits
{

struct TransformRow
{
   int index;
   std::string into;
   std::string when;
   std::optional<std::vector<std::string>> on;     ///< The triggers it says, if it does.
   std::vector<std::string> triggers;              ///< Those it can hold on.
   bool takes_item;
   std::optional<std::string> also;
};

struct FormRow
{
   int form;                                       ///< Its number; 0 for the species' own.
   std::string name;
   bool is_base;
   std::vector<std::string> overrides;             ///< What it changes of the species.
   std::optional<std::string> when;
   std::optional<std::vector<std::string>> on;
};

struct YieldRow
{
   std::string stat;
   std::string field;
   int64_t value;
   int64_t max;
   bool is_own;
};

/// A rule in a preview.
struct RuleRow
{
   std::string owner;
   std::string when;
   std::vector<std::string> on;
   bool listens;      ///< Whether it is asked on the trigger.
   bool holds;
};

namespace growth_edits
{

inline constexpr const char* kTransforms = "transforms";
inline constexpr const char* kForms = "forms";
inline constexpr const char* kInto = "into";
inline constexpr const char* kWhen = "when";
inline constexpr const char* kOn = "on";
inline constexpr const char* kTakesItem = "takes_item";
inline constexpr const char* kAlso = "also";

/// The parts of a species a form can have its own of.
const std::vector<std::string>& overrides();

/// @name Reading
///@{
std::vector<std::string> form_names(const BattleProject& project);
std::vector<TransformRow> transforms(const BattleProject& project, const std::string& species);
std::vector<FormRow> forms(const BattleProject& project, const std::string& species);

/// Throws DocumentError for a form that isn't there.
const json::Object& form(const BattleProject& project, const std::string& species, const std::string& name);
std::vector<YieldRow> yields(const BattleProject& project, const std::string& species);

/// What removing a form does to saved creatures, or nothing.
std::optional<std::string> removal_warning(const BattleProject& project, const std::string& species,
                                           const std::string& name);
std::vector<std::string> form_users(const BattleProject& project, const std::string& name);
///@}

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
struct NewTransform
{
   std::string into;
   std::string when;
   std::vector<std::string> on = {};
   bool takes_item = false;
   std::optional<std::string> also = {};
};

struct NewForm
{
   std::string name;
   std::string when = {};
   std::vector<std::string> on = {};
   json::Object overrides = {};
};

/// @param value  nothing for the field's usual value
void set_yield(const BattleProject& project, const std::string& species, const std::string& stat,
               std::optional<int64_t> value);
void add_transform(const BattleProject& project, const std::string& species, const NewTransform& wanted);
void remove_transform(const BattleProject& project, const std::string& species, int index);
void move_transform(const BattleProject& project, const std::string& species, int index, int by);

/// @param value  for kOn a list of triggers
void set_transform(const BattleProject& project, const std::string& species, int index, const std::string& field,
                   const json::Value& value);
void add_form(const BattleProject& project, const std::string& species, const NewForm& wanted);
void remove_form(const BattleProject& project, const std::string& species, const std::string& name);

/// @return how many places in the logic say the new name
int rename_form(const BattleProject& project, const std::string& species, const std::string& old,
                const std::string& name);
void set_form(const BattleProject& project, const std::string& species, const std::string& name,
              const std::string& field, const json::Value& value);
///@}

/// @name Previews
/// They throw DocumentError.
///@{
/// What happens to a creature, and every rule that was asked.
/// @param roles  the record's roles that differ from a new one's
std::pair<std::optional<GrowthChange>, std::vector<RuleRow>> preview(const BattleProject& project,
                                                                     const std::string& species,
                                                                     const json::Object& roles,
                                                                     const growth_values::Moment& moment);

/// The training after a foe is beaten.
std::vector<int64_t> trained(const BattleProject& project, const std::string& foe, int64_t level,
                             const std::optional<std::vector<int64_t>>& training = std::nullopt);
///@}

/// @name Names of other data, followed into the rules
///@{
void follow_species(const LiveData& data, Follower& follower);
void follow_item(const LiveData& data, Follower& follower);
///@}

} // namespace growth_edits
} // namespace jasper::battle_edits
