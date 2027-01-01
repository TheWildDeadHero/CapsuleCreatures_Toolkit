/// @file
/// Compiles a bestiary manifest (the engine's tools/bestiary_compiler.py).
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_habitat.h"
#include "compilers/bestiaries/bestiary_held_items.h"
#include "compilers/bestiaries/bestiary_parameter.h"
#include "compilers/bestiaries/bestiary_parts.h"
#include "compilers/bestiaries/bestiary_research.h"
#include "compilers/bestiaries/bestiary_reveal.h"
#include "compilers/bestiaries/bestiary_world.h"
#include "compilers/manifest_sources.h"
#include "game_text/code_page.h"
#include "json/value.h"

namespace jasper::bestiaries
{

struct Options
{
   std::optional<std::filesystem::path> world = {};
   std::optional<std::filesystem::path> battle = {};   ///< Nothing: the one the world names.
   const CodePage& page;
   json::Value dex_entries = {};                       ///< The project's own number of entries, or null.
   ManifestSources sources = {};
};

struct Compiled
{
   /// What a save keeps of its parameters, in bytes.
   int64_t save_bytes() const;

   /// The place of an entry; throws DocumentError.
   int position(const std::string& key) const;

   std::vector<Entry> entries;
   std::vector<Dex> dexes;
   std::vector<Parameter> parameters;
   std::vector<Area> areas;
   std::vector<Function> functions;
   std::vector<int> species;                       ///< Each entry's, or kNoValue.
   std::vector<std::vector<json::Value>> values;   ///< By parameter, then entry.
   std::optional<Habitat> habitat;
   std::optional<Reveal> reveal;
   std::optional<HeldItems> held_items;
   std::optional<Research> research;
   std::optional<Places> places;
   std::vector<std::string> species_names;
   std::vector<std::string> warnings;
};

/// Compiles a bestiary; throws ManifestError.
Compiled compile(const std::filesystem::path& path, const Options& options);

/// A bestiary's data without what compilers ignore; throws ManifestError.
json::Object load(const std::filesystem::path& path, const ManifestSources& sources);

} // namespace jasper::bestiaries
