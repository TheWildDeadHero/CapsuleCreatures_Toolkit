/// @file
/// See party_compiler.h.
#include "compilers/battles/party_compiler.h"

#include "collections.h"
#include "compilers/battles/ai_profiles.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/rules_compiler.h"
#include "compilers/battles/species_compiler.h"

namespace jasper::battles::party_compiler
{

namespace
{

constexpr int kDefaultRank = 1;

const Keys kPartyKeys = {"name", "presenters", "reward", "rank", "escape", "ai", "members", "items"};
const Keys kMemberKeys = {"species", "level", "moves", "item", "passive", "genes", "trait"};

MemberInfo member(const json::Value& value, const Scope& scope, const std::string& place)
{
   const json::Object& entry = check_keys(value, kMemberKeys, place);
   json::Value moves = entry.get("moves", json::Array());
   int slots = scope.layout.move_slots;

   if (moves.array() == nullptr || count_of(*moves.array()) > slots)
   {
      refuse(place, ".moves: up to ", slots, " (the layout's move_slots)");
   }

   MemberInfo made = {};
   made.moves = mapped(*moves.array(), [&](const json::Value& name) { return scope.moves.of(name, place + ".moves"); });
   made.moves.resize(layout_compiler::kMaxMoveSlots, kNone16);
   made.species = position(mapped(scope.species, &SpeciesInfo::name), entry.get("species"));

   if (made.species < 0)
   {
      refuse(place, ": unknown species ", quote(entry.get("species")));
   }

   const json::Value& item = entry.get("item");
   const json::Value& trait = entry.get("trait");
   made.item = item.is_truthy() ? scope.items.of(item, place + ".item") : kNone16;
   made.level = integer(entry.get("level"), 1, scope.rules.level_max, place + ".level");
   made.passive = species_compiler::slot_of(entry.get("passive", 0), scope.slots, place + ".passive");
   made.genes = integer(entry.get("genes", 0), 0, scope.layout.highest_value("stat_genes"), place + ".genes");
   made.trait = trait.is_truthy() ? scope.traits.of(trait, place + ".trait") : 0;
   return made;
}

PartyInfo party(const json::Value& value, const Scope& scope, const std::string& place, const BattleTexts& texts)
{
   const json::Object& entry = check_keys(value, kPartyKeys, place);
   PartyInfo made = {};

   for (const json::Value& one : list_of(entry, "members"))
   {
      made.members.push_back(member(one, scope, message(place, ".members[", made.members.size(), "]")));
   }

   if (count_of(made.members) > scope.layout.party_size)
   {
      refuse(place, ".members: at most ", scope.layout.party_size, " creatures (the layout's party_size)");
   }

   made.profile = scope.profiles.of_party(entry.get("ai"), place);
   json::Value presenters = entry.get("presenters", json::Array());

   if (presenters.array() == nullptr || count_of(*presenters.array()) > kMaxPresenters)
   {
      refuse(place, ".presenters: at most ", kMaxPresenters, " presenter names");
   }

   if (presenters.array()->size() == kPair && (*presenters.array())[0] == (*presenters.array())[1])
   {
      refuse(place, ".presenters: a presenter is listed twice");
   }

   made.presenters = mapped(*presenters.array(), [&](const json::Value& name)
   {
      return scope.presenters.of(name, place + ".presenters");
   });
   made.presenters.resize(kMaxPresenters, kNone8);
   made.flags = flag(entry, "escape", true, place) ? 0 : PartyInfo::kNoEscape;
   json::Value items = entry.get("items", json::Array());

   if (items.array() == nullptr || count_of(*items.array()) > kMaxItems)
   {
      refuse(place, ".items: at most ", kMaxItems, " item names");
   }

   made.item_names = *items.array();
   made.items =
      mapped(made.item_names, [&](const json::Value& name) { return scope.items.of(name, place + ".items"); });
   made.items.resize(kMaxItems, 0);
   made.name = texts.text(entry.get("name"), place + ".name");
   made.reward = integer(entry.get("reward", 0), 0, kU16Max, place + ".reward");
   made.rank = integer(entry.get("rank", kDefaultRank), 0, scope.rules.rank_max, place + ".rank");
   return made;
}

} // namespace

std::vector<PartyInfo> compile(const json::Array& entries, const Scope& scope, const std::string& where,
                               const BattleTexts& texts)
{
   std::vector<PartyInfo> found;

   for (const json::Value& entry : entries)
   {
      found.push_back(party(entry, scope, message(where, ": parties[", found.size(), "] (",
                                                  shown(value_in(entry, "name")), ")"), texts));
   }

   return found;
}

} // namespace jasper::battles::party_compiler
