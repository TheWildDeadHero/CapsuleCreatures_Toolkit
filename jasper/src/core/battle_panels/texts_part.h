/// @file
/// A table of texts by their slots, each a text of its own or one of the engine's messages.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/row_part.h"

namespace jasper::battle_edits::views
{

struct TextsActions
{
   /// Sets a slot: to a text, to an engine message, or to nothing, which takes it out.
   std::function<void(const std::string& slot, const std::optional<std::string>& text, bool is_message)> set;

   /// What is wrong with a text, or nothing.
   std::function<std::optional<std::string>(const std::string& text)> problem;
   std::vector<std::string> messages = {};   ///< The engine messages to choose from.
   bool is_fixed = false;                    ///< Whether the slots and their kinds stay as they are.
   std::vector<std::string> offers = {};     ///< Slots that can be added.
};

class TextsPart
{
public:
   using Slot = std::pair<std::string, json::Value>;

   /// @param panel  the panel it is in, which must outlive it
   TextsPart(BattlePanel& panel, const std::string& key);

   Node node(const std::vector<Slot>& texts, const TextsActions& actions);

private:
   void change(const Slot& slot, int column, const std::string& text, const TextsActions& actions) const;
   void add(const std::vector<Slot>& texts, const TextsActions& actions) const;

   BattlePanel& panel_;
   RowPart rows_;
};

} // namespace jasper::battle_edits::views
