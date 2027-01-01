/// @file
/// The Unowned held items panel: how a battle draws what its wild creatures hold.
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battle_panels/fields.h"
#include "battle_panels/structure/structure_panels.h"
#include "battles/content/unowned_item_edits.h"
#include "compilers/battles/battle_info.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr int64_t kStart = 100;
constexpr const char* kSizeLabel = "Unowned item draw size";
constexpr const char* kNote =
   "When a battle starts, every battler of an unowned party that holds no item draws once against its species' unowned "
   "held items (Content > Species: Unowned items): the draw falls into an item's share, in the list's order, or into "
   "the share of no item. The draw's outcomes are by default the least common multiple of the chances; give a size "
   "when the game rolls a fixed number (100, 256) that every chance divides.";

class UnownedRollPanel : public BattlePanel
{
public:
   explicit UnownedRollPanel(BattlePage& page) : BattlePanel(page, "unowned_roll", "Unowned held items")
   {
   }

protected:
   Node build(BattleProject& battle) override
   {
      auto [out_of, empty] = unowned_item_edits::roll(battle);
      int64_t shown = out_of.value_or(unowned_item_edits::draw_size(battle).value_or(kStart));
      auto set = [this](std::optional<int64_t> size, const std::string& place, const std::string& label)
      {
         edit(label, [&] { unowned_item_edits::set_roll(project(), size, place); });
      };
      std::vector<Node> parts = {
         fields::note(kNote),
         fields::row({
            fields::optional_number("Draw size (out_of)", out_of,
                                    {.least = 1, .most = UINT16_MAX, .usual = std::to_string(shown)},
                                    [set, place = empty](const std::optional<int64_t>& size)
            {
               set(size, place, kSizeLabel);
            }),
            nodes::check("Default (the chances' least common multiple)", !out_of,
                         [set, place = empty, shown](bool is_usual)
            {
               set(is_usual ? std::nullopt : std::optional(shown), place, kSizeLabel);
            }),
         }),
         nodes::row({fields::choice("No item's share", battles::UnownedItems::empty_places(), empty,
                                    [set, size = out_of](const std::string& place)
         {
            set(size, place, "Unowned item draw empty share");
         })}),
         nodes::label("The draw:"),
      };

      for (const std::string& line : unowned_item_edits::draw_lines(battle))
      {
         parts.push_back(nodes::label(line, TextStyle::Mono));
      }

      return fields::page(parts);
   }
};

} // namespace

std::unique_ptr<BattlePanel> unowned_roll_panel(BattlePage& page)
{
   return std::make_unique<UnownedRollPanel>(page);
}

} // namespace jasper::battle_edits::views
