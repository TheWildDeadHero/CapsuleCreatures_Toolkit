/// @file
/// A game's bestiary open for editing, with the world it belongs to.
#pragma once

#include <filesystem>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/bestiaries/bestiary_compiler.h"
#include "documents/document.h"
#include "json/value.h"
#include "ordered_map.h"
#include "pages/engine_folder.h"
#include "worlds/world.h"

namespace jasper
{

class Bestiary
{
public:
   /// A problem or a warning of it.
   struct Notice
   {
      bool is_error;
      std::string text;
   };

   /// Opens the bestiary of the game a world belongs to, in files that are saved with the world. Throws DocumentError.
   /// @param world   must outlive this
   /// @param engine  finds the engine, whose code page a game without its own uses
   /// @return null when the game names none
   static std::unique_ptr<Bestiary> for_world(World& world, EngineFinder engine);

   /// Starts a bestiary for the game of a world; throws DocumentError.
   /// @param fills  whether it gets an entry for each species
   static std::unique_ptr<Bestiary> create(World& world, EngineFinder engine, bool fills = true);

   /// The file a game's manifest names, or nothing; throws DocumentError.
   static std::optional<std::filesystem::path> file_of(const Document& project);

   /// A key for a species' entry that no other entry has.
   static std::string key_for(const std::string& species, const std::vector<std::string>& taken);

   Document& document() const;
   /// The project manifest, which names the bestiary.
   Document& project() const;
   World& world() const;
   const json::Object& data() const;

   /// @name What it holds; each throws DocumentError for a name it hasn't got
   ///@{
   std::vector<const json::Object*> entries() const;
   std::vector<std::string> entry_keys() const;
   const json::Object& entry(const std::string& key) const;

   std::vector<const json::Object*> dexes() const;
   const json::Object& dex(const std::string& name) const;

   /// The keys of a dex, in its order.
   std::vector<std::string> dex_entries(const std::string& name) const;
   bool has_all_entries(const std::string& dex) const;

   std::vector<const json::Object*> parameters() const;
   const json::Object& parameter(const std::string& name) const;
   std::vector<std::string> counters() const;

   /// What a reveal rule can show: parameters and functions.
   std::vector<std::string> subjects() const;

   std::vector<const json::Object*> areas() const;
   std::vector<std::string> area_names() const;
   const json::Object& area(const std::string& name) const;

   std::vector<const json::Object*> functions() const;

   /// The function of a kind, or null.
   const json::Object* function(const std::string& kind) const;
   std::vector<const json::Object*> tiers() const;
   std::vector<const json::Object*> reveal_rules() const;
   std::vector<const json::Object*> research_tasks() const;
   json::Array research_levels() const;
   const json::Object& task(const std::string& name) const;

   /// An entry's own value of a parameter, or null.
   json::Value value(const std::string& key, const std::string& parameter) const;
   ///@}

   /// @name The world and the battle
   ///@{
   std::vector<std::string> map_names() const;

   /// Maps with encounters that no area has.
   std::vector<std::string> unplaced_maps() const;

   /// The areas a map is in.
   std::vector<std::string> areas_of_map(const std::string& map) const;

   /// The battle manifest, or nothing.
   std::optional<std::filesystem::path> battle_path() const;

   /// The battle's species; throws DocumentError.
   std::vector<std::string> species_names() const;

   /// The battle's moves; none when it can't be read.
   std::vector<std::string> move_names() const;
   ///@}

   /// @name Compiling and changing
   ///@{
   /// What it compiles to.
   const Compiled<bestiaries::Compiled>& compiled() const;
   std::vector<Notice> notices() const;

   /// Changes it as one undo step; a change that breaks a good bestiary is refused.
   void change(const std::string& label, const std::function<void(json::Object& data)>& change);
   ///@}

private:
   Bestiary(World& world, Document& project, Document& document, EngineFinder engine);

   Compiled<bestiaries::Compiled> compile() const;
   const json::Object& one(const char* list, const char* key, const std::string& name, const char* what,
                           const char* all) const;

   World& world_;
   Document& project_;
   Document& document_;
   EngineFinder engine_;

   /// The last compile, and what was compiled.
   mutable std::string compiled_key_;
   mutable Compiled<bestiaries::Compiled> compiled_;
};

/// The maps of an area.
std::vector<std::string> maps_of(const json::Object& area);

/// The texts of a key in every object that has one.
std::vector<std::string> names_in(const std::vector<const json::Object*>& parts, const char* key = "name");

} // namespace jasper
