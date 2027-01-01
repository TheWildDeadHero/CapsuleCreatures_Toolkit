/// @file
/// See manifest_sources.h.
#include "compilers/manifest_sources.h"

#include "compilers/manifests.h"
#include "files.h"
#include "json/json_text.h"

namespace jasper
{

json::Value ManifestSources::load(const std::filesystem::path& path, const std::string& where) const
{
   std::filesystem::path full = full_path(path);

   if (auto document = documents.find(full); document != documents.end())
   {
      return manifests::strip(document->second);
   }

   try
   {
      return manifests::strip(json::load(full));
   }
   catch (const JsonError& e)
   {
      manifests::refuse(where, ": ", e.what());
   }
   catch (const FileError& e)
   {
      // The reason alone: the file's name is in the message already.
      std::string reason = e.what();
      std::string prefix = full.string() + ": ";
      reason = reason.starts_with(prefix) ? reason.substr(prefix.size()) : reason;
      manifests::refuse(where, ": cannot read ", full.string(), ": ", reason);
   }
}

} // namespace jasper
