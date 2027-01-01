/// @file
/// See battle_kinds.h.
#include "battles/battle_kinds.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "collections.h"

namespace jasper::battle_edits::battle_kinds
{

namespace
{

constexpr const char* kNewEntries = R"({
   "types": {"color": 0},
   "categories": {},
   "moves": {"type": null, "category": null, "power": 50},
   "species": {"types": [null], "base": null, "passives": [], "growth": null, "exp_yield": 50, "learnset": []},
   "parties": {"presenters": [], "reward": 0, "members": []},
   "presenters": {"intro": "{party} challenges you!"},
   "passives": {},
   "items": {},
   "statuses": {"texts": {"inflicted": "{user} was afflicted!", "cured": "{user} recovered.",
                          "already": "{user} is already afflicted!"}},
   "weathers": {"turns": 5, "texts": {"started": "The weather changed!", "continues": "The weather continues.",
                                      "ended": "The weather cleared."}},
   "traits": {},
   "formats": {"sides": [[0], [1]], "range": "all", "layout": [[64, 92], [176, 52]]}
})";

} // namespace

const std::vector<Kind>& all()
{
   static const std::vector<Kind> kKinds = {
      {kTypes, "type", true},       {kCategories, "category", true}, {kMoves, "move", true},
      {kSpecies, "species", true},  {kParties, "party", false},      {kPresenters, "presenter", false},
      {kPassives, "passive", true}, {kItems, "item", true},          {kStatuses, "status", true},
      {kWeathers, "weather", true}, {kTraits, "trait", false},       {kFormats, "format", false},
   };
   return kKinds;
}

const Kind& of(const std::string& kind)
{
   auto found = std::ranges::find(all(), kind, &Kind::key);

   if (found == all().end())
   {
      deny("unknown kind ", json::repr(kind), " (kinds: ", names_joined(all(), &Kind::key), ")");
   }

   return *found;
}

std::string singular(const std::string& kind)
{
   auto found = std::ranges::find(all(), kind, &Kind::key);
   return found != all().end() ? found->singular : kind;
}

json::Object new_entry(const std::string& kind)
{
   static const json::Value kEntries = json::parse(kNewEntries);
   const json::Object* entry = kEntries.object()->child(kind);
   return entry != nullptr ? *entry : json::Object();
}

} // namespace jasper::battle_edits::battle_kinds
