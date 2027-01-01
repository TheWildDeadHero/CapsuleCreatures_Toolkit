/// @file
/// The scripts, flags and variables a world's files may name, from its scripts manifest.
#pragma once

#include <filesystem>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/world_names.h"
#include "pages/engine_folder.h"

namespace jasper
{

class World;

class WorldScripts
{
public:
   struct Variable
   {
      std::string name;
      int64_t lowest;
      int64_t highest;
   };

   /// What was found.
   struct Names
   {
      /// @name In the order they are declared
      ///@{
      std::vector<std::string> scripts;
      std::vector<std::string> flags;
      std::vector<Variable> variables;
      ///@}

      std::set<std::string> waiting;          ///< Scripts that may wait, directly or through calls.
      std::set<std::string> using_switches;   ///< Scripts that use their object's switches, directly or through calls.

      /// Why they can't be trusted, or nothing.
      std::optional<std::string> problem;

      /// The first error of the scripts, when they were read but do not compile.
      std::optional<std::string> error;

      /// The manifest's file, or nothing when the world and its game name none.
      std::optional<std::filesystem::path> file;

      /// The names as the compilers check with them.
      WorldNames checked() const;

      std::vector<std::string> variable_names() const;
   };

   /// @param world  the open world, which must outlive this
   WorldScripts(World& world, EngineFinder engine);

   /// The names, read again when a file they come from changed.
   const Names& names();

   /// Grows each time the names were read again.
   int reading() const;

   /// The game's code page of scripts and names; throws when the engine is not found.
   CodePage page() const;

   /// The scripts manifest: the one the world names, else the one its game does.
   std::optional<std::filesystem::path> file() const;

   /// The words of the engine's script language that name nothing; throws when the engine is not found.
   std::set<std::string> keywords() const;

private:
   using Times = std::vector<std::optional<std::filesystem::file_time_type>>;
   using Revisions = std::vector<int>;   ///< Of the files that are open, 0 for the others.

   Names read(const std::filesystem::path& file) const;

   World& world_;
   EngineFinder engine_;
   Names found_;
   int reading_ = 0;

   /// When the files the names come from changed last; nothing before the first reading.
   std::optional<Times> read_at_;
   Revisions read_revisions_;
};

} // namespace jasper
