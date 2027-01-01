/// @file
/// The Flags & Tags panel: the bits moves and holders have.
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/structure/flags.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNote =
   "A move flag's place is its bit in MoveData::flags; moves tick them on Content > Moves and effect code tests them "
   "(move.has(contact)). A tag is a bit an owner gives its holder (records' tags, `tags [...]` in .ceffect). Type a "
   "name to rename it everywhere.";

class FlagsPanel : public BattlePanel
{
public:
   explicit FlagsPanel(BattlePage& page)
      : BattlePanel(page, "flags", "Flags & Tags"), flags_(*this, flags::kFlags), tags_(*this, flags::kTags)
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return fields::page({
         fields::note(kNote),
         list(battle, flags_, "Move flags", flags::kFlags),
         list(battle, tags_, "Tags", flags::kTags),
         nodes::row({fields::optional_choice("Weather suppressed by", flags::names(battle, flags::kTags),
                                             flags::suppress_tag(battle), [this](const std::optional<std::string>& name)
         {
            edit("Weather suppress tag", [&] { flags::set_suppress_tag(project(), name); });
         }).with({.tip = "While a battler holding this tag is on the field the weather does not act (a weather-calming "
                         "passive)"})}),
      });
   }

private:
   Node list(const BattleProject& battle, RowPart& part, const std::string& heading, const std::string& which)
   {
      std::vector<std::string> names = flags::names(battle, which);
      std::string noun = flags::noun(which);
      std::optional<std::map<std::string, int>> counts;
      std::string used;

      try
      {
         counts = flags::counts(battle, which);

         if (std::optional<int> now = part.picked(count_of(names)))
         {
            std::vector<std::string> users = flags::follow(battle, which, at(names, *now));
            used = message(at(names, *now), " is used by: ", users.empty() ? "nothing" : join(users, ", "));
         }
      }
      catch (const StudioError& error)
      {
         used = message("Uses unknown while a source does not parse (", error.what(), ")");
      }

      RowActions actions;
      actions.commit = [this, which, names, noun](int row, int, const std::string& text)
      {
         edit("Rename " + noun, [&] { flags::rename(project(), which, at(names, row), trimmed(text)); });
      };
      actions.add = [this, which, noun]
      {
         ask_name("Add " + noun, "", [this, which, noun](const std::string& name)
         {
            edit("Add " + noun, [&] { flags::add(project(), which, name); });
         }, "Name (a lower-case identifier)");
      };
      actions.remove = [this, which, names, noun](int row)
      {
         edit("Remove " + noun, [&] { flags::remove(project(), which, at(names, row)); });
      };
      actions.move = [this, which, names, noun](int row, int by)
      {
         edit("Move " + noun, [&] { flags::move(project(), which, at(names, row), by); });
      };

      Rows cells;

      for (const std::string& name : names)
      {
         std::string uses = !counts ? "?" : std::to_string(counts->contains(name) ? counts->at(name) : 0);
         cells.push_back({{std::to_string(cells.size())}, {name}, {uses}});
      }

      int most = flags::most(which);
      return fields::group(heading, {
         fields::note_or_error(message(names.size(), "/", most, " ", which), count_of(names) > most),
         part.node({{.title = "#"}, {.title = "Name", .is_text = true}, {.title = "Uses"}}, std::move(cells), actions),
         fields::note(used),
      });
   }

   RowPart flags_;
   RowPart tags_;
};

} // namespace

std::unique_ptr<BattlePanel> flags_panel(BattlePage& page)
{
   return std::make_unique<FlagsPanel>(page);
}

} // namespace jasper::battle_edits::views
