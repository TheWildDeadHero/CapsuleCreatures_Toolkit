/// @file
/// The ruleset's pipelines and calculation points: reading and changing them, and what they compile to.
///
/// The changes throw DocumentError. Call them inside an edit of the ruleset.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "compilers/rulesets/ruleset.h"

namespace jasper::battle_edits
{

/// A compiled step for a list.
struct StepRow
{
   int index;
   StepKind kind;
   std::string variable;
   std::string text;
   Bounds bounds;                      ///< The variable's range after the step.
   std::optional<Bounds> analysed;     ///< What its expression reaches.
   std::optional<Bounds> range;        ///< What it is held to.
   bool clamp_active;
};

namespace pipelines
{

/// @name Keys
///@{
inline constexpr const char* kKey = "pipelines";
inline constexpr const char* kPoints = "points";
inline constexpr const char* kLet = "let";
inline constexpr const char* kPoint = "point";
inline constexpr const char* kRoll = "roll";
inline constexpr const char* kExpression = "expr";
inline constexpr const char* kRange = "range";
inline constexpr const char* kOn = "on";
inline constexpr const char* kSpan = "span";
inline constexpr const char* kHolder = "holder";
inline constexpr const char* kSources = "sources";
///@}

/// What is special about the point "move_type".
inline constexpr const char* kMoveTypeNote =
   "reserved name: the engine runs this point on a move's type before each hit's chart and same-type checks "
   "(move.type then reads the hit's type); a value that names no type keeps the move's own. Its handlers are "
   "typically the move's own (source move).";

const std::vector<std::string>& step_kinds();

/// Everything a point's handlers can be from.
std::vector<std::string> point_sources();

std::vector<std::string> names();

/// Whether the ruleset leaves a pipeline to the engine.
bool is_engine_default(const Document& ruleset, const std::string& name);
std::string default_note(const std::string& name);

/// The steps of a pipeline, or the engine's own.
json::Array shown_steps(const Document& ruleset, const std::string& name);

/// Takes a pipeline's steps out, so the engine's own hold again.
void reset(Document& ruleset, const std::string& name);

/// @name Steps
///@{
std::string kind_of(const json::Object& step);
std::string text_of(const json::Object& step);
std::string text_of(const PipelineStep& step);

/// A step from what a form gives.
json::Object made(const std::string& kind, const std::string& variable, const std::optional<std::string>& text,
                  const json::Value& range = {});

/// @return its place
int add_step(Document& ruleset, const std::string& pipeline, const json::Object& step,
             std::optional<int> at = std::nullopt);
void remove_step(Document& ruleset, const std::string& pipeline, int index);
bool move_step(Document& ruleset, const std::string& pipeline, int index, int by);
void set_step(Document& ruleset, const std::string& pipeline, int index, const std::string& key,
              const json::Value& value);
///@}

/// @name Points
///@{
std::vector<std::string> point_names(const Document& ruleset);
const json::Object& point(const Document& ruleset, const std::string& name);

/// @param range  null for every value the engine takes
void add_point(Document& ruleset, const std::string& name, const std::string& holder = "user",
               const std::vector<std::string>& sources = {}, const json::Value& range = {});

/// The steps and owners that use a point.
std::vector<std::string> point_users(const BattleProject& project, const std::string& name);
void remove_point(const BattleProject& project, const std::string& name);
void set_holder(Document& ruleset, const std::string& name, const std::string& holder);
void set_sources(Document& ruleset, const std::string& name, const std::vector<std::string>& sources);
void set_range(Document& ruleset, const std::string& name, const json::Value& range);
void add_source(Document& ruleset, const std::string& name, const std::string& source);
void remove_source(Document& ruleset, const std::string& name, const std::string& source);
bool move_source(Document& ruleset, const std::string& name, const std::string& source, int by);
///@}

/// The ruleset compiled with a battle.
struct Bound
{
   std::optional<BoundRuleset> ruleset = {};
   bool is_own = false;                          ///< Whether it is bound to this battle, not to a usual one.
   std::optional<std::string> problem = {};
};

Bound bound(const BattleProject& project);

/// The compiled steps of a pipeline.
struct Report
{
   std::vector<StepRow> rows;
   std::optional<std::string> problem;
   bool is_own;
};

Report report(const BattleProject& project, const std::string& name);

} // namespace pipelines

} // namespace jasper::battle_edits
