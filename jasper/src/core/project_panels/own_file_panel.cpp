/// @file
/// See own_file_panel.h.
#include "project_panels/own_file_panel.h"

#include "errors.h"
#include "text.h"

namespace jasper
{

OwnFilePanel::OwnFilePanel(Document& project, Workspace& workspace, std::string_view schema)
   : ProjectPanel(project), workspace_(workspace), schema_(schema)
{
}

void OwnFilePanel::appear()
{
   open_named();
}

Document* OwnFilePanel::own_document()
{
   return file_.get();
}

Document* OwnFilePanel::file() const
{
   return file_.get();
}

const std::string& OwnFilePanel::problem() const
{
   return problem_;
}

void OwnFilePanel::open_named()
{
   problem_.clear();

   try
   {
      std::optional<std::filesystem::path> named = named_file();

      if (!named)
      {
         file_.reset();
      }
      else if (file_ == nullptr || file_->path() != *named)
      {
         file_.reset();

         try
         {
            file_ = workspace_.open(*named, schema_);
         }
         catch (const StudioError& e)
         {
            throw DocumentError(message("cannot read ", named->string(), ": ", e.what()));
         }
      }
   }
   catch (const DocumentError& e)
   {
      problem_ = e.what();
   }
}

bool OwnFilePanel::change(const std::string& label, const std::function<void(json::Object&)>& work)
{
   if (file_ == nullptr)
   {
      return false;
   }

   return attempt(label, [&] { file_->edit(label, [&] { work(file_->edit_data()); }); });
}

} // namespace jasper
