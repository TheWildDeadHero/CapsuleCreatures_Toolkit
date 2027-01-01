/// @file
/// The Habitat tab: the areas an entry's species appears in, computed from the world's encounter tables, and what the
/// entry changes of it.
#include <set>

#include "bestiaries/bestiary_edits.h"
#include "bestiaries/bestiary_texts.h"
#include "bestiaries/bestiary_views.h"
#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"
#include "world_panels/bestiary/habitat_map.h"
#include "world_panels/bestiary/tiers_view.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;
namespace texts = bestiary_texts;
namespace views = bestiary_views;
namespace words = bestiaries;

constexpr const char* kAreaView = "areas";
constexpr const char* kMapView = "map";
constexpr const char* kTierView = "tiers";
constexpr const char* kLevelView = "levels";
constexpr int kOverrideColumn = 2;
constexpr const char* kNoChange = "-";
constexpr const char* kAdd = "add";
constexpr const char* kTakeOut = "take out";

std::string needs(const views::HabitatRow& row)
{
   return row.conditions.empty() ? "" : "; requires " + join(row.conditions, ", ");
}

std::string rarity(const views::HabitatRow& row)
{
   std::vector<std::string> parts;

   for (size_t i = 0; i < row.methods.size() && i < row.shares.size(); i++)
   {
      parts.push_back(message(row.methods[i], ": ", row.tiers.empty() ? "" : row.tiers[i] + " ",
                              texts::percent(row.shares[i])));
   }

   return join(parts, ", ");
}

std::string in_words(const views::HabitatRow& row)
{
   std::vector<std::string> how;

   for (size_t i = 0; i < row.methods.size(); i++)
   {
      how.push_back(row.methods[i] + (row.tiers.empty() ? "" : ": " + row.tiers[i]));
   }

   return message(row.area, " (", how.empty() ? "added" : join(how, ", "), needs(row), ")");
}

class HabitatTab : public BestiaryTab
{
public:
   explicit HabitatTab(BestiaryPanel& panel) : BestiaryTab(panel, "habitat", "Habitat"), tiers_(panel), map_(panel)
   {
   }

   void stop() override
   {
      map_.stop();
   }

   Node view(const Bestiary& bestiary) override
   {
      chosen_ = kept_choice(chosen_, bestiary.entry_keys());
      std::optional<views::HabitatView> habitat = chosen_.empty() ? std::nullopt : views::habitat(bestiary, chosen_);
      Node content = shown_ == kMapView     ? map_.view(bestiary, chosen_, habitat)
                     : shown_ == kTierView  ? tiers_.view(bestiary)
                     : shown_ == kLevelView ? by_level(bestiary)
                                            : areas(bestiary, habitat);
      return panes(nodes::column({nodes::label("Entries"), list("habitat entries", entry_list(bestiary), chosen_)}),
                   nodes::column({
                      nodes::tabs({{kAreaView, "Areas"}, {kMapView, "Map"}, {kTierView, "Tiers"},
                                   {kLevelView, "By level"}}, shown_, content.with({.key = shown_, .fills = true}),
                                  [this](const std::string& id)
                      {
                         map_.stop();
                         shown_ = id;
                         panel().refresh();
                      }).with({.key = "habitat views", .fills = true}),
                      note(bestiary, habitat.has_value()),
                   }));
   }

private:
   Node by_level(const Bestiary& bestiary)
   {
      std::vector<std::vector<std::string>> rows;

      if (!chosen_.empty())
      {
         for (const views::HabitatLevel& level : views::habitat_levels(bestiary, chosen_))
         {
            rows.push_back({level.kind, level.name, level.is_lived_in ? "yes" : "", join(level.areas, ", ")});
         }
      }

      return nodes::column({
         nodes::table({"Level", "Name", "Lives there", "Areas under it"}, rows)
            .with({.key = "habitat levels", .fills = true}),
         rows.empty() ? std::optional(nodes::label("The world has no worlds tree (World page > Regions), or the entry "
                                                   "has no habitat to roll up.", TextStyle::Muted)
                                         .with({.key = "levels note"}))
                      : std::nullopt,
      }).with({.fills = true});
   }

