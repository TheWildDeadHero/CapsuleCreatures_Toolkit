/// @file
/// The Types panel: the types, and the chart of what each does to the others.
#include <memory>
#include <string>

#include "battle_panels/chart_grid.h"
#include "battle_panels/content/content_panels.h"
#include "battle_panels/entry_panel.h"
#include "battle_panels/fields.h"
#include "battles/battle_kinds.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::views
{

namespace
{

class TypesPanel : public EntryPanel
{
public:
   explicit TypesPanel(BattlePage& page) : EntryPanel(page, "types", "Types", battle_kinds::kTypes), chart_(*this)
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      return nodes::split(false, {
         EntryPanel::build(battle),
         nodes::column({
            fields::note("Type chart: rows attack, columns defend; a cell shows its tier (blank: the default; tiers: "
                         "Structure > Tiers & Chart)."),
            chart_.node(battle),
         }).with({.fills = true}),
      }).with({.fills = true});
   }

   Node form(BattleProject&, const std::string&, const json::Object& entry) override
   {
      return nodes::number("Color index", entry.integer("color", 0), 0, battles::kU8Max,
                           [this](int64_t color) { set("color", color); });
   }

private:
   ChartGrid chart_;
};

} // namespace

std::unique_ptr<BattlePanel> types_panel(BattlePage& page)
{
   return std::make_unique<TypesPanel>(page);
}

} // namespace jasper::battle_edits::views
