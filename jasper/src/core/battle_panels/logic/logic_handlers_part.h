/// @file
/// The handlers of an owner of effect logic: when each runs, and what it may use up.
#pragma once

#include <functional>
#include <optional>
#include <string>

#include "battles/battle_project.h"
#include "json/value.h"
#include "panels/node.h"

namespace jasper::battle_edits::views
{

class EffectsPanel;

class LogicHandlersPart
{
public:
   explicit LogicHandlersPart(EffectsPanel& panel);

   /// Offers the hook of the chosen handler.
   void follow();

   Node node(const BattleProject& battle);

private:
   /// A moment a handler can run at: its key in the tree and its name.
   struct Moment
   {
      std::string member;
      std::string name;
      std::string text;   ///< What people should know of it.
   };

   Node handler_list();
   Node moments(const BattleProject& battle);
   Node budget(const BattleProject& battle) const;
   void add();
   void set_hook();
   void set_repeats(bool is_on);
   void remove();
   void move(int by);

   /// Changes the chosen handler.
   void change(const std::string& label, const std::function<void(json::Object& handler)>& change);

   EffectsPanel& panel_;
   std::optional<Moment> moment_;
   bool repeats_ = false;
};

} // namespace jasper::battle_edits::views
