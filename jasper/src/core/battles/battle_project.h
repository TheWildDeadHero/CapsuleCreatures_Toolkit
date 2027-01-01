/// @file
/// A game's battle data open for editing: content, structure, ruleset and effect sources.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battles/entry_tools.h"
#include "compilers/battles/battle_compiler.h"
#include "documents/workspace.h"
#include "ordered_map.h"
#include "pages/engine_folder.h"

namespace jasper::battle_edits
{

inline constexpr const char* kEffectSchema = "capsule.effect-source/1";
inline constexpr const char* kEffectSuffix = ".ceffect";
inline constexpr const char* kEffects = "effects";   ///< The key that lists a battle's effect sources.

/// What a rename means for the data of the game's plugins.
/// @param kind   the kind of the entry, or a list of the battle context
/// @param label  the label of edits
/// @return what uses it
using PluginFollower = std::function<std::vector<std::string>(const std::string& kind, const std::string& old,
                                                              const NewName& name, const std::string& label)>;

/// A battle manifest still in one file: its structure has to move to a file of its own first.
class NeedsSplitError : public DocumentError
{
public:
   NeedsSplitError(const std::filesystem::path& path, const std::vector<std::string>& keys);
};

/// The content and the structure as one, for changing them: a key is in the manifest that holds it.
class LiveData
{
public:
   LiveData(json::Object& content, json::Object& structure);

   /// The manifest that holds a key.
   json::Object& holder(std::string_view key) const;

   /// @name What a key holds, for changing it; none or null when it holds something else
   ///@{
   std::vector<json::Object*> objects(std::string_view key) const;
   json::Object* child(std::string_view key) const;
   json::Array* array(std::string_view key) const;
   ///@}

private:
   json::Object& content_;
   json::Object& structure_;
};

class LogicCache;

class BattleProject
{
public:
   using Documents = OrderedMap<std::shared_ptr<Document>>;

   /// The result of a compile: a battle, or what is wrong.
   struct Compiled
   {
      std::shared_ptr<const battles::BattleInfo> battle = {};
      std::optional<std::string> problem = {};
   };

   /// Opens a battle. Files it names that are not there yet are started.
   /// @param workspace  the files the pages share
   /// @param engine     finds the engine, whose code page a game without its own uses
   BattleProject(const std::filesystem::path& path, std::shared_ptr<Workspace> workspace, EngineFinder engine);

   /// Starts battle data: writes a neutral battle, its structure and its ruleset beside each other.
   static void create(const std::filesystem::path& path, const std::string& name = "battle");

   /// The content: types, moves, creatures, parties.
   Document& battle() const;

   /// The formulas and pipelines.
   Document& ruleset() const;

   /// The structure: the stats, the record, the chart, the turn.
   Document& structure() const;

   /// The effect sources by the paths the battle lists.
   const Documents& effects() const;

   /// The game's documents.
   Workspace& workspace() const;

   const EngineFinder& engine() const;

   /// Lets the plugins' data follow renames; none in a game without plugins.
   void set_plugins(PluginFollower plugins);
   const PluginFollower& plugins() const;

   /// The battle's own files.
   std::vector<std::shared_ptr<Document>> documents() const;

   /// Everything edited with the battle: its files, the open bench scenarios, and files that followed a rename.
   std::vector<std::shared_ptr<Document>> edited_documents() const;

   /// A text that differs when a document changed.
   std::string revisions() const;

   /// The document that holds a key: the structure or the content.
   Document& part_of(std::string_view key) const;

   /// The data that holds a key.
   const json::Object& data_of(std::string_view key) const;

   /// The same, for changing it. Only inside edit().
   json::Object& live(std::string_view key) const;

   /// Everything the content and the structure say, for changing it. Only inside edit().
   LiveData live() const;

   /// The same, for reading it.
   json::Object merged() const;

   /// Changes the battle as one step to undo.
   void edit(const std::string& label, const std::function<void()>& change);

   /// The names of a kind's entries; "?" for one without a name.
   std::vector<std::string> names(const std::string& kind) const;

   std::vector<std::string> growth_names() const;

