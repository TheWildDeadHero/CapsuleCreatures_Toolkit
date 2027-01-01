/// @file
/// The build folder the tabs of the Project page look at. The choice is remembered for each project.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "settings/user_settings.h"

namespace jasper
{

class BuildFolder
{
public:
   /// @param project   the project manifest's file
   /// @param settings  where the choice is remembered; they must outlive this
   BuildFolder(const std::filesystem::path& project, UserSettings& settings);

   /// The chosen folder, or nothing.
   const std::optional<std::filesystem::path>& chosen() const;

   /// The configured build folders near the game.
   const std::vector<std::string>& found() const;

   /// Chooses a folder; an empty text chooses none.
   void choose(const std::string& folder);

   /// Looks for build folders again.
   void look();

private:
   std::filesystem::path game_;
   std::string setting_;
   UserSettings& settings_;
   std::optional<std::filesystem::path> chosen_;
   std::vector<std::string> found_;
};

} // namespace jasper
