/// @file
/// An open world: its manifest and the tilesets and maps it lists.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/tileset.h"
#include "compilers/world_tree.h"
#include "compilers/manifest_sources.h"
#include "documents/document.h"
#include "documents/workspace.h"
#include "json/value.h"
#include "worlds/map_groups.h"

namespace jasper
{

/// What a compile gave: a result, or the reason there is none.
template <typename T>
struct Compiled
{
   std::shared_ptr<const T> value;     ///< The result, or null.
   std::optional<std::string> error;   ///< The reason, or nothing.
};

/// An open world. Each file is a document of its own, opened when it is first needed and saved with the others.
/// Compiles are kept until something they read changes.
class World
{
public:
   /// Opens a world file.
   /// @param workspace  the files the pages share, or null for files of its own
   explicit World(const std::filesystem::path& path, std::shared_ptr<Workspace> workspace = nullptr);

   /// A world whose file is open already, or not written yet.
   explicit World(std::unique_ptr<Document> file);

   /// The world manifest's document.
   Document& file();
   const Document& file() const;

   /// The tilesets the world lists.
   std::vector<std::string> tileset_names() const;

   /// The maps the world lists.
   std::vector<std::string> map_names() const;

   /// The world's behaviors, in index order.
   std::vector<std::string> behavior_names() const;

   /// Whether a document has unsaved changes.
   bool dirty() const;

   /// @name Documents
   ///@{

   /// A map's document.
   Document& map(const std::string& name);

   /// A tileset's document.
   Document& tileset(const std::string& name);

   /// Why a map's file cannot be opened, or nothing when it can.
   std::optional<std::string> map_problem(const std::string& name);

   /// A tileset's metatile names in order. A tileset the world does not list, or whose file cannot be read, has none;
   /// compiling a map that uses it says why.
   std::vector<std::string> metatile_names(const std::string& tileset_name);

   /// The tilesets of this world a map draws from.
   std::vector<std::string> tilesets_of(const json::Object& map_data) const;

   /// Saves every document with changes. The world file goes last, so a failed save never leaves it listing a file that
   /// was not written. The battle data's field actions follow a renamed object kind or map tag.
   /// @return those actions, with both names
   std::vector<std::string> save_all();

   /// Adds a blank map (written with the next save). The first map of a world gets its start position, so it compiles;
   /// in a world with a worlds tree the map goes into the start map's subregion.
   /// @param subregion  the subregion to use instead (empty: none)
   Document& add_map(const std::string& name, const std::vector<std::string>& tilesets, const GroupPath& group,
                     const std::string& subregion = "");

   /// A file of encounter tables. One that is not written yet starts empty.
   Document& encounter_file(const std::filesystem::path& path);

   /// Takes in a new document (written with the next save) whose file the world, or one of its files, names already.
   Document& adopt(json::Object data, const std::filesystem::path& path, std::string_view schema);

   /// A file the world's game names besides maps and tilesets, which is saved with the world.
   Document& linked(const std::filesystem::path& path, std::string_view schema);

   /// Takes in a new document as adopt() does; undoing the group of edits it is made in takes it out again.
   Document& start_undoable(json::Object data, const std::filesystem::path& path, std::string_view schema);

   /// What compilers read: the open documents, of other pages too, before the files.
   ManifestSources sources() const;

   /// The files the pages share, or null.
   const std::shared_ptr<Workspace>& workspace() const;

   /// Whether a file is there, or open and not written yet.
   bool is_taken(const std::filesystem::path& path) const;

   /// Whether a path can get a new encounter file: nothing is there, or an open file without tables that was never
   /// written, as an undo leaves it.
   bool is_free_for_encounters(const std::filesystem::path& path) const;

   /// The full path of a file the world's manifest names.
   std::filesystem::path resolve(const std::string& relative) const;

   /// Tells what the open documents hold: it is another after each change of one.
   std::string state() const;

   /// Adds an empty tileset (written with the next save).
   Document& add_tileset(const std::string& name);

   /// Changes a tileset. Maps that number every metatile of their tilesets follow its order, in the same undo step.
   /// @return the maps that did
   std::vector<std::string> edit_tileset(const std::string& label, const std::string& name,
                                         const std::function<void(Document&)>& change);

   /// Renames a metatile, in the maps that list it too.
   /// @return those maps
   std::vector<std::string> rename_metatile(const std::string& tileset_name, const std::string& old_name,
                                            const std::string& new_name);

   /// The tilesets most maps load a tileset with, itself included.
   std::vector<std::string> companions(const std::string& tileset_name);
   ///@}

   /// @name Compiling
   ///@{

   /// A tileset, compiled once per change of its manifest or its images.
   Compiled<Tileset> compiled_tileset(const std::string& name);

   /// The world's worlds tree, or null when it has none; throws ManifestError when it breaks a rule.
   std::shared_ptr<const WorldTree> tree();

   /// A map as the compilers read it: with the rules its levels give it when the world has a worlds tree, else its
   /// manifest as it is. Throws ManifestError when the tree, or a value of the map only the tree reads, breaks a rule.
   json::Object resolved_map(const std::string& name);

   /// Every rule a map comes to in the worlds tree, and what gives each; throws ManifestError as resolved_map() does.
   std::vector<RuleValue> map_rules(const std::string& name);

   /// Why the world does not compile, or nothing.
   std::optional<std::string> problem();

   /// A map, compiled against the tilesets it draws from.
   Compiled<CompiledMap> compiled_map(const std::string& name);

   /// A map without cells whose dictionary is every metatile of a tileset, for pickers.
   /// @param context  the tilesets the edited map loads: a fixed tileset's metatiles may draw tiles others place
   Compiled<CompiledMap> compiled_preview(const std::string& name, const std::vector<std::string>& context);

   /// What a tileset's pictures depend on: it changes whenever they may have to be drawn again.
   std::string tileset_key(const std::string& name);
   ///@}

private:
   /// A kept compile, with what it was made from.
   template <typename T>
   struct Kept
   {
      std::string name;
      std::string key;
      Compiled<T> result;
   };

   std::vector<std::string> names(std::string_view kind) const;
   Document& document(std::string_view kind, const std::string& name, std::string_view schema);

   /// Checks the name of a new map or tileset.
   /// @return its file's path from the world file
   std::string new_file(std::string_view kind, const std::string& name) const;

   /// Refuses a file that is there already.
   void check_free(const std::string& relative) const;

   /// Takes in a document that no file holds yet.
   Document& start_document(json::Object data, const std::filesystem::path& path, std::string_view schema);

   /// What a tileset's compile depends on: its revision and its images' file times.
   std::string tileset_key(const std::string& name, const Tileset& compiled);

   /// The worlds tree, with the revision of the world file it was read from.
   struct KeptTree
   {
      int revision;
      std::shared_ptr<const WorldTree> tree;
   };

   /// A file's document, opened where the pages share them.
   std::shared_ptr<Document> opened(const std::filesystem::path& path, std::string_view schema) const;

   /// Every open document, of other pages too.
   std::map<std::filesystem::path, std::shared_ptr<Document>> all_documents() const;

   std::shared_ptr<Workspace> workspace_;
   std::shared_ptr<Document> file_;
   std::map<std::filesystem::path, std::shared_ptr<Document>> documents_;
   std::map<std::string, Kept<Tileset>> tileset_cache_;
   std::optional<KeptTree> tree_cache_;

   /// The maps compiled last, the newest at the end.
   std::vector<Kept<CompiledMap>> map_cache_;
};

} // namespace jasper
