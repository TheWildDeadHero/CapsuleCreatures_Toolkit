/// @file
/// A value of the battle as the text of its file, for what has no controls of its own.
#pragma once

#include <functional>
#include <optional>
#include <string>

#include "battle_panels/battle_panel.h"

namespace jasper::battle_edits::views
{

class JsonPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   explicit JsonPart(BattlePanel& panel);

   /// @param what  tells the value from others; what was typed about another goes
   /// @param set   takes the changed value once it is applied
   Node node(const std::string& what, const json::Value& value, const std::function<void(const json::Value&)>& set);

private:
   BattlePanel& panel_;
   std::string what_;
   std::string file_text_;             ///< The value as the file has it.
   std::string typed_;
   std::optional<std::string> problem_;
};

} // namespace jasper::battle_edits::views
