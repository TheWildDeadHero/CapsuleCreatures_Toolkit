/// @file
/// See tiers_view.h.
#include "world_panels/bestiary/tiers_view.h"

#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "numbers.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/habitat_map.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;
namespace texts = bestiary_texts;
namespace words = bestiaries;

/// What a new tier is asked for.
struct NewTier
{
   std::string name;
   std::string least = "0";
};

} // namespace

TiersView::TiersView(BestiaryPanel& panel) : BestiaryTab(panel, "tiers", "Tiers")
{
}

Node TiersView::view(const Bestiary& bestiary)
{
   std::vector<const json::Object*> tiers = bestiary.tiers();
   std::vector<std::string> names = names_in(tiers);
   chosen_ = contains(names, chosen_) ? chosen_ : "";
   TableNode table = {};
   table.columns = {{"Tier", true}, {"From (least share of a table)", true}};
   table.selected = index_of(names, chosen_);
   table.select = choose_row(names, chosen_);
   table.commit = [this, names](int row, int column, const std::string& text)
   {
      if (row >= 0 && row < count_of(names))
      {
         edit(at(names, row), column, text);
      }
   };
   std::vector<Node> colors;

   for (const json::Object* tier : tiers)
   {
      std::string name = tier->text_or(words::kName, "");
      table.rows.push_back({{name}, {texts::format_share(tier->get(words::kMin))}});
      colors.push_back(nodes::swatch(tier_color(count_of(colors) / kHalves)));
      colors.push_back(nodes::label(name));
   }

   std::vector<Node> buttons = {
      nodes::button("Add tier...", [this] { add(); }).with({.tip = "A tier after the last (the rarest)"}),
      nodes::button("Remove", [this] { change_chosen("Remove tier", "tier", chosen_, edits::remove_tier); })
         .with({.key = "remove tier"}),
   };
   append(buttons, movers("tier", [this](int by)
   {
      change_chosen("Move tier", "tier", chosen_, [&](Bestiary& changed, const std::string& name)
      {
         edits::move_tier(changed, name, by);
      });
   }, "More common", "Rarer"));
   buttons.push_back(nodes::button("Clear", [this]
   {
      panel().change("Clear tiers", [](Bestiary& changed) { edits::clear_tiers(changed); });
   }).with({.tip = "No tiers: the records have none"}));

   return nodes::column({
      nodes::label("Spawn-rarity tiers, most common first. A species' share of a table is its weight over the table's "
                   "(its best over the conditions its entries need; the best of the area's tables by one method). "
                   "Shares: 20%, 1/5, 0.2 or 0."),
      Node{std::move(table)}.with({.key = "tiers", .fills = true}),
      nodes::row(std::move(colors)),
      nodes::row(std::move(buttons)),
      nodes::label(bestiary.function(words::kHabitat) == nullptr ? "The bestiary declares no habitat function."
                   : tiers.empty() ? "No tiers: the habitat's records carry none (Add tier...)." : "",
                   TextStyle::Muted).with({.key = "tiers note"}),
   }).with({.fills = true});
}

void TiersView::edit(const std::string& tier, int column, const std::string& text)
{
   bool is_name = column == 0;
   bool is_done = panel().change("Tier " + tier, [&](Bestiary& bestiary)
   {
      edits::set_tier(bestiary, tier, is_name ? edits::OptionalText(text) : std::nullopt,
                      is_name ? json::Value() : texts::parse_share(text));
   });

   if (is_done && is_name && chosen_ == tier)
   {
      chosen_ = trimmed(text);
      panel().refresh();
   }
}

void TiersView::add()
{
   auto asked = std::make_shared<NewTier>();
   auto form = std::make_shared<FormPanel>([asked](const FormPanel&)
   {
      return nodes::column({
         nodes::text("Tier name", asked->name, [asked](const std::string& text) { asked->name = trimmed(text); }),
         nodes::text("Least share of a table", asked->least, [asked](const std::string& text) { asked->least = text; })
            .with({.key = "least", .tip = "20%, 1/5, 0.2 or 0"}),
      });
   });
   panel().ask_form("Add tier", form, [this, asked]
   {
      panel().change("Add tier " + asked->name, [&](Bestiary& bestiary)
      {
         edits::add_tier(bestiary, asked->name, texts::parse_share(asked->least));
      });
   });
}

} // namespace jasper
