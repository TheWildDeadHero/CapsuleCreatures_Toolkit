/// @file
/// See build_folder_panel.h.
#include "project_panels/build_folder_panel.h"

#include "errors.h"

namespace jasper
{

BuildFolderPanel::BuildFolderPanel(Document& project, BuildFolder& folder, const EngineFinder& engine) :
   ProjectPanel(project), folder_(folder), engine_(engine)
{
}

void BuildFolderPanel::appear()
{
   folder_.look();
   read();
}

BuildFolder& BuildFolderPanel::folder() const
{
   return folder_;
}

std::filesystem::path BuildFolderPanel::engine() const
{
   return engine_();
}

std::filesystem::path BuildFolderPanel::known_engine() const
{
   try
   {
      return engine_();
   }
   catch (const DocumentError&)
   {
      return {};
   }
}

Node BuildFolderPanel::folder_row()
{
   std::filesystem::path chosen = folder_.chosen().value_or("");

   return nodes::row({
      nodes::text_or_pick(kFolder, chosen.string(), folder_.found(),
                          [this](const std::string& path) { choose(path); })
         .with({.tip = "A configured build folder; those for the GBA are listed first",
                .fills = true}),
      nodes::button("Browse...", [this, chosen]
      {
         choose_folder({.title = "Build folder", .extensions = {}, .folder = chosen.empty() ? game_folder() : chosen},
                       [this](const std::filesystem::path& path) { choose(path.string()); });
      }),
   });
}

void BuildFolderPanel::choose(const std::string& path)
{
   folder_.choose(path);
   read();
   refresh();
}

} // namespace jasper
