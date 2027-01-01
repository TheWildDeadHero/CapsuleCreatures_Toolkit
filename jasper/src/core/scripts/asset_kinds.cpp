/// @file
/// See asset_kinds.h.
#include "scripts/asset_kinds.h"

#include <set>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "sequences/sequence_format.h"
#include "text.h"

namespace jasper::asset_kinds
{

namespace
{

constexpr const char* kTableSchema = "capsule.texts/1";
constexpr const char* kText = "text";

class Reader
{
public:
   void add(const std::filesystem::path& path)
   {
      json::Object manifest = json::load(path);
      std::filesystem::path folder = path.parent_path();

      for (const json::Object* asset : manifest.objects("assets"))
      {
         note(asset->get("key"), asset->text_or("kind", ""));
      }

      for (const std::string& relative : manifest.texts("text_tables"))
      {
         add_table(folder / relative);
      }

      for (const std::string& relative : manifest.texts("includes"))
      {
         std::filesystem::path included = full_path(folder / relative);

         if (!seen_.insert(included).second)
         {
            throw ManifestError(message("includes: ", relative, " is included twice (or includes itself)"));
         }

         add(included);
      }
   }

   std::map<uint32_t, std::string> kinds;

private:
   void add_table(const std::filesystem::path& path)
   {
      json::Object table = json::load(path);
      const json::Object* texts = table.child("texts");

      if (!table.get("schema").is(kTableSchema) || texts == nullptr)
      {
         throw ManifestError(message(path.filename().string(), ": schema must be ", json::repr(kTableSchema),
                                     ", with texts"));
      }

      for (const std::string& key : texts->keys())
      {
         note(key, kText);
      }
   }

   void note(const json::Value& key, const std::string& kind)
   {
      try
      {
         kinds[sequence_values::asset(key, "asset")] = kind;
      }
      catch (const ManifestError&)
      {
         // A key that is none is the asset compiler's to report.
      }
   }

   std::set<std::filesystem::path> seen_;
};

} // namespace

std::map<uint32_t, std::string> read(const std::filesystem::path& path)
{
   Reader reader;
   reader.add(path);
   return std::move(reader.kinds);
}

} // namespace jasper::asset_kinds
