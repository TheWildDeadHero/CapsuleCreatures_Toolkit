/// @file
/// See scene_viewer_panel.h.
#include "asset_panels/scene_viewer_panel.h"

#include <algorithm>

#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kSetting = "anim_scene/viewer";
constexpr float kControlsWidth = 48;
constexpr int kZoom = 2;

} // namespace

SceneViewerPanel::SceneViewerPanel(AssetSession& session, UserSettings& settings) :
   AssetPanel(session), settings_(settings), bar_([this] { return frame_view(); })
{
   adopt(bar_);
   bar_.on_frame = [this] { read_frame(); };
}

void SceneViewerPanel::stop()
{
   bar_.stop();
}

void SceneViewerPanel::documents_changed()
{
   if (!is_started_)
   {
      is_started_ = true;
      start();
   }
}

void SceneViewerPanel::start()
{
   int frames = 0;

   try
   {
      scenes_ = SceneViewer::scenes(session().engine());
   }
   catch (const StudioError& e)
   {
      report_ = e.what();
   }

   for (const AnimScene& scene : scenes_)
   {
      frames += scene.frames;
   }

   bar_.set_range(1, frames);
   std::string saved = settings_.text(kSetting);

   if (!saved.empty() && is_there(saved))
   {
      use(saved, false);
   }
   else if (std::optional<std::filesystem::path> found = SceneViewer::find(session().engine()))
   {
      use(found->string(), false);
   }
}

const AnimScene* SceneViewerPanel::scene() const
{
   auto found = std::ranges::find_if(scenes_, [this](const AnimScene& scene)
   {
      return bar_.frame() >= scene.first && bar_.frame() < scene.first + scene.frames;
   });
   return found != scenes_.end() ? &*found : nullptr;
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node SceneViewerPanel::view()
{
   return nodes::split(true, {controls().with({.width = kControlsWidth}), nodes::embedded(bar_).with({.fills = true})})
      .with({.fills = true});
}

Node SceneViewerPanel::controls()
{
   std::vector<ListEntry> entries;
   std::ranges::transform(scenes_, std::back_inserter(entries), [](const AnimScene& one)
   {
      return ListEntry{.id = std::to_string(one.first), .text = message(one.index, " ", one.name),
                       .detail = message("frames ", one.first, " to ", one.first + one.frames - 1)};
   });
   const AnimScene* shown = scene();

   return nodes::column({
      nodes::label("The engine's viewer (capsule_anim_view):"),
      nodes::text("Program", viewer_ != nullptr ? viewer_->program().string() : "",
                  [this](const std::string& text) { use(text); })
         .with({.key = kViewer, .tip = "Empty: not found; use Find or Browse..."}),
      nodes::row({
         nodes::button("Find", [this] { find(); })
            .with({.tip = "Looks in the engine's build folders and CAPSULE_ANIM_VIEW"}),
         nodes::button("Browse...", [this]
         {
            open_file({"The engine's capsule_anim_view", {}},
                      [this](const std::filesystem::path& path) { use(path.string()); });
         }),
         nodes::button("Check", [this] { check(); })
            .with({.tip = "Two rounds of every scene; the sandbox's report", .enabled = viewer_ != nullptr}),
      }),
      nodes::label(report_).with({.key = kReport}),
      nodes::list(std::move(entries), shown != nullptr ? std::to_string(shown->first) : "",
                  [this](const std::string& first) { bar_.go_to(static_cast<int>(place_of(first))); })
         .with({.key = kScenes, .fills = true}),
   });
}

Node SceneViewerPanel::frame_view() const
{
   std::string where = "No viewer yet: build the engine's tests (capsule_anim_view), then Find.";

   if (viewer_ != nullptr)
   {
      const AnimScene* shown = scene();
      where = message("Frame ", bar_.frame(),
                      shown == nullptr ? "" : message(": scene ", shown->index, " ", shown->name, ", its frame ",
                                                      bar_.frame() - shown->first));
   }

   return nodes::column({
      nodes::label(where).with({.key = kWhere}),
      picture_ ? std::optional(nodes::scroll(nodes::picture(*picture_, kZoom).with({.key = kPicture}))
                                  .with({.fills = true}))
               : std::nullopt,
   }).with({.fills = true});
}

// -- the program ------------------------------------------------------------------------------------------------------

void SceneViewerPanel::find()
{
   if (std::optional<std::filesystem::path> program = SceneViewer::find(session().engine()))
   {
      use(program->string());
   }
   else
   {
      say("No capsule_anim_view found: build the engine's tests, or Browse... for it");
   }
}

void SceneViewerPanel::use(const std::string& program, bool is_remembered)
{
   if (trimmed(program).empty())
   {
      return;
   }

   picture_.reset();

   try
   {
      viewer_ = std::make_shared<SceneViewer>(trimmed(program));
   }
   catch (const StudioError& e)
   {
      viewer_.reset();
      refresh();
      say(message("Viewer: ", e.what()));
      return;
   }

   if (is_remembered)
   {
      settings_.set(kSetting, viewer_->program().string());
   }

   read_frame();
}

void SceneViewerPanel::check()
{
   report_ = "Checking...";
   refresh();
   auto said = std::make_shared<std::string>();

   // A viewer of its own: the other one may read frames meanwhile.
   work_beside([said, program = viewer_->program()]
   {
      try
      {
         SceneViewer::Check result = SceneViewer(program).check();
         *said = message(result.is_passed ? "Passed: " : "Failed: ", result.report);
      }
      catch (const std::exception& e)
      {
         *said = e.what();
      }
   }, [this, said]
   {
      report_ = *said;
      refresh();
   });
}

void SceneViewerPanel::read_frame()
{
   if (viewer_ == nullptr || is_reading_ || (picture_ && pictured_ == bar_.frame()))
   {
      refresh();
      return;
   }

   struct Read
   {
      std::optional<PixelImage> picture;
      std::string problem;
   };

   is_reading_ = true;
   auto read = std::make_shared<Read>();
   int number = bar_.frame();
   auto work = [read, viewer = viewer_, number]
   {
      try
      {
         read->picture = viewer->frame(number);
      }
      catch (const std::exception& e)
      {
         read->problem = e.what();
      }
   };
   auto then = [this, read, number, viewer = viewer_]
   {
      is_reading_ = false;

      // Another viewer may have been chosen meanwhile.
      if (viewer != viewer_)
      {
         read_frame();
         return;
      }

      if (!read->problem.empty())
      {
         bar_.stop();
         picture_.reset();
         refresh();
         say(message("Viewer: ", read->problem));
         return;
      }

      picture_ = std::move(read->picture);
      pictured_ = number;
      read_frame();
   };

   if (viewer_->has(number))
   {
      work();
      then();
   }
   else
   {
      work_beside(work, then);
   }
}

} // namespace jasper
