/// @file
/// Who leads the party when wild creatures appear, and the rules asked then.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/step_effects.h"

namespace jasper::battle_edits::encounter_rules
{

inline constexpr const char* kWhen = "when";
inline constexpr const char* kHookWhen = "hook_when";

/// A rule of the lead, or nothing when it isn't given.
std::optional<std::string> rule(const BattleProject& project, const std::string& key);
std::string describe(const BattleProject& project, const std::string& key);

/// Changes a rule; an empty text takes it away. Throws DocumentError when it doesn't compile.
void set_rule(const BattleProject& project, const std::string& key, const std::string& text);

/// The logic that runs for encounters, global rules first.
std::vector<HandlerUse> handlers(const BattleProject& project);

/// The encounters' pipelines, with whether the ruleset has its own.
std::vector<std::pair<std::string, bool>> pipelines_stated(const BattleProject& project);

/// @return the new rule's id
std::string add_global_rule(BattleProject& project, const std::string& name,
                            const std::string& label = "Add global rule");

/// The member of a party that leads, or nothing. Throws DocumentError when the battle doesn't compile.
/// @param is_for_hooks  whether the one whose logic runs is meant
std::optional<int> lead_preview(const BattleProject& project, const std::string& party, bool is_for_hooks);

} // namespace jasper::battle_edits::encounter_rules
