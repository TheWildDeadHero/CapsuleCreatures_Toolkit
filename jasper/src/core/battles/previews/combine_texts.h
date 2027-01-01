/// @file
/// What a combination makes of its inputs, for people.
#pragma once

#include "battles/battle_project.h"
#include "battles/previews/combine_outcome.h"
#include "battles/previews/combine_values.h"

namespace jasper::battle_edits::combine_texts
{

/// What a method makes of its inputs, with what the result can take over; throws DocumentError.
CombineOutcome preview(const BattleProject& project, const std::string& name,
                       const std::vector<json::Object>& records, const combine_values::State& state = {});

/// An outcome in a line.
std::string text_of(const CombineOutcome& outcome, const std::vector<json::Object>& records);

/// What a text like "weather=rain, flag.STORM=1" says; throws DocumentError.
combine_values::State read_state(const std::string& text);

} // namespace jasper::battle_edits::combine_texts
