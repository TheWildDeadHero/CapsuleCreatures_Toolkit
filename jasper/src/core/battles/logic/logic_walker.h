/// @file
/// Finds every name effect logic uses, and the list each is from.
#pragma once

#include <functional>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "battles/logic/node_path.h"
#include "compilers/effects/effect_actions.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/effects/effect_tree.h"
#include "json/value.h"
#include "ordered_map.h"

namespace jasper::battle_edits
{

/// The names of each list effect logic can use.
using NameLists = OrderedMap<std::vector<std::string>>;

/// A name some logic uses.
struct NameUse
{
   std::optional<std::string> list;   ///< The list it is from; nothing when that can't be told.
   std::string name;
   std::string where;                 ///< The place, for people.
   NodePath path;                     ///< Where the name stands in the owner's tree.
};

/// Changes the name of a use in a copy of its owner's tree.
void set_name(json::Object& owner, const NameUse& use, const std::string& name);

class LogicWalker
{
public:
   /// Says where a node is, for people; empty for one without a place.
   using Label = std::function<std::string(const json::Object& node)>;

   LogicWalker(const NameLists& lists, Label label);

   /// Every name an owner's tree uses; the first is the owner's own.
   std::vector<NameUse> uses_in(const json::Object& owner);

private:
   /// Adds a step to the path for as long as it lives.
   class Inside;

   void add(const std::optional<std::string>& list, const json::Object& holder, std::string_view key,
            const json::Object& at);

   /// Notes the names a body's own variables have.
   void declare(const json::Array* body);

   void expression(const json::Value& value, const json::Object& at, const std::string& wanted);
   void expression_in(const json::Object& holder, std::string_view key, const json::Object& at,
                      const std::string& wanted = {});
   void arguments(const json::Array& list, const json::Object& at, const std::string& wanted);
   void bare_name(const json::Object& node, const json::Object& at, const std::string& wanted);
   void reference(const json::Object& node, const json::Object& at);
   void block(const json::Object& holder, std::string_view key, const json::Object& at);
   void statement(const json::Object& node, const json::Object& at);
   void action(const json::Object& node, const effects::ActionSpec& action, const json::Object& at);

   bool holds(const std::string& list, const std::string& name) const;

   /// The node to name as the place: this one if it has a place, otherwise the one around it.
   const json::Object& placed(const json::Object& node, const json::Object& around) const;

   const NameLists& lists_;
   Label label_;
   std::set<std::string> locals_;
   std::vector<PathStep> path_;
   std::vector<NameUse> uses_;
};

} // namespace jasper::battle_edits
