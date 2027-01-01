/// @file
/// A tab of the Project page.
#pragma once

#include "documents/document.h"
#include "panels/panel.h"

namespace jasper
{

class ProjectPanel : public Panel
{
public:
   /// @param project  the open project manifest, which must outlive the panel
   explicit ProjectPanel(Document& project);

   /// Called when the tab comes to the front: files may have changed.
   virtual void appear();

   /// A file besides the project manifest that the tab changes, or null. Undo, Redo and Save work on it too.
   virtual Document* own_document();

protected:
   Document& project() const;

   /// The folder the paths in the manifest start from: the one its own folder is in.
   std::filesystem::path game_folder() const;

private:
   Document& project_;
};

} // namespace jasper
