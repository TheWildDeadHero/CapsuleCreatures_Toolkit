/// @file
/// The Held items tab: what a creature of an entry's species holds when it is met without an owner.
#include "bestiaries/bestiary_views.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

namespace views = bestiary_views;

class HeldItemsTab : public BestiaryTab
{
public:
   explicit HeldItemsTab(BestiaryPanel& panel) : BestiaryTab(panel, "held_items", "Held items")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      chosen_ = kept_choice(chosen_, bestiary.entry_keys());
      std::optional<std::vector<bestiaries::EntryItem>> items =
         chosen_.empty() ? std::nullopt : views::held_items(bestiary, chosen_);
      std::vector<std::vector<std::string>> rows;

      if (items)
      {
         for (const bestiaries::EntryItem& item : *items)
         {
            rows.push_back({item.item, item.chance.percent_text(),
                            message(item.share, " of ", views::held_item_outcomes(bestiary))});
         }
      }

      return panes(nodes::column({nodes::label("Entries"), list("held entries", entry_list(bestiary), chosen_)}),
                   nodes::column({
                      nodes::label("Unowned held items: what a creature of the entry's species holds when met without "
                                   "an owner (the battle data's species, Held items (unowned))"),
                      nodes::table({"Item", "Chance", "Share of the draw"}, rows)
                         .with({.key = "held items", .fills = true}),
                      chosen_.empty() || !rows.empty() ? std::nullopt
                                                       : std::optional(note(bestiary, items.has_value())),
                   }));
   }

private:
   static Node note(const Bestiary& bestiary, bool is_computed)
   {
      const std::optional<std::string>& error = bestiary.compiled().error;
      std::string text =
         bestiary.function(bestiaries::kHeldItems) == nullptr
            ? "The bestiary declares no held items function (Add held items function above the tabs)."
         : !is_computed && error ? "Not computed: " + *error
                                 : "The entry's species lists no unowned held items (or it has no species).";
      return nodes::label(text, TextStyle::Muted).with({.key = "held note"});
   }

   std::string chosen_;
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::held_items(BestiaryPanel& panel)
{
   return std::make_unique<HeldItemsTab>(panel);
}

} // namespace jasper
