/// @file
/// What an expression of effect logic can read and call, to put into the chosen value.
#pragma once

#include <functional>
#include <optional>
#include <string>

#include "battles/logic/logic_walker.h"
#include "panels/node.h"

namespace jasper::battle_edits::views
{

class EffectsPanel;

class LogicReadPart
{
public:
   /// Takes a text, behind the value or in its place.
   using Insert = std::function<void(const std::string& text, bool replaces)>;

   explicit LogicReadPart(EffectsPanel& panel);

   /// @param target  asks which value the texts go into, if there are several
   Node node(const NameLists& names, const std::optional<Node>& target, const Insert& insert);

private:
   Node read_node(const NameLists& names, const Insert& insert);
   Node call_node(const Insert& insert);

   EffectsPanel& panel_;
   int subject_ = 0;
   int field_ = 0;
   std::string argument_;
   int function_ = 0;
   int count_ = 0;
};

} // namespace jasper::battle_edits::views
