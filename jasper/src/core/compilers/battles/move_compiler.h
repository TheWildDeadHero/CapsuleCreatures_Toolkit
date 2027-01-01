/// @file
/// Compiles the moves of a battle.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/logic_sources.h"
#include "compilers/battles/name_index.h"
#include "compilers/battles/resource_compiler.h"
#include "compilers/battles/stat_compiler.h"
#include "json/value.h"

namespace jasper::battles::move_compiler
{

inline constexpr int kMaxPriority = 7;

/// @return what a move can be aimed at
const std::vector<std::string>& targets();

/// What the moves refer to.
struct Scope
{
   const NameIndex& types;
   const NameIndex& category_names;
   const std::vector<CategoryInfo>& categories;
   const std::vector<std::string>& flags;
   int64_t crit_max;                                         ///< The highest critical hit stage.
   const std::vector<ResourceInfo>& resources;
   const std::optional<std::vector<int>>& type_categories;   ///< Each type's category, when types decide it.
};

/// @param logic  the moves' logic
std::vector<MoveInfo> compile(const json::Array& entries, const Scope& scope, const ResourceCompiler& pools,
                              const LogicSources& logic, const std::string& where, const BattleTexts& texts);

} // namespace jasper::battles::move_compiler
