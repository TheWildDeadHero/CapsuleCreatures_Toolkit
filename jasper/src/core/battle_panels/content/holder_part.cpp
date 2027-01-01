/// @file
/// See holder_part.h.
#include "battle_panels/content/holder_part.h"

#include "battle_panels/entry_panel.h"
#include "battle_panels/fields.h"
#include "battles/battle_kinds.h"
#include "battles/battle_references.h"
#include "battles/content/point_handlers.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

std::string users_of(const BattleProject& battle, const std::string& list, const std::string& name)
{
   try
   {
      std::vector<std::string> users = battle_references::follow(battle, list, name);
      return users.empty() ? "nothing" : join(users, ", ");
   }
   catch (const StudioError&)
   {
      return "nothing";
   }
}

} // namespace

HolderPart::HolderPart(BattlePanel& panel, const std::string& list)
   : panel_(panel), list_(list), handlers_(panel, list),
     entries_(panel, battle_kinds::singular(list), entry_actions(list))
{
}

EntryPart& HolderPart::entries()
{
   return entries_;
}

Node HolderPart::form(const BattleProject& battle, const std::string& name)
{
   return nodes::column({
      nodes::check("Announced (the battle shows it when its logic says announce;)",
                   point_handlers::is_announced(battle, {list_, name}), [this, name](bool is_on)
      {
         panel_.edit("Announce", [&] { point_handlers::set_announced(panel_.project(), {list_, name}, is_on); });
      }),
      handlers_.node(battle, name),
      fields::note("Named by: " + users_of(battle, list_, name)),
      nodes::row({nodes::button("Logic", [this, name]
      {
         panel_.page().open_logic(message(battle_kinds::singular(list_), ":", name));
      }).with({.tip = "Show its .ceffect logic on Logic > Effects"})}),
   });
}

} // namespace jasper::battle_edits::views
