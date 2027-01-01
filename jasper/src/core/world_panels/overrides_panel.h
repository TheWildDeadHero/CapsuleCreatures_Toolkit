/// @file
/// The Override sets tab: named changes of a map's cells that scripts apply.
#pragma once

#include <functional>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "editing/override_tool.h"
#include "world_edits/override_edits.h"
#include "world_edits/world_scripts.h"
#include "world_panels/map_panel.h"

namespace jasper
{

class OverridesPanel : public MapPanel
{
public:
   /// @name Keys of its controls
   ///@{
   static constexpr const char* kSets = "override sets";
   static constexpr const char* kCells = "override cells";
   static constexpr const char* kPicture = "override picture";
   static constexpr const char* kLasting = "Lasts";
   static constexpr const char* kName = "Flag or variable";
   static constexpr const char* kLayer = "Paint on layer";
   static constexpr const char* kMetatile = "Paint metatile";
   static constexpr const char* kApplied = "Applied, as after 'override apply'";
   ///@}

   /// @param selection  shared with the map tool; it, the world and the scripts must outlive the panel
   OverridesPanel(World& world, WorldScripts& scripts, OverrideSelection& selection);

   Node view() override;

private:
   /// Chooses a set of the map shown where the chosen one is none of it.
   void settle_set(const json::Object& data);
   void choose(const std::string& set);

   Node list(const json::Object& data);
   Node form(const json::Object& data);
   Node lasting(const override_edits::Persistence& lasts);
   Node cell_table(const json::Object& data);
   Node preview();

   void add();
   void rename();
   void remove();
   void set_kind(const override_edits::Persistence& lasts, const std::string& kind);
   void set_lasting(const override_edits::Persistence& lasts);
   void tick(int row, bool is_on);

   /// The ticked cells with their layers; without any it says so. They are ticked no more.
   std::vector<std::pair<Cell, int>> take_ticked(const std::string& action);
   void take_out();
   void repaint();

   WorldScripts& scripts_;
   OverrideSelection& selection_;
   std::set<int> ticked_;
   bool is_applied_ = true;
};

} // namespace jasper
