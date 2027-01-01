/// @file
/// See level_rules.h.
#include "battles/structure/level_rules.h"

#include "battles/entry_tools.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/rules_compiler.h"

namespace jasper::battle_edits::level_rules
{

namespace
{

constexpr const char* kRules = "rules";

int64_t rule(const BattleProject& project, const char* key, int64_t usual, int64_t lowest, int64_t highest)
{
   const json::Object* rules = project.data_of(kRules).child(kRules);
   int64_t value = rules != nullptr ? rules->integer(key, usual) : usual;
   return value >= lowest && value <= highest ? value : usual;
}

} // namespace

int64_t most(const BattleProject& project)
{
   namespace compiler = battles::rules_compiler;
   return rule(project, "level_max", compiler::kDefaultLevelMax, compiler::kMinLevelMax, compiler::kMaxLevelMax);
}

int64_t most_rank(const BattleProject& project)
{
   return rule(project, "rank_max", battles::rules_compiler::kDefaultRankMax, 0, battles::kU8Max);
}

void check(const BattleProject& project, int64_t level, const std::string& what)
{
   int64_t highest = most(project);

   if (level < 1 || level > highest)
   {
      deny(what, ": 1 to ", highest, " (rules.level_max), got ", level);
   }
}

} // namespace jasper::battle_edits::level_rules
