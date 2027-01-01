/// @file
/// A scripts manifest and its sources while they are edited. Each is a document the other pages share; undo goes
/// through the steps of all of them, newest first.
#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "documents/workspace.h"
#include "json/value.h"
#include "pages/engine_folder.h"
#include "scripts/script_language.h"
#include "scripts/script_outline.h"

namespace jasper
{

class ScriptProject
{
public:
   using Texts = ScriptOutline::Texts;

   /// Opens a manifest and its sources; throws StudioError.
   /// @param workspace  the files the pages share
   static ScriptProject open(const std::filesystem::path& file,
                             std::shared_ptr<Workspace> workspace = std::make_shared<Workspace>());

   /// Writes a new manifest with one source, and opens it.
   static ScriptProject create(const std::filesystem::path& file,
                               std::shared_ptr<Workspace> workspace = std::make_shared<Workspace>());

   /// The full path of the manifest.
   const std::filesystem::path& path() const;
   const json::Object& manifest() const;

   /// The sources' texts by their paths in the manifest. A source that can't be read has none.
   const Texts& texts() const;

   /// The sources' paths, in the manifest's order.
   std::vector<std::string> sources() const;

   /// A source's file.
   std::filesystem::path file_of(const std::string& source) const;

   /// Whether a source on the disk is no UTF-8 text: it is never written.
   bool is_unreadable(const std::string& source) const;

   /// Whether a source has changes that are not saved.
   bool is_changed(const std::string& source) const;
   bool dirty() const;

   /// Saves every changed source, then the manifest that names them and what followed a rename.
   void save();
   void save(const std::string& source);

   /// @name Undo
   ///@{
   std::optional<std::string> undo_label() const;
   std::optional<std::string> redo_label() const;
   void undo();
   void redo();
   ///@}

   /// @name Changes
   ///@{

   /// Groups changes into one undo step. When they throw, everything is put back.
   void edit(const std::string& label, const std::function<void()>& change);

   /// The manifest, for changing it inside edit().
   json::Object& edit_manifest();

   /// Changes the texts of the sources inside edit().
   void change_texts(const std::function<std::string(const std::string& source, const std::string& text)>& change);

   /// Takes a source's text as typed. Typing in one source is one step until end_typing().
   void type(const std::string& source, const std::string& text);
   void end_typing();

   /// Changes a setting of the manifest; nothing removes it.
   void set(const std::string& key, const std::optional<json::Value>& value, const std::string& label);

   /// Adds a source, a file on the disk or a new one. A new one is written when the project is saved.
   void add_source(const std::string& source);

   /// Takes a source out of the manifest. Its file stays.
   void remove_source(const std::string& source);

   /// A flag or variable to declare.
   struct Declaration
   {
      bool is_variable = false;
      std::string name = {};
      std::string source = {};
      std::string lifetime = {};
      std::string type = "u8";

      /// The lowest and highest value, or nothing for the type's own.
      std::optional<std::pair<int64_t, int64_t>> range = {};
   };

   /// Adds a declaration to the end of a source.
   /// @return the line added
   std::string declare(const Declaration& wanted, const ScriptLanguage& language, const ScriptOutline& outline);

   /// Gives a declaration another name wherever the sources declare or use it, and in the game's battle data. Labels
   /// and texts stay.
   /// @param engine  finds the engine folder, for opening the battle data
   /// @return how many places changed
   int rename(const std::string& old_name, const std::string& name, const ScriptLanguage& language,
              const ScriptOutline& outline, const EngineFinder& engine);
   ///@}

private:
   /// A file with what it held when it was last saved or opened, so a change that is taken back leaves it unchanged.
   struct Saved
   {
      std::optional<std::string> text;   ///< Nothing when that isn't known.

      /// Takes what a document holds when it has no unsaved changes.
      void note(const Document& document);
      bool is_changed(const Document& document) const;
   };

   /// A source the manifest lists or listed.
   struct Source
   {
      std::shared_ptr<Document> document;   ///< Null: its file is no text.
      int first_revision = 0;
      bool is_missing = false;              ///< Whether there was no file: without a change it has no text.
      Saved saved = {};

      bool has_text() const;
   };

   ScriptProject(std::shared_ptr<Document> manifest, std::shared_ptr<Workspace> workspace);

   /// Opens the sources the manifest names now, and lets go of those it doesn't name any more.
   void follow_manifest() const;
   void note_saved() const;
   Source open_source(const std::string& source) const;

   /// A source's document; throws DocumentError when it can't be changed.
   Document& document_of(const std::string& source) const;

   /// The manifest's document and the sources'.
   std::vector<Document*> documents() const;

   /// The document whose newest step is the newest of all (undo), or whose step was taken back last (redo); or null.
   Document* newest(bool forward) const;

   /// Renames a script, flag or variable in the battle data.
   /// @return the places that changed
   std::vector<std::string> follow_in_battle(ScriptOutline::Kind kind, const std::string& old,
                                             const std::string& name, const EngineFinder& engine);

   std::shared_ptr<Workspace> workspace_;
   std::shared_ptr<Document> manifest_;
   std::vector<std::shared_ptr<Document>> followers_;   ///< Files of other pages a rename here has changed.
   std::string label_;                                  ///< What the edit under way is called.

   /// @name Made of the documents when they changed
   ///@{
   mutable std::map<std::string, Source> known_;
   mutable std::optional<int> followed_revision_;   ///< The manifest's revision its sources were opened for.
   mutable Texts texts_;
   mutable Saved saved_manifest_;
   ///@}
};

} // namespace jasper
