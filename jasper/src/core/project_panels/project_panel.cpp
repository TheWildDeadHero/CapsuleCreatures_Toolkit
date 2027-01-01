/// @file
/// See project_panel.h.
#include "project_panels/project_panel.h"

namespace jasper
{

ProjectPanel::ProjectPanel(Document& project) : project_(project)
{
}

void ProjectPanel::appear()
{
}

Document* ProjectPanel::own_document()
{
   return nullptr;
}

Document& ProjectPanel::project() const
{
   return project_;
}

std::filesystem::path ProjectPanel::game_folder() const
{
   return project_.path().parent_path().parent_path();
}

} // namespace jasper
