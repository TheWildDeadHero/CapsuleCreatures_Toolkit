/// @file
/// Compiles how a new creature's record is filled: by draws, constants and formulas.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/content_info.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/rules_compiler.h"
#include "compilers/battles/source_lines.h"
#include "compilers/rulesets/ruleset.h"
#include "json/value.h"
#include "ordered_map.h"

namespace jasper::battles
{

struct GenerationEntry
{
   std::string role;
   int id;
   int count;
   std::string kind = {};                  ///< How its value is found.
   int64_t value = 0;
   int64_t span = 0;
   int derived = 0;                        ///< The number of its formula.
   std::optional<Formula> formula = {};

   int kind_id() const;
};

/// A role a formula can read.
struct RecordInput
{
   int id;
   std::string role;
   int shift;
   int64_t mask;
   bool is_half;
};

namespace generation_compiler
{

inline constexpr const char* kDerived = "derived";
inline constexpr const char* kElement = "element";     ///< The element of a role that is computed.
inline constexpr int kMaxEntries = 32;

const std::vector<std::string>& kinds();

/// @return the roles the engine itself fills
const std::vector<std::string>& by_engine();

/// @return how a draw of 32 bits puts its halves together, with the kind each is
const std::vector<std::pair<std::string, std::string>>& wide_orders();

/// @return the roles whose last value can be named
const std::vector<std::string>& last_roles();

/// @return the ways a role that is not stored can be made
const std::vector<std::string>& unstored_ways();

OrderedMap<RecordInput> inputs_of(const RecordLayout& layout);

Constants constants_of(const Ruleset& ruleset, const RulesInfo& rules);

/// @param traits  how many traits there are
/// @param filled  the roles something else fills
std::vector<GenerationEntry> compile(const json::Value& value, const RecordLayout& layout, const Ruleset& ruleset,
                                     const RulesInfo& rules, int traits, const std::string& where,
                                     const std::vector<std::string>& filled, const std::vector<SpeciesField>& fields);

Lines write(const std::vector<GenerationEntry>& entries);

/// @param is_read_by_logic  whether logic reads a species field
Lines write_fields(const std::vector<SpeciesInfo>& species, const std::vector<SpeciesField>& fields,
                   const std::vector<GenerationEntry>& entries, bool is_read_by_logic);

Lines write_formulas(const std::vector<GenerationEntry>& entries, const RecordLayout& layout,
                     const std::vector<SpeciesField>& fields);

} // namespace generation_compiler

} // namespace jasper::battles