   /// An effect source; throws DocumentError for an unknown one.
   Document& effect_source(const std::string& name) const;

   /// Starts an effect source the battle lists from now on. Call it inside a group: undoing that takes the source out
   /// again.
   void list_new_source(const std::string& name);

   /// What was read of the effect logic; see logic_cache.h.
   LogicCache& logic_cache() const;

   /// A bench scenario, opened with the battle.
   std::shared_ptr<Document> scenario(const std::filesystem::path& path, const Workspace::Opener& opener) const;
   const Documents& scenarios() const;

   /// Another file of the game that follows the battle's renames; saved with the battle.
   std::shared_ptr<Document> follower(const std::filesystem::path& path, const std::string& schema) const;

   /// Holds a file that followed a rename, so it is saved with the battle and undone with it.
   void follow(const std::shared_ptr<Document>& changed);

   /// One of the game's files, by its key in the project manifest; nothing when there is no such file.
   std::optional<std::filesystem::path> game_file(const std::string& key) const;

   /// The scripts manifest of the game, if it has one.
   std::optional<std::filesystem::path> scripts_file() const;

   /// Compiles the battle as it is now; the result is kept until something changes.
   /// @param platform  the platform whose limits hold, or nothing
   Compiled compile(const std::optional<std::string>& platform = std::nullopt) const;

   /// The compiled battle; throws DocumentError when it does not compile.
   std::shared_ptr<const battles::BattleInfo> compiled() const;

   /// What is wrong with the battle in the middle of an edit, or nothing.
   std::optional<std::string> problem_now() const;

   /// The platforms the game is made for.
   std::vector<std::string> targets() const;

   /// What is wrong with the battle on each of the game's platforms.
   std::vector<std::string> target_problems() const;

   /// How the battle compiles: with the open documents instead of their files.
   /// @param content, structure  changed copies to compile instead of what is open, or null
   battles::BattleOptions options_for(const std::optional<std::string>& platform, const json::Object* content = nullptr,
                                      const json::Object* structure = nullptr) const;

   /// What is wrong with the battle compiled in some way, or nothing.
   std::optional<std::string> problem_of(const battles::BattleOptions& options) const;

   /// Encodes texts as the battle does: with the game's code page, its words and its placeholders.
   battles::BattleTexts texts() const;

   /// The code page of the game a battle manifest is in.
   std::shared_ptr<const CodePage> page_of(const std::filesystem::path& battle) const;
   std::shared_ptr<const CodePage> page() const;

private:
   std::shared_ptr<Document> start_source(const std::string& name);
   std::shared_ptr<Document> open_part(const std::filesystem::path& file, const std::string& schema);
   std::shared_ptr<Document> started(std::shared_ptr<Document> made);
   void open_ruleset(const std::filesystem::path& path);
   void open_structure(const std::filesystem::path& path);
   void open_effects(const std::filesystem::path& path);
   std::filesystem::path named_file(const json::Value& relative, const std::string& what) const;
   std::shared_ptr<const battles::BattleInfo> compile_with(const battles::BattleOptions& options) const;
   UnsavedFiles::Texts other_unsaved() const;

   /// A result that is kept, and the revisions it is of.
   struct Kept
   {
      std::string revisions;
      Compiled result;
   };

   std::shared_ptr<Workspace> workspace_;
   EngineFinder engine_;
   PluginFollower plugins_;
   std::shared_ptr<Document> battle_;
   std::shared_ptr<Document> ruleset_;
   std::shared_ptr<Document> structure_;

   /// The effect sources. Steps to undo also know them, and may outlive the project.
   struct EffectFiles
   {
      Documents listed;    ///< Those the battle lists, in its order.
      Documents started;   ///< Every one started here, to have it again after a redo.
   };

   std::shared_ptr<EffectFiles> files_ = std::make_shared<EffectFiles>();
   std::shared_ptr<LogicCache> logic_cache_;
   mutable Documents scenarios_;
   mutable Documents followers_;
   mutable std::map<std::string, Kept> compiled_;
};

} // namespace jasper::battle_edits