   std::optional<Node> note(const Bestiary& bestiary, bool is_computed) const
   {
      if (chosen_.empty() || is_computed)
      {
         return std::nullopt;
      }

      Node made = bestiary.function(words::kHabitat) == nullptr
                     ? nodes::label("The bestiary declares no habitat function (Add habitat function above the tabs).",
                                    TextStyle::Muted)
                     : nodes::label("Not computed: " + bestiary.compiled().error.value_or(""), TextStyle::Error);
      return made.with({.key = "note"});
   }

   Node areas(const Bestiary& bestiary, const std::optional<views::HabitatView>& habitat)
   {
      std::vector<std::string> names = habitat ? bestiary.area_names() : std::vector<std::string>();
      std::set<std::string> final_areas;
      TableNode table = {};
      table.columns = {{"Area"}, {"Computed from the tables"}, {"Override", false, {kNoChange, kAdd, kTakeOut}},
                       {"In the habitat"}, {"Rarity"}};
      table.commit = [this, names](int row, int column, const std::string& text)
      {
         if (column == kOverrideColumn && row >= 0 && row < count_of(names))
         {
            set_override(at(names, row), text);
         }
      };

      if (habitat)
      {
         for (const views::HabitatRow& row : habitat->areas)
         {
            final_areas.insert(row.area);
         }

         for (const std::string& area : names)
         {
            table.rows.push_back(row_of(area, *habitat, final_areas.contains(area)));
         }
      }

      return nodes::column({
         nodes::label("Areas: the methods and conditions the world's encounter tables give, the entry's override (add: "
                      "gifts, events, roaming; take out), the result and each method's spawn-rarity tier and share"),
         Node{std::move(table)}.with({.key = "habitat", .fills = true}),
         nodes::check("Hidden (the game shows the habitat as unknown)", habitat && habitat->is_hidden,
                      [this](bool is_on) { hide(is_on); }).with({.key = "hidden"}),
         habitat ? std::optional(nodes::label(result(bestiary, *habitat, final_areas)).with({.key = "result"}))
                 : std::nullopt,
      }).with({.fills = true});
   }

   static std::vector<TableNode::Cell> row_of(const std::string& area, const views::HabitatView& habitat, bool is_final)
   {
      auto found = std::ranges::find(habitat.computed, area, &views::HabitatRow::area);
      bool is_computed = found != habitat.computed.end();
      return {
         {area},
         {is_computed ? join(found->methods, ", ") + needs(*found) : ""},
         {contains(habitat.added, area) ? kAdd : contains(habitat.removed, area) ? kTakeOut : kNoChange},
         {is_final ? "yes" : ""},
         {is_computed ? rarity(*found) : ""},
      };
   }

   static std::string result(const Bestiary& bestiary, const views::HabitatView& habitat,
                             const std::set<std::string>& final_areas)
   {
      if (habitat.is_hidden)
      {
         return "Habitat: hidden";
      }

      std::vector<std::string> maps;

      for (const json::Object* area : bestiary.areas())
      {
         if (final_areas.contains(area->text_or(words::kName, "")))
         {
            append(maps, maps_of(*area));
         }
      }

      std::string text = "Habitat: " + words::listed(mapped(habitat.areas, in_words), "none");
      return maps.empty() ? text : message(text, "\nMaps: ", join(distinct(maps), ", "));
   }

   void set_override(const std::string& area, const std::string& change)
   {
      auto only_for = [&](const char* wanted)
      {
         return change == wanted ? std::vector<std::string>{area} : std::vector<std::string>();
      };
      change_chosen("Habitat override", "entry", chosen_, [&](Bestiary& bestiary, const std::string& key)
      {
         edits::change_habitat(bestiary, key, only_for(kAdd), only_for(kTakeOut), only_for(kNoChange));
      });
   }

   void hide(bool is_on)
   {
      bool is_done = change_chosen("Hidden habitat", "entry", chosen_, [&](Bestiary& bestiary, const std::string& key)
      {
         edits::change_habitat(bestiary, key, {}, {}, {}, is_on);
      });

      if (!is_done)
      {
         panel().refresh();
      }
   }

   TiersView tiers_;
   HabitatMap map_;
   std::string chosen_;
   std::string shown_ = kAreaView;
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::habitat(BestiaryPanel& panel)
{
   return std::make_unique<HabitatTab>(panel);
}

} // namespace jasper
