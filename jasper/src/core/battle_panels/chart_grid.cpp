/// @file
/// See chart_grid.h.
#include "battle_panels/chart_grid.h"

#include <algorithm>
#include <array>
#include <cstdlib>
#include <map>

#include "battle_panels/fields.h"
#include "battle_panels/row_part.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kNext = "(the next tier)";
constexpr const char* kBefore = "(the tier before)";
constexpr const char* kZero = "zero";
constexpr const char* kKo = "ko";

constexpr Rgb kZeroShade = {0xC0, 0xC0, 0xC0};
constexpr Rgb kKoShade = {0xF0, 0xA0, 0xF0};
constexpr size_t kShades = 3;   ///< By a tier's distance from the plain one.
constexpr std::array<Rgb, kShades> kAboveShades = {{{0xBF, 0xE8, 0xBF}, {0x8F, 0xD8, 0x8F}, {0x60, 0xC0, 0x60}}};
constexpr std::array<Rgb, kShades> kBelowShades = {{{0xF0, 0xD0, 0xC0}, {0xE8, 0xB0, 0xA0}, {0xD8, 0x90, 0x80}}};

} // namespace

ChartGrid::ChartGrid(BattlePanel& panel) : panel_(panel), brush_(kNext)
{
}

std::optional<Rgb> ChartGrid::shade_of(const TierRow& tier)
{
   if (std::optional<Rgb> own = tier.shade ? Rgb::parse(*tier.shade) : std::nullopt)
   {
      return own;
   }

   if (tier.kind == kZero || tier.kind == kKo)
   {
      return tier.kind == kZero ? kZeroShade : kKoShade;
   }

   std::optional<double> factor = tier.factor();

   if (!factor || *factor == 1)
   {
      return std::nullopt;
   }

   const std::array<Rgb, kShades>& shades = *factor > 1 ? kAboveShades : kBelowShades;
   int steps = std::clamp(std::abs(tier.exponent.value_or(1)), 1, count_of(shades));
   return shades.at(static_cast<size_t>(steps) - 1);
}

Node ChartGrid::node(const BattleProject& battle)
{
   std::vector<std::string> tiers = chart::tier_names(battle);
   brush_ = brush_ == kBefore || contains(tiers, brush_) ? brush_ : kNext;
   std::vector<std::string> brushes = {kNext, kBefore};
   append(brushes, tiers);
   return nodes::column({
      fields::row({fields::choice("A click sets", brushes, brush_, [this](const std::string& brush)
      {
         brush_ = brush;
         panel_.refresh();
      })}),
      grid(battle),
   }).with({.fills = true});
}

Node ChartGrid::grid(const BattleProject& battle) const
{
   std::vector<std::string> types = chart::type_names(battle);
   std::optional<std::string> usual = chart::default_tier(battle);
   std::map<std::string, std::optional<Rgb>> shades;

   for (const TierRow& tier : chart::tiers(battle))
   {
      if (tier.name)
      {
         shades.try_emplace(*tier.name, shade_of(tier));
      }
   }

   TableNode table = {};
   table.columns.push_back({});

   for (const std::string& type : types)
   {
      table.columns.push_back({.title = type});
   }

   for (const std::string& attacker : types)
   {
      Cells row = {{.text = attacker}};

      for (const std::string& defender : types)
      {
         std::string tier = fields::shown(chart::matchup(battle, attacker, defender));
         auto known = shades.find(tier);
         bool is_known = known != shades.end();
         row.push_back({
            .text = tier == usual ? "" : tier,
            .back = is_known ? known->second : std::nullopt,
            .tip = message(attacker, " attacking ", defender, ": ", tier, is_known ? "" : " (no such tier)"),
         });
      }

      table.rows.push_back(std::move(row));
   }

   table.press = [this, types](int row, int column)
   {
      if (column > 0)
      {
         click(at(types, row), at(types, column - 1));
      }
   };
   return Node{std::move(table)}.with({.key = "chart", .fills = true});
}

void ChartGrid::click(const std::string& attacker, const std::string& defender) const
{
   const BattleProject& battle = panel_.project();

   if (chart::tier_names(battle).empty())
   {
      return;
   }

   panel_.edit("Type chart", [&]
   {
      std::string tier = brush_ == kNext     ? chart::step_tier(battle, attacker, defender, 1)
                         : brush_ == kBefore ? chart::step_tier(battle, attacker, defender, -1)
                                             : brush_;
      chart::set_matchup(battle, attacker, defender, tier);
   });
}

} // namespace jasper::battle_edits::views
