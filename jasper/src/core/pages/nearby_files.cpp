/// @file
/// See nearby_files.h.
#include "pages/nearby_files.h"

#include <algorithm>
#include <optional>

#include "files.h"
#include "pages/project_manifest.h"

namespace jasper::nearby_files
{

namespace fs = std::filesystem;

std::vector<fs::path> find(const fs::path& start, const std::string& key, const std::string& name)
{
   fs::path file = real_path(start);

   if (std::optional<fs::path> named = project_manifest::file_of_game(file, key); named && is_there(*named))
   {
      return {*named};
   }

   fs::path here = file.parent_path();
   std::vector<fs::path> found;

   for (const fs::path& place : {here, here.parent_path()})
   {
      std::vector<fs::path> folders;
      std::error_code unreadable;

      for (const fs::directory_entry& entry : fs::directory_iterator(place, unreadable))
      {
         if (entry.is_directory(unreadable))
         {
            folders.push_back(entry.path());
         }
      }

      std::ranges::sort(folders);
      folders.insert(folders.begin(), place);

      for (const fs::path& folder : folders)
      {
         fs::path candidate = folder / name;

         if (is_there(candidate) && std::ranges::find(found, candidate) == found.end())
         {
            found.push_back(candidate);
         }
      }
   }

   return found;
}

} // namespace jasper::nearby_files
