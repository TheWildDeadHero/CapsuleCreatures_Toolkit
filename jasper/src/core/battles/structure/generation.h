/// @file
/// How a new creature's record is filled, what moves it starts with and who gets experience.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/expressions.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/generation_compiler.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/rules_compiler.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::battle_edits
{

/// An entry of the generation list as it is edited.
struct GenerationRow
{
   int index;
   std::optional<std::string> role;
   std::optional<std::string> way;
   json::Value low;                          ///< The ends of a random range.
   json::Value high;
   std::optional<std::string> order;
   bool is_wide;                             ///< Whether it takes two draws, which have an order.
   json::Value value;
   std::optional<std::string> expression;
   std::optional<json::Array> range;
   std::optional<std::string> kind;          ///< What the compiler makes of it.
   int elements;
   int draws;
   bool is_species;                          ///< Whether the species says what it can be.
   std::optional<int> first;                 ///< The number of its first draw, from 1.
   std::optional<std::string> problem;
};

/// What the compiler of the generation list needs to know.
struct GenerationScope
{
   struct Compiled
   {
      std::vector<battles::GenerationEntry> entries = {};
      std::optional<std::string> problem = {};
   };

   struct Fields
   {
      std::vector<battles::SpeciesField> fields = {};
      std::optional<std::string> problem = {};
   };

   struct Entry
   {
      std::optional<battles::GenerationEntry> entry = {};
      std::optional<std::string> problem = {};
   };

   std::optional<battles::RecordLayout> layout;
   Ruleset ruleset;
   battles::RulesInfo rules;
   int traits;
   std::vector<std::string> filled;
   std::vector<battles::SpeciesField> fields;

   static GenerationScope of(const BattleProject& project);
   static Fields fields_of(const BattleProject& project);

   /// Compiles a list. @param with  the layout to use instead of the battle's
   Compiled compile(const json::Value& list, const battles::RecordLayout* with = nullptr) const;

   /// Compiles one entry alone.
   Entry compile_entry(const json::Value& entry) const;
};

namespace generation
{

inline constexpr const char* kKey = "generation";
inline constexpr const char* kLearn = "learn";
inline constexpr const char* kExperience = "exp_policy";
inline constexpr const char* kRole = "role";
inline constexpr const char* kRandom = "random_range";
inline constexpr const char* kConstant = "constant";
inline constexpr const char* kDerived = battles::generation_compiler::kDerived;
inline constexpr const char* kRange = "range";
inline constexpr const char* kOrder = "order";
inline constexpr const char* kMax = "max";
inline constexpr const char* kLast = "last";

/// @name The settings of learning and experience
///@{
inline constexpr const char* kOnFull = "learn.on_full";
inline constexpr const char* kDefaultMoves = "learn.default_moves";
inline constexpr const char* kShare = "exp_policy.share";
inline constexpr const char* kReceivers = "exp_policy.receivers";
inline constexpr const char* kOutsider = "exp_policy.outsider";

/// Each with its words.
const std::vector<std::pair<std::string, std::vector<std::string>>>& choices();

/// A setting's word, and whether it is the engine's usual one.
std::pair<std::optional<std::string>, bool> choice(const BattleProject& project, const std::string& key);

/// @param value  nothing for the usual one
void set_choice(const BattleProject& project, const std::string& key, const std::optional<std::string>& value);
///@}

/// The ways an entry fills its role.
const std::vector<std::string>& ways();

/// What is wrong with kKey, kLearn or kExperience.
std::optional<std::string> problem_of(const BattleProject& project, const std::string& part);

/// Whether the engine's usual list is used.
bool is_default(const BattleProject& project);
const json::Array& entries(const BattleProject& project);
std::optional<std::string> way_of(const json::Value& entry);

/// The roles an entry can fill, and the names a derived one can use.
std::vector<std::string> role_choices(const BattleProject& project);
std::vector<std::string> derived_inputs(const BattleProject& project);
ExpressionNames derived_names(const BattleProject& project);
std::vector<GenerationRow> rows(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the list then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& role, const std::string& way = kRandom,
         std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, int index);
void move_to(const BattleProject& project, int index, int to);
void set_role(const BattleProject& project, int index, const std::string& role);
void set_way(const BattleProject& project, int index, const std::string& way);
void set_random(const BattleProject& project, int index, const std::string& low, const std::string& high);
void set_order(const BattleProject& project, int index, const std::optional<std::string>& order);
void set_constant(const BattleProject& project, int index, int64_t value);
void set_derived(const BattleProject& project, int index, const std::string& expression,
                 const std::optional<json::Array>& range = std::nullopt);
void reset(const BattleProject& project);
///@}

/// The values of a creature's fields, by the names a derived entry reads them as.
std::vector<std::pair<std::string, int64_t>> species_values(const BattleProject& project,
                                                            const std::optional<std::string>& species);

/// What a derived entry gives; throws DocumentError. @param element  the element of the role
int64_t preview(const BattleProject& project, int index, const std::map<std::string, int64_t>& values,
                int element = 0, const std::optional<std::string>& species = std::nullopt);

/// @name What follows a change of the roles and fields
///@{
/// The derived entries that read a role, for people.
std::vector<std::string> role_readers(const BattleProject& project, const std::string& role);

/// The places of the entries that fill a role.
std::vector<int> fillers(const BattleProject& project, const std::string& role);

/// @param layout  the layout from before the change
void rename_role(const BattleProject& project, const std::string& old, const std::string& name,
                 const std::optional<battles::RecordLayout>& layout);
void drop_role(const BattleProject& project, const std::string& role, bool is_custom);
std::vector<std::string> field_readers(const BattleProject& project, const std::string& name);

/// @return how many entries changed
int rename_field(const BattleProject& project, const std::string& old, const std::string& name);
///@}

} // namespace generation
} // namespace jasper::battle_edits
