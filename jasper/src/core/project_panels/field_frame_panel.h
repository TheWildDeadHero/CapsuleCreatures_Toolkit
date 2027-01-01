/// @file
/// The Field frame tab: the game's field profile, which orders what the overworld does in a frame.
#pragma once

#include <string>
#include <vector>

#include "pages/engine_folder.h"
#include "project/field_sections.h"
#include "project/frame_tree.h"
#include "project_panels/own_file_panel.h"

namespace jasper
{

class FieldFramePanel : public OwnFilePanel
{
public:
   /// @name The ids of its inner tabs
   ///@{
   static constexpr const char* kFrame = "frame";
   static constexpr const char* kFade = "fade";
   static constexpr const char* kWarp = "warp";
   static constexpr const char* kSteps = "steps";
   ///@}

   /// @name Keys of its controls
   ///@{
   static constexpr const char* kTree = "tree";
   static constexpr const char* kHookName = "hook name";
   static constexpr const char* kCondition = "condition";
   static constexpr const char* kStepList = "step list";
   static constexpr const char* kStepHook = "step hook";
   static constexpr const char* kFrameHooks = "frame hooks";
   ///@}

   FieldFramePanel(Document& project, Workspace& workspace, const EngineFinder& engine);

   Node view() override;
   void appear() override;

protected:
   std::optional<std::filesystem::path> named_file() const override;

private:
   using Hook = field_sections::Hook;

   /// The profile shown: the game's, or the engine's.
   const json::Object& shown() const;

   Node frame_tab();
   Node fade_tab();
   Node warp_tab();
   Node step_tab();

   /// A field with the name of a hook; an empty one is none.
   /// @param empty  what happens without one
   Node hook_field(const std::string& label, const Hook& hook, const std::string& empty,
                   const std::function<void(const Hook&)>& set);

   /// Runs a change of the tree the Frame tab shows and selects the node it gives.
   void change_tree(const std::string& label, const std::function<frame_tree::Path(json::Object&)>& work);
   void add_item(const std::string& item);
   void add_part();
   void remove_part();
   void add_step();

   /// Gives the game a profile of its own: a copy of the engine's.
   void create();

   EngineFinder engine_;
   json::Object standard_;

   /// Why the engine's profile could not be read, or empty.
   std::string standard_problem_;

   std::string tab_ = kFrame;

   /// The part the Frame tab shows, or nothing: the frame itself.
   frame_tree::Part part_;
   frame_tree::Path selected_;
   size_t selected_step_ = 0;

   // What the fields hold that adding something takes its values from.
   std::string stage_;
   std::string run_part_;
   std::string hook_name_;
   std::string condition_;
   std::string step_;
   std::string step_hook_;
};

} // namespace jasper
