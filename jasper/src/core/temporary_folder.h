/// @file
/// A folder that exists as long as its object.
#pragma once

#include <filesystem>
#include <string>

namespace jasper
{

class TemporaryFolder
{
public:
   /// Makes a new, empty folder that only this user can read; throws FileError when that fails.
   /// @param name  what its name starts with
   explicit TemporaryFolder(const std::string& name);
   TemporaryFolder(const TemporaryFolder&) = delete;
   TemporaryFolder& operator=(const TemporaryFolder&) = delete;

   /// Removes the folder and what is in it.
   ~TemporaryFolder();

   const std::filesystem::path& path() const;

private:
   std::filesystem::path path_;
};

} // namespace jasper
