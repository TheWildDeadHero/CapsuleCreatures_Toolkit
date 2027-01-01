/// @file
/// See build_folder.h.
#include "project_panels/build_folder.h"

#include "project/build_memory.h"
#include "text.h"

namespace jasper
{

namespace
{

/// What the choices are remembered under, before the project's path.
constexpr const char* kSetting = "build folder of ";

} // namespace

BuildFolder::BuildFolder(const std::filesystem::path& project, UserSettings& settings) :
   game_(project.parent_path().parent_path()), setting_(kSetting + project.string()), settings_(settings)
{
   look();
   std::string remembered = settings_.text(setting_);
   std::string first = found_.empty() ? "" : found_.front();
   std::string start = remembered.empty() ? first : remembered;
   chosen_ = start.empty() ? std::nullopt : std::optional<std::filesystem::path>(start);
}

const std::optional<std::filesystem::path>& BuildFolder::chosen() const
{
   return chosen_;
}

const std::vector<std::string>& BuildFolder::found() const
{
   return found_;
}

void BuildFolder::choose(const std::string& folder)
{
   std::string text = trimmed(folder);
   chosen_ = text.empty() ? std::nullopt : std::optional<std::filesystem::path>(text);
   settings_.set(setting_, text);
}

void BuildFolder::look()
{
   found_.clear();

   for (const std::filesystem::path& folder : build_memory::build_folders(game_))
   {
      found_.push_back(folder.string());
   }
}

} // namespace jasper
