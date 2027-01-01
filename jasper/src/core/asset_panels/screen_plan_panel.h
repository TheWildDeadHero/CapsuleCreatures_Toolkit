/// @file
/// Plans a screen: its layers, palettes, windows and sprites, how it fades and leaves; shown as the GBA would and
/// exported as a C++ header.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "assets/screens/plans/plan_assets.h"
#include "assets/screens/plans/plan_edits.h"
#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/screen_plan.h"

namespace jasper
{

class ScreenPlanPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kItems = "items";
   static constexpr const char* kTransitions = "transitions";
   static constexpr const char* kFade = "fade";
   static constexpr const char* kFadeState = "fade state";
   static constexpr const char* kPicture = "picture";
   ///@}

   /// @name The tabs below the picture
   ///@{
   static constexpr const char* kProblems = "problems";
   static constexpr const char* kMemory = "memory";
   static constexpr const char* kTiming = "timing";
   ///@}

   explicit ScreenPlanPanel(AssetSession& session);

   Node view() override;
   void documents_changed() override;
   Document* own_document() override;
   void stop() override;

private:
   /// The chosen item, or null.
   const json::Object* item() const;

   /// The manifest the plan names, or null when it cannot be read.
   const Document* assets() const;
   void find_assets();

   void show_plan(const std::filesystem::path& path);
   bool change(const std::string& label, const std::function<void(PlanEdits& edits)>& edits) const;
   void choose(const std::string& id);

   Node file_row();
   Node items_view();
   ListEntry section_entry(const std::string& section) const;
   Node item_buttons();
   Node transitions() const;
   Node exit_view() const;
   Node form() const;
   Node preview();
   Node picture();
   Node info_view();
   Node problems_view() const;
   std::string exit_timing() const;

   void set_range();
   void add_item();
   void remove_item();
   void move_item(int by);
   void set_steps(const std::string& text) const;
   void set_transition(const std::string& which, const std::string& text) const;
   void set_exit(const std::string& call, const std::string& next) const;

   void ask_new();
   void ask_export();

   PlanWords words_;
   std::shared_ptr<Document> file_;              ///< Null: no plan is open.
   std::vector<std::filesystem::path> files_;
   ScreenPlan plan_;
   std::unique_ptr<Document> other_manifest_;    ///< The plan's, when it is not the open one.
   bool has_assets_ = true;
   std::optional<PlanAssets> sources_;
   std::string section_ = plan_fields::kLayers;
   int index_ = -1;                              ///< -1: the section itself is chosen.
   bool is_later_ = false;
   bool has_guides_ = false;
   std::string fade_;                            ///< Empty: none.
   std::string info_ = kProblems;
   FrameBar bar_;
};

} // namespace jasper
