/// @file
/// The species of a battle manifest, numbered as the battle compiler does.
#pragma once

#include <cstdint>
#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "compilers/manifest_sources.h"
#include "json/value.h"

namespace jasper
{

class Species
{
public:
   /// Reads a battle manifest's species, without compiling its battles; throws ManifestError.
   Species(const std::filesystem::path& battle, const ManifestSources& sources);

   /// Their names, by number.
   const std::vector<std::string>& names() const;

   /// The rules' highest level.
   int level_max() const;

   /// The battle manifest with its structure in it, and its file's name.
   const json::Object& battle() const;
   const std::string& file() const;

   /// The battle manifest's battle_context section, or an empty one.
   const json::Object& context() const;

   /// A species' number; throws ManifestError. Capitals and spacing of the name do not matter.
   int number_of(const json::Value& name, const std::string& where) const;

private:
   std::string file_;
   std::vector<std::string> names_;
   std::map<uint32_t, int> numbers_;   ///< By the name's asset key.
   int level_max_;
   json::Object battle_;
   json::Object context_;
};

} // namespace jasper
