/// @file
/// Checks growth curves, how moves are learned and how experience is shared.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/record_layout.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::battles
{

/// How moves are learned, as numbers of rules.
struct LearnInfo
{
   int on_full = 0;
   int default_moves = 0;
};

/// How experience is shared, as numbers of rules.
struct ExperienceInfo
{
   int share = 0;
   int receivers = 0;
   int outsider = 0;
};

namespace progress_compiler
{

/// The most experience a creature has: what its role holds.
inline constexpr int kMaxExperience = (1 << 24) - 1;

/// @name Names, by number
///@{
const std::vector<std::string>& learn_on_full();
const std::vector<std::string>& default_move_rules();
const std::vector<std::string>& exp_shares();
const std::vector<std::string>& exp_receivers();
const std::vector<std::string>& exp_outsiders();
///@}

/// The names of the growth curves; throws ManifestError, as all of these do.
std::vector<std::string> growth_names(const json::Value& value, const std::string& where);

/// The experience of each level, curve by curve.
std::vector<std::vector<int64_t>> compile_growth(const json::Object& growth, const Ruleset& ruleset, int level_max,
                                                 const std::string& where);

LearnInfo compile_learn(const json::Value& value, const std::string& where);
ExperienceInfo compile_experience(const json::Value& value, const RecordLayout& layout, const std::string& where);

} // namespace progress_compiler

} // namespace jasper::battles
