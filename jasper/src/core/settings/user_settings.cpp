/// @file
/// See user_settings.h.
#include "settings/user_settings.h"

#include "errors.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper
{

UserSettings::UserSettings(const std::filesystem::path& file) : file_(file)
{
   if (file_.empty() || !is_there(file_))
   {
      return;
   }

   try
   {
      kept_ = json::load(file_);
   }
   catch (const StudioError&)
   {
      // A damaged file is replaced by the next set().
   }
}

std::string UserSettings::text(const std::string& name) const
{
   return kept_.text_or(name, "");
}

void UserSettings::set(const std::string& name, const std::string& text)
{
   if (this->text(name) == text)
   {
      return;
   }

   if (text.empty())
   {
      kept_.remove(name);
   }
   else
   {
      kept_.set(name, text);
   }

   if (file_.empty())
   {
      return;
   }

   try
   {
      write_text_file(file_, json::format(kept_) + "\n");
   }
   catch (const FileError&)
   {
      // They still count until the program ends.
   }
}

} // namespace jasper
