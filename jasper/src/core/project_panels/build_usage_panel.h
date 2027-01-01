/// @file
/// The Build usage tab: what the last build uses of the engine, and what the next one leaves out.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "project/build_usage.h"
#include "project_panels/build_folder_panel.h"

namespace jasper
{

class BuildUsagePanel : public BuildFolderPanel
{
public:
   /// @name Keys of its tables
   ///@{
   static constexpr const char* kModules = "modules";
   static constexpr const char* kOperations = "operations";
   static constexpr const char* kEffects = "effects";
   ///@}

   /// @name Keys of the choices of effect items
   ///@{
   static constexpr const char* kEffectName = "effect name";
   static constexpr const char* kEffectKind = "effect kind";
   static constexpr const char* kEffectState = "effect state";
   static constexpr const char* kEffectOrder = "effect order";
   ///@}

   using BuildFolderPanel::BuildFolderPanel;

   Node view() override;

protected:
   void read() override;

private:
   std::vector<Node> notes() const;
   Node module_table();
   Node operation_table();
   Node effect_list();
   Node effect_table(const std::vector<size_t>& shown);

   /// The places of the effect items the filter keeps, in the order chosen.
   std::vector<size_t> shown_effects() const;

   /// What reads a choice and shows the list again.
   std::function<void(int)> chooses(int& choice);

   /// Counts everything again, with the manifest's choices.
   void fill();
   void take_suggestion();
   void clear();
   void save();

   std::optional<BuildUsage> usage_;
   std::optional<json::Object> manifest_;

   /// Why something could not be read, or empty.
   std::string problem_;

   // What the tables show; is_excluded follows the check boxes.
   std::vector<ModuleUsage> modules_;
   std::vector<ItemUsage> operations_;
   std::vector<ItemUsage> effects_;

   /// Which effect items are shown: a part of their name, and the places of the other choices.
   std::string effect_name_;
   int effect_kind_ = 0;
   int effect_state_ = 0;
   int effect_order_ = 0;
};

} // namespace jasper
