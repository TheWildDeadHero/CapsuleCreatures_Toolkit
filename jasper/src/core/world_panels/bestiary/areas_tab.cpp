/// @file
/// The Areas tab: groups of the world's maps, which habitats name.
#include "bestiaries/bestiary_edits.h"
#include "collections.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_panel.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

namespace edits = bestiary_edits;

class AreasTab : public BestiaryTab
{
public:
   explicit AreasTab(BestiaryPanel& panel) : BestiaryTab(panel, "areas", "Areas")
   {
   }

   Node view(const Bestiary& bestiary) override
   {
      std::vector<std::string> names = bestiary.area_names();
      chosen_ = kept_choice(chosen_, names);
      NamedEdits named = {
         .word = "area", .rename = edits::rename_area, .remove = edits::remove_area, .move = edits::move_area,
         .rename_tip = "Values and overrides follow", .remove_tip = "Overrides drop it",
      };
      return panes(nodes::column({
                      nodes::label("Areas (groups of the world's maps)"),
                      list("areas", mapped(names, [](const std::string& name) { return ListEntry{name, name}; }),
                           chosen_),
                      part_buttons(named, [this]
                      {
                         add_named("area", chosen_, [](Bestiary& changed, const std::string& name)
                         {
                            edits::add_area(changed, name);
                         });
                      }, "A new area without maps", chosen_),
                   }),
                   maps_view(bestiary));
   }

private:
   Node maps_view(const Bestiary& bestiary)
   {
      std::vector<std::string> ours = chosen_.empty() ? std::vector<std::string>() : maps_of(bestiary.area(chosen_));
      std::vector<std::string> unplaced = bestiary.unplaced_maps();
      std::vector<ListEntry> entries;

      for (const std::string& map : bestiary.map_names())
      {
         bool is_unplaced = contains(unplaced, map);
         std::vector<std::string> others = without(bestiary.areas_of_map(map), {chosen_});
         entries.push_back({
            .id = map, .text = map, .detail = is_unplaced ? "! encounter tables, in no area" : "",
            .style = is_unplaced ? TextStyle::Warning : TextStyle::Normal, .ticked = contains(ours, map),
            .tip = others.empty() ? "" : "also in " + join(others, ", "),
         });
      }

      ListNode maps = {.entries = std::move(entries), .selected = "", .select = [](const std::string&) {},
                       .activate = {}, .tick = [this](const std::string& map, bool is_on) { set_map(map, is_on); }};
      return nodes::column({
         nodes::label("The chosen area's maps"),
         Node{std::move(maps)}.with({.key = "area maps",
                                     .tip = "Tick the maps of the chosen area. A map marked with ! has encounter "
                                            "tables but is in no area: its species are left out of every habitat",
                                     .fills = true}),
         unplaced.empty() ? std::nullopt
                          : std::optional(nodes::label("Maps with encounter tables in no area: " +
                                                       join(unplaced, ", "), TextStyle::Warning)
                                             .with({.key = "unplaced"})),
      });
   }

   void set_map(const std::string& map, bool is_on)
   {
      bool is_done = change_chosen(message("Area ", chosen_, " maps"), "area", chosen_,
                                   [&](Bestiary& bestiary, const std::string& area)
      {
         edits::set_area_map(bestiary, area, map, is_on);
      });

      if (!is_done)
      {
         panel().refresh();
      }
   }

   std::string chosen_;
};

} // namespace

std::unique_ptr<BestiaryTab> bestiary_tabs::areas(BestiaryPanel& panel)
{
   return std::make_unique<AreasTab>(panel);
}

} // namespace jasper
