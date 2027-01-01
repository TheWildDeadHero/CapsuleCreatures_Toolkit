/// @file
/// A source of effect logic as text, with the problems of all of them.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/logic/logic_source.h"
#include "panels/node.h"
#include "panels/panel.h"

namespace jasper::battle_edits::views
{

class EffectsPanel;

class LogicTextPart
{
public:
   explicit LogicTextPart(EffectsPanel& panel);

   /// Jumps to a line; 0 jumps nowhere.
   void go_to(int line);

   Node node(const BattleProject& battle, const std::vector<LogicProblem>& problems);

   /// @name What is typed
   /// The logic is checked when the typing stops, not after every key.
   ///@{
   bool has_typed() const;
   void take_typed();
   void forget();
   ///@}

private:
   struct Typed
   {
      std::string file;
      std::string text;
   };

   void type(const std::string& file, const std::string& text);

   EffectsPanel& panel_;
   std::optional<Typed> typed_;
   SingleWait waiting_;
   std::optional<CodeNode::Target> target_;
   int jumps_ = 0;
};

/// The colors of a text of effect logic.
std::vector<CodeNode::Span> logic_colors(const std::string& text);

/// The words that may stand where a text ends.
/// @param words  every word of the battle's logic
std::vector<std::string> logic_completions(const std::string& before, const std::vector<std::string>& words);

} // namespace jasper::battle_edits::views
