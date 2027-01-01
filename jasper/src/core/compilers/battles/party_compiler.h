/// @file
/// Compiles the parties of rivals.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/name_index.h"

namespace jasper::battles
{

struct AiProfiles;
struct RecordLayout;
struct RulesInfo;

namespace party_compiler
{

inline constexpr int kMaxItems = 4;
inline constexpr int kMaxPresenters = 2;

/// What a party is made of.
struct Scope
{
   const std::vector<SpeciesInfo>& species;
   const NameIndex& moves;
   const NameIndex& items;
   const NameIndex& traits;
   const NameIndex& presenters;
   const RulesInfo& rules;
   const RecordLayout& layout;
   const std::vector<PassiveSlot>& slots;
   const AiProfiles& profiles;
};

std::vector<PartyInfo> compile(const json::Array& entries, const Scope& scope, const std::string& where,
                               const BattleTexts& texts);

} // namespace party_compiler

} // namespace jasper::battles
