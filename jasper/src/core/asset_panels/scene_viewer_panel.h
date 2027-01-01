/// @file
/// Shows the engine's animation sandbox frame by frame, drawn by its viewer program.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "asset_panels/asset_panel.h"
#include "asset_panels/frame_bar.h"
#include "assets/animation/scene_viewer.h"
#include "settings/user_settings.h"

namespace jasper
{

class SceneViewerPanel : public AssetPanel
{
public:
   /// @name The keys of its controls
   ///@{
   static constexpr const char* kViewer = "viewer";
   static constexpr const char* kScenes = "scenes";
   static constexpr const char* kReport = "report";
   static constexpr const char* kWhere = "where";
   static constexpr const char* kPicture = "picture";
   ///@}

   /// @param settings  remembers the viewer that was used last
   SceneViewerPanel(AssetSession& session, UserSettings& settings);

   Node view() override;
   void documents_changed() override;
   void stop() override;

private:
   Node controls();
   Node frame_view() const;

   /// The scene of the frame shown, or null.
   const AnimScene* scene() const;

   void start();
   void find();
   void use(const std::string& program, bool is_remembered = true);
   void check();

   /// Reads the bar's frame. The program runs beside the window; frames asked for meanwhile come after it.
   void read_frame();

   UserSettings& settings_;
   std::vector<AnimScene> scenes_;
   bool is_started_ = false;
   bool is_reading_ = false;
   std::shared_ptr<SceneViewer> viewer_;   ///< Null: none is chosen.
   std::string report_;
   std::optional<PixelImage> picture_;
   int pictured_ = 0;                      ///< The frame of the picture.
   FrameBar bar_;
};

} // namespace jasper
