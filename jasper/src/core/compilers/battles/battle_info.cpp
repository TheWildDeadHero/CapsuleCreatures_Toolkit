/// @file
/// See battle_info.h.
#include "compilers/battles/battle_info.h"

#include <algorithm>

#include "collections.h"

namespace jasper::battles
{

std::vector<std::string> BattleInfo::species_names() const
{
   return mapped(species, &SpeciesInfo::name);
}

bool BattleInfo::has_handler(const std::string& point) const
{
   const RulePoint* found = ruleset.points.find(point);
   return found != nullptr &&
          std::ranges::find(points.handlers, PointHandlers::kPointBase + found->id, &HandlerRef::hook) !=
             points.handlers.end();
}

} // namespace jasper::battles
