/// @file
/// The effect logic of a battle: what its .ceffect files hold, by owner.
#pragma once

#include <map>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/battle_source.h"
#include "compilers/effects/effect_tree.h"
#include "json/value.h"

namespace jasper::battles
{

class LogicSources
{
public:
   using OwnerKey = std::pair<std::string, std::string>;   ///< Its kind and name.

   /// @return the list of the manifest each kind of owner is in, in order
   static const std::vector<std::pair<std::string, std::string>>& kinds();

   /// @return the list a kind of owner is in
   static const std::string& list_of_kind(const std::string& kind);

   /// @return the hooks a battle runs for its global owners
   static const std::vector<std::string>& global_hooks();

   /// @param paths   the manifest's list of files
   /// @param folder  the folder they are relative to
   static LogicSources load(const json::Value& paths, const std::filesystem::path& folder, const std::string& where,
                            BattleSource& source);

   /// @return the owner's logic without its point handlers, or null
   const json::Object* find(const std::string& kind, const std::string& name) const;

   /// @return the same as a value, which shares its nodes; null when there is none
   json::Value value_of(const std::string& kind, const std::string& name) const;

   /// @return the owner's point handlers
   std::vector<json::Value> points_of(const std::string& kind, const std::string& name) const;

   /// @return the owners in the order of the files
   const std::vector<OwnerKey>& owners() const;

   const effects::Positions& positions() const;
   const effects::NodeFiles& files() const;

private:
   void read(const std::string& text, const std::string& name, const std::string& where);
   void split(const json::Value& owner);

   std::vector<json::Value> trees_;      ///< What was read: the places are found by these nodes.
   std::vector<json::Value> given_;      ///< The owners as they were read.
   std::vector<OwnerKey> owners_;
   std::map<OwnerKey, json::Value> logic_;
   std::map<OwnerKey, std::vector<json::Value>> points_;
   effects::Positions positions_;
   effects::NodeFiles files_;
};

} // namespace jasper::battles
