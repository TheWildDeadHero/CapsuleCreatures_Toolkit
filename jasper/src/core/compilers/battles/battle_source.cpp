/// @file
/// See battle_source.h.
#include "compilers/battles/battle_source.h"

#include "compilers/battle_manifest.h"
#include "compilers/battles/checks.h"
#include "errors.h"
#include "files.h"

namespace jasper::battles
{

namespace
{

/// @return why a file can't be read, without its name
std::string reason_of(const FileError& error, const std::filesystem::path& path)
{
   std::string reason = error.what();
   std::string prefix = path.string() + ": ";
   return reason.starts_with(prefix) ? reason.substr(prefix.size()) : reason;
}

} // namespace

BattleSource::BattleSource(ManifestSources sources) : sources_(std::move(sources))
{
}

json::Object BattleSource::read_battle(const std::filesystem::path& path)
{
   json::Object battle = battle_manifest::read(path, sources_);
   files.push_back(path);
   files.push_back(battle_manifest::structure_path(battle, path));
   return battle;
}

json::Value BattleSource::read(const std::filesystem::path& path)
{
   files.push_back(path);
   return battle_manifest::load(path, sources_);
}

std::string BattleSource::read_effects(const std::filesystem::path& path, const std::string& name,
                                       const std::string& where)
{
   files.push_back(path);

   if (auto given = sources_.documents.find(path); given != sources_.documents.end())
   {
      if (given->second.text() == nullptr)
      {
         refuse(where, ": the unsaved source of ", name, " must be its text");
      }

      return *given->second.text();
   }

   std::error_code ignored;

   if (!std::filesystem::is_regular_file(path, ignored))
   {
      refuse(where, ": effects lists ", name, ", which does not exist");
   }

   try
   {
      return read_text_file(path);
   }
   catch (const FileError& error)
   {
      refuse(where, ": cannot read ", name, " (", reason_of(error, path), ")");
   }
}

} // namespace jasper::battles
