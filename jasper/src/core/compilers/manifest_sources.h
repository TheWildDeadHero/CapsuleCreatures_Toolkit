/// @file
/// Where compilers read manifests from: an editor's open documents first, then the files.
#pragma once

#include <filesystem>
#include <map>
#include <string>

#include "json/value.h"

namespace jasper
{

struct ManifestSources
{
   /// Open documents by full path.
   std::map<std::filesystem::path, json::Value> documents = {};

   /// A manifest without editor-only data; throws ManifestError.
   /// @param where  what a message calls the file
   json::Value load(const std::filesystem::path& path, const std::string& where) const;
};

} // namespace jasper
