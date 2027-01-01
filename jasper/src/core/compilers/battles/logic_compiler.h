/// @file
/// Compiles the battle logic of everything that has some: moves, passives, items and conditions.
#pragma once

#include <map>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/logic_owner.h"
#include "compilers/battles/logic_sources.h"
#include "compilers/effects/effect_bank.h"

namespace jasper::battles
{

struct BattleInfo;
struct ConditionInfo;
struct HolderInfo;
struct MoveInfo;

class LogicCompiler
{
public:
   static constexpr int kConditionText = 0x8000;    ///< The first number of a condition record's own text.

   /// The numbers of each condition's own texts, by kind and name.
   using OwnTexts = std::map<std::pair<std::string, std::string>, json::Object>;

   /// Names and codes, in the same order.
   using NamedTexts = std::pair<std::vector<std::string>, std::vector<Codes>>;

   static NamedTexts texts_of(const json::Object& manifest, const std::string& where, const BattleTexts& texts);

   /// @return a list of distinct names; throws ManifestError when it isn't one
   static std::vector<std::string> names_list(const json::Object& manifest, const std::string& key, int most,
                                              const std::string& where);

   /// @return every name the logic can use
   static effects::Catalog catalog_of(const BattleInfo& battle, const std::vector<std::string>& stages,
                                      const std::vector<std::string>& texts, const std::vector<std::string>& cues,
                                      const OwnTexts& own_texts);

   LogicCompiler(BattleInfo& battle, const LogicSources& sources, std::string where);

   /// Compiles all logic and tells each owner its number.
   effects::Bank compile(const effects::Catalog& catalog, const std::vector<HandlerRef>& handlers);

private:
   void check_owners() const;
   void add(json::Value node, LogicOwner* owner);
   void add_move(MoveInfo& move);
   void add_holder(const std::string& kind, HolderInfo& holder);
   void add_condition(const std::string& kind, LogicOwner& owner, const std::string& logic);
   json::Value node_of(const std::string& kind, const std::string& name) const;
   std::vector<std::vector<effects::Handler>> point_handlers(const std::vector<HandlerRef>& handlers);
   void check_pauses(const effects::Compiler& compiler) const;

   BattleInfo& battle_;
   const LogicSources& sources_;
   std::string where_;
   std::vector<json::Value> nodes_;
   std::vector<LogicOwner*> owners_;
};

} // namespace jasper::battles
