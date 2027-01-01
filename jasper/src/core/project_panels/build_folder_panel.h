/// @file
/// What the tabs that look at a build folder have in common: the choice of the folder.
#pragma once

#include <string>

#include "pages/engine_folder.h"
#include "project_panels/build_folder.h"
#include "project_panels/project_panel.h"

namespace jasper
{

class BuildFolderPanel : public ProjectPanel
{
public:
   /// The label of the folder's field.
   static constexpr const char* kFolder = "Build folder";

   /// @param folder  the page's build folder, which must outlive the panel
   BuildFolderPanel(Document& project, BuildFolder& folder, const EngineFinder& engine);

   void appear() override;

protected:
   /// The field with the folder, and the button that looks for one.
   Node folder_row();

   BuildFolder& folder() const;

   /// The engine's folder; throws DocumentError when there is none.
   std::filesystem::path engine() const;

   /// The engine's folder, or an empty path.
   std::filesystem::path known_engine() const;

   /// Reads the chosen folder again.
   virtual void read() = 0;

private:
   void choose(const std::string& path);

   BuildFolder& folder_;
   EngineFinder engine_;
};

} // namespace jasper
