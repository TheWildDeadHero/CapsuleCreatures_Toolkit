/// @file
/// See temporary_folder.h.
#include "temporary_folder.h"

#include <cstdlib>

#include "errors.h"

namespace jasper
{

TemporaryFolder::TemporaryFolder(const std::string& name)
{
   // mkdtemp() replaces the last characters.
   std::string pattern = (std::filesystem::temp_directory_path() / (name + "_XXXXXX")).string();

   if (mkdtemp(pattern.data()) == nullptr)
   {
      throw FileError("cannot make a temporary folder");
   }

   path_ = pattern;
}

TemporaryFolder::~TemporaryFolder()
{
   std::error_code ignored;
   std::filesystem::remove_all(path_, ignored);
}

const std::filesystem::path& TemporaryFolder::path() const
{
   return path_;
}

} // namespace jasper
