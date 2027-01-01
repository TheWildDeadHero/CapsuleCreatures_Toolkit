/// @file
/// The handlers of a ruleset's points: functions that change a number on its
/// way through a pipeline.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/logic_owner.h"
#include "compilers/battles/logic_sources.h"
#include "compilers/effects/effect_catalog.h"
#include "compilers/effects/effect_program.h"
#include "compilers/rulesets/ruleset.h"
#include "json/value.h"
#include "ordered_map.h"

namespace jasper::battles
{

/// A handler with the owner it is from.
struct PointEntry
{
   effects::PointFunction function;
   std::string owner_list;               ///< The list its owner is in.
   std::string owner;
};

class PointHandlers
{
public:
   static constexpr int kPointBase = 16;      ///< The points' numbers come after the hooks'.

   static const Keys& passive_keys();

   PointHandlers() = default;

   PointHandlers(const OrderedMap<RulePoint>& points, effects::Catalog catalog, const LogicSources& sources);

   /// Compiles the passives or items of a battle.
   std::vector<HolderInfo> compile_holders(const json::Array& given, const std::string& list,
                                           const std::string& where, const BattleTexts& texts);

   /// Gives owners the handlers their entries in the manifest have.
   template <typename Info>
   void compile_conditions(const json::Array& given, const std::string& list, std::vector<Info>& owners,
                           const std::string& where)
   {
      for (size_t i = 0; i < given.size() && i < owners.size(); i++)
      {
         const json::Object& entry = object_in(given[i]);
         int first = static_cast<int>(handlers.size());
         add_all(entry, list, text_in(entry, "name"),
                 message(where, ": ", list, "[", i, "] (", shown(entry.get("name")), ")"));
         give(owners[i], first);
      }
   }

   /// Gives owners the handlers their logic has.
   template <typename Info>
   void compile_sources(const std::string& list, std::vector<Info>& owners, const std::string& where)
   {
      for (Info& owner : owners)
      {
         int first = static_cast<int>(handlers.size());
         add_sources(list, owner.source_name, message(where, ": ", kind_of(list), " ", owner.source_name));
         give(owner, first);
      }
   }

   std::vector<HandlerRef> handlers;
   std::vector<PointEntry> entries;

private:
   static const std::string& kind_of(const std::string& list);

   void give(LogicOwner& owner, int first) const;
   void add_all(const json::Object& entry, const std::string& list, const std::string& name, const std::string& place);
   void add_sources(const std::string& list, const std::string& name, const std::string& place);
   void add_written(const json::Value& given, const std::string& list, const std::string& name,
                    const std::string& where);
   void add(const json::Object& node, const std::string& list, const std::string& name, const std::string& where);

   const OrderedMap<RulePoint>* points_ = nullptr;
   effects::Catalog catalog_;
   const LogicSources* sources_ = nullptr;
};

} // namespace jasper::battles
