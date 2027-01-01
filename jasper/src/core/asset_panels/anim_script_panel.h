/// @file
/// Shows a bank of animation scripts and runs a script frame by frame.
#pragma once

#include <filesystem>
#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/anim_timeline.h"
#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "assets/animation/anim_run.h"
#include "assets/animation/anim_scripts.h"

namespace jasper
{

class AnimScriptPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kScripts = "scripts";
   static constexpr const char* kListing = "listing";
   static constexpr const char* kLifetimes = "lifetimes";
   static constexpr const char* kProblems = "problems";
   ///@}

   explicit AnimScriptPanel(AssetSession& session);

   /// Opens a bank or the text of one.
   /// @return whether it could be read
   bool open_bank(const std::filesystem::path& path);

   Node view() override;
   void documents_changed() override;
   void stop() override;

private:
   void open_sample(bool is_asked);

   Node bank_view();
   Node run_view();
   Node listing() const;
   Node state_view() const;
   Node lifetimes_view();
   Node setting(const std::string& label, int& held, int lowest, const std::string& tip);

   std::vector<AnimSymbol> visual_symbols() const;
   std::vector<TableNode::Cell> life_row(const AnimSymbol& symbol) const;
   void set_life(size_t row, size_t column, const std::string& text);

   /// Runs the script again, from its first frame.
   void start();

   bool is_started_ = false;
   std::filesystem::path path_;               ///< Empty: no bank is open.
   std::optional<AnimBank> bank_;
   std::vector<AnimCommand> commands_;
   std::vector<std::string> problems_;
   int script_ = 0;
   AnimRunOptions options_;
   std::optional<AnimRun> run_;
   std::optional<AnimTimeline> timeline_;
   FrameBar bar_;
};

} // namespace jasper
