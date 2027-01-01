/// @file
/// Checks the conditions of creatures, sides and the field.
#pragma once

#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/condition_info.h"

namespace jasper::battles
{

class VolatileCompiler
{
public:
   /// @name Most entries
   ///@{
   static constexpr int kMaxVolatiles = 32;
   static constexpr int kMaxCounters = 8;
   static constexpr int kMaxWords = 4;
   static constexpr int kMaxBound = 4;
   static constexpr int kMaxSideConditions = 16;
   static constexpr int kMaxFieldConditions = 16;
   static constexpr int kMaxChainCap = 8;
   ///@}

   /// @name Flags
   ///@{
   static constexpr int kLastsATurn = 1;
   static constexpr int kPasses = 8;
   static constexpr int kShown = 16;
   static constexpr int kBound = 32;
   ///@}

   /// What ends a condition, with its flag.
   static const std::vector<std::pair<std::string, int>>& clears_on();

   /// The lengths without numbers, when turns count, and what a condition can be bound to.
   static const std::vector<std::string>& durations();
   static const std::vector<std::string>& counts();
   static const std::vector<std::string>& bound_to();

   /// @param messages  the battle's messages, by number
   VolatileCompiler(std::string where, const BattleTexts& texts, const std::vector<std::string>& move_flags,
                    const std::vector<std::string>& messages);

   /// Checks the conditions of creatures; throws ManifestError, as all of these do.
   std::vector<VolatileInfo> compile(const json::Value& value);

   std::vector<SideConditionInfo> compile_sides(const json::Value& value) const;
   std::vector<FieldConditionInfo> compile_fields(const json::Value& value) const;

private:
   VolatileInfo one(const json::Object& entry, const std::string& name, const std::string& place);
   std::optional<ChainInfo> chain_of(const json::Value& value, const std::string& place) const;
   int source_of(const json::Value& value, const std::string& place);
   OrderedMap<ConditionText> texts_of(const json::Object& entry, const std::string& place) const;
   json::Array list(const json::Value& value, const std::string& key, int most) const;

   template <typename Info>
   void check_names(const std::vector<Info>& found, const std::string& key) const;

   std::string where_;
   const BattleTexts& texts_;
   const std::vector<std::string>& move_flags_;
   const std::vector<std::string>& messages_;

   /// @name What is taken so far
   ///@{
   int counters_ = 0;
   int words_ = 0;
   int sources_ = 0;
   ///@}
};

} // namespace jasper::battles
