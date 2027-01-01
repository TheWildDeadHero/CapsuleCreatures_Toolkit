/// @file
/// See script_project.h.
#include "scripts/script_project.h"

#include <algorithm>

#include "battles/structure/structure_words.h"
#include "collections.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "scripts/script_error.h"
#include "scripts/script_following.h"
#include "scripts/script_settings.h"
#include "scripts/script_uses.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

constexpr std::string_view kEnding = ".cscript";
constexpr int kNewStackDepth = 20;
constexpr const char* kNewSource = "main";
constexpr const char* kSources = "sources";
constexpr const char* kText = "text";   ///< A source document's key of its text.

/// The script a new source starts with.
constexpr const char* kExample =
   "\n"
   "flag example_seen;\n"
   "\n"
   "script example {\n"
   "    if !flag(example_seen) {\n"
   "        msgbox \"Hello!\";\n"
   "        set flag(example_seen);\n"
   "    }\n"
   "    close_msg;\n"
   "}\n";

std::string title_of(const std::string& name)
{
   return message("// ", name, ": scripts, flags and variables.\n");
}

void check_name(const std::string& name, const ScriptLanguage& language)
{
   if (!is_plain_identifier(name) || language.keywords.contains(name))
   {
      throw DocumentError(message(json::repr(name), " is not a valid name (letters, digits, _; not a keyword)"));
   }
}

void check_undeclared(const std::string& name, const ScriptOutline& outline)
{
   if (outline.find(name))
   {
      throw DocumentError(json::repr(name) + " is declared already");
   }
}

} // namespace

bool ScriptProject::Source::has_text() const
{
   return document != nullptr && (!is_missing || document->dirty() || document->revision() > first_revision);
}

ScriptProject::ScriptProject(std::shared_ptr<Document> manifest, std::shared_ptr<Workspace> workspace)
   : workspace_(std::move(workspace)), manifest_(std::move(manifest))
{
   manifest_->set_counts_order(true);
   follow_manifest();
}

void ScriptProject::Saved::note(const Document& document)
{
   if (!document.dirty())
   {
      text = document.is_text() ? document.file_text() : json::format_plain(document.data());
   }
}

bool ScriptProject::Saved::is_changed(const Document& document) const
{
   // A new file is unsaved without a step: its document says so, and nothing was noted for it.
   return document.dirty() &&
          text != (document.is_text() ? document.file_text() : json::format_plain(document.data()));
}

// -- files ------------------------------------------------------------------------------------------------------------

ScriptProject ScriptProject::open(const std::filesystem::path& file, std::shared_ptr<Workspace> workspace)
{
   if (workspace->find(file) == nullptr && !json::load(file).get("schema").is(ScriptSettings::kSchema))
   {
      throw DocumentError(message(file.filename().string(), " is not a scripts manifest (schema ",
                                  ScriptSettings::kSchema, ")"));
   }

   std::shared_ptr<Document> manifest = workspace->open(file, ScriptSettings::kSchema,
      [](const std::filesystem::path& path, std::string_view schema)
      {
         // The layout the engine's own tools write scripts in.
         constexpr json::Layout kLayout = {.indent = 2, .is_ascii = true};
         return Document::open_in_layout(path, schema, kLayout);
      });
   return {std::move(manifest), std::move(workspace)};
}

ScriptProject ScriptProject::create(const std::filesystem::path& file, std::shared_ptr<Workspace> workspace)
{
   std::filesystem::path path = full_path(file);

   if (is_there(path))
   {
      throw DocumentError(path.string() + " exists already");
   }

   std::string source = kNewSource + std::string(kEnding);
   std::filesystem::path place = path.parent_path() / source;

   if (!is_there(place))
   {
      write_text_file(place, title_of(kNewSource) + kExample);
   }

   json::Object manifest = {{"schema", ScriptSettings::kSchema}, {kSources, json::Array::of({source})},
                            {"stack_depth", kNewStackDepth}};
   write_text_file(path, json::format_plain(manifest) + "\n");
   return open(path, std::move(workspace));
}

ScriptProject::Source ScriptProject::open_source(const std::string& source) const
{
   std::filesystem::path place = file_of(source);

   if (std::shared_ptr<Document> open = workspace_->find(place))
   {
      return {open, open->revision()};
   }

   auto made = [&](std::string text)
   {
      return std::shared_ptr<Document>(Document::of_text(place, script_following::kSourceSchema, std::move(text)));
   };

   if (!is_there(place))
   {
      return {.document = made(""), .is_missing = true};
   }

   try
   {
      std::string text = read_text_file(place);
      return {.document = is_utf8(text) ? made(std::move(text)) : nullptr};
   }
   catch (const FileError&)
   {
      // Such a file is shown as unreadable, and never written.
      return {};
   }
}

void ScriptProject::note_saved() const
{
   saved_manifest_.note(*manifest_);

   for (auto& [source, found] : known_)
   {
      if (found.document != nullptr && !found.is_missing)
      {
         found.saved.note(*found.document);
      }
   }
}

void ScriptProject::follow_manifest() const
{
   if (followed_revision_ == manifest_->revision())
   {
      note_saved();
      return;
   }

   followed_revision_ = manifest_->revision();
   std::vector<std::string> listed = sources();

   for (const std::string& source : listed)
   {
      if (!known_.contains(source))
      {
         known_[source] = open_source(source);
      }
   }

   for (auto& [source, found] : known_)
   {
      if (found.document == nullptr)
      {
         continue;
      }

      if (contains(listed, source))
      {
         found.document = workspace_->adopt(found.document);
      }
      else
      {
         workspace_->forget(*found.document);
      }
   }

   note_saved();
}

const std::filesystem::path& ScriptProject::path() const
{
   return manifest_->path();
}

const json::Object& ScriptProject::manifest() const
{
   return manifest_->data();
}

const ScriptProject::Texts& ScriptProject::texts() const
{
   follow_manifest();
   Texts now;

   for (const std::string& source : sources())
   {
      if (const Source& found = known_.at(source); found.has_text())
      {
         now[source] = found.document->data().text_or(kText, "");
      }
   }

   // What an earlier call gave stays as it is until a text changes.
   if (now != texts_)
   {
      texts_ = std::move(now);
   }

   return texts_;
}

std::vector<std::string> ScriptProject::sources() const
{
   return manifest().texts(kSources);
}

std::filesystem::path ScriptProject::file_of(const std::string& source) const
{
   return path().parent_path() / source;
}

Document& ScriptProject::document_of(const std::string& source) const
{
   follow_manifest();

   if (!contains(sources(), source))
   {
      throw DocumentError(message(source, " is not a source"));
   }

   const std::shared_ptr<Document>& document = known_.at(source).document;

   if (document == nullptr)
   {
      throw DocumentError(message(source, " is not UTF-8 text; convert it before editing"));
   }

   return *document;
}

bool ScriptProject::is_unreadable(const std::string& source) const
{
   follow_manifest();
   auto found = known_.find(source);
   return found != known_.end() && found->second.document == nullptr;
}

bool ScriptProject::is_changed(const std::string& source) const
{
   follow_manifest();
   auto found = known_.find(source);
   return found != known_.end() && found->second.document != nullptr &&
          found->second.saved.is_changed(*found->second.document);
}

std::vector<Document*> ScriptProject::documents() const
{
   follow_manifest();
   std::vector<Document*> found = {manifest_.get()};

   for (const std::string& source : distinct(sources()))
   {
      if (Document* document = known_.at(source).document.get())
      {
         found.push_back(document);
      }
   }

   return found;
}

bool ScriptProject::dirty() const
{
   std::vector<std::string> all = sources();
   return std::ranges::any_of(all, [this](const std::string& source) { return is_changed(source); }) ||
          saved_manifest_.is_changed(*manifest_) ||
          std::ranges::any_of(followers_, [](const auto& document) { return document->dirty(); });
}

void ScriptProject::save()
{
   for (const std::string& source : distinct(sources()))
   {
      if (is_changed(source))
      {
         save(source);
      }
   }

   if (manifest_->dirty())
   {
      manifest_->save();
   }

   for (const std::shared_ptr<Document>& other : followers_)
   {
      if (other->dirty())
      {
         other->save();
      }
   }
}

void ScriptProject::save(const std::string& source)
{
   document_of(source).save();
   known_.at(source).is_missing = false;
}

// -- undo -------------------------------------------------------------------------------------------------------------

Document* ScriptProject::newest(bool forward) const
{
   Document* undone = nullptr;
   Document* redone = nullptr;

   for (Document* document : documents())
   {
      if (document->undo_number() && (undone == nullptr || document->undo_number() > undone->undo_number()))
      {
         undone = document;
      }

      if (document->redo_number() && (redone == nullptr || document->redo_number() < redone->redo_number()))
      {
         redone = document;
      }
   }

   if (!forward)
   {
      return undone;
   }

   // A step made after something was taken back leaves nothing to do again.
   bool is_over = undone != nullptr && redone != nullptr && undone->undo_number() > redone->redo_number();
   return is_over ? nullptr : redone;
}

std::optional<std::string> ScriptProject::undo_label() const
{
   const Document* document = newest(false);
   return document != nullptr ? document->undo_label() : std::nullopt;
}

std::optional<std::string> ScriptProject::redo_label() const
{
   const Document* document = newest(true);
   return document != nullptr ? document->redo_label() : std::nullopt;
}

void ScriptProject::undo()
{
   if (Document* document = newest(false))
   {
      document->undo();
      end_typing();
   }
}

void ScriptProject::redo()
{
   if (Document* document = newest(true))
   {
      document->redo();
      end_typing();
   }
}

// -- changes ----------------------------------------------------------------------------------------------------------

void ScriptProject::edit(const std::string& label, const std::function<void()>& change)
{
   end_typing();
   label_ = label;
   EditGroup::run([&] { manifest_->edit(label, change); });
}

json::Object& ScriptProject::edit_manifest()
{
   return manifest_->edit_data();
}

void ScriptProject::change_texts(
   const std::function<std::string(const std::string& source, const std::string& text)>& change)
{
   // The texts are kept apart: each edit of a document makes them anew.
   Texts before = texts();

   for (const auto& [source, text] : before)
   {
      Document& document = document_of(source);
      document.edit(label_, [&] { document.edit_data().set(kText, change(source, text)); });
   }
}

void ScriptProject::type(const std::string& source, const std::string& text)
{
   if (is_unreadable(source))
   {
      return;
   }

   Document& document = document_of(source);

   if (document.data().get(kText).is(text))
   {
      return;
   }

   for (Document* other : documents())
   {
      if (other != &document)
      {
         other->end_typing();
      }
   }

   document.edit_typed("typing in " + std::filesystem::path(source).filename().string(),
                       [&] { document.edit_data().set(kText, text); });
}

void ScriptProject::end_typing()
{
   std::ranges::for_each(documents(), &Document::end_typing);
}

void ScriptProject::set(const std::string& key, const std::optional<json::Value>& value, const std::string& label)
{
   edit(label, [&]
   {
      if (value)
      {
         edit_manifest().set(key, *value);
      }
      else
      {
         edit_manifest().remove(key);
      }
   });
}

void ScriptProject::add_source(const std::string& source)
{
   if (!source.ends_with(kEnding))
   {
      throw DocumentError(message("script sources end in ", kEnding));
   }

   if (contains(sources(), source))
   {
      throw DocumentError(source + " is a source already");
   }

   if (is_there(file_of(source)) && !is_utf8(read_text_file(file_of(source))))
   {
      throw DocumentError(source + " is not UTF-8 text");
   }

   // One that was listed before is read again.
   known_.erase(source);
   edit("add source", [&] { edit_manifest().array_or_new(kSources).add(source); });
   follow_manifest();

   if (const Source& made = known_.at(source); made.is_missing)
   {
      made.document->edit_data().set(kText, title_of(std::filesystem::path(source).stem().string()));
      made.document->mark_unsaved();
   }
}

void ScriptProject::remove_source(const std::string& source)
{
   edit("remove source", [&]
   {
      std::vector<std::string> kept = sources();
      std::erase(kept, source);
      edit_manifest().set(kSources, json::Array::of(kept));
   });
}

// -- declarations -----------------------------------------------------------------------------------------------------

std::string ScriptProject::declare(const Declaration& wanted, const ScriptLanguage& language,
                                   const ScriptOutline& outline)
{
   check_name(wanted.name, language);
   check_undeclared(wanted.name, outline);
   std::string line;

   if (wanted.is_variable)
   {
      std::string range = wanted.range ? message(" ", wanted.range->first, "..", wanted.range->second) : "";
      line = message("var ", wanted.name, " : ", wanted.type, " ", wanted.lifetime, range, ";");
   }
   else
   {
      // The first lifetime lasts for good; a flag without one has it.
      bool is_permanent = wanted.lifetime == language.lifetimes.front();
      line = message("flag ", wanted.name, is_permanent ? "" : " : " + wanted.lifetime, ";");
   }

   edit("declare " + wanted.name, [&]
   {
      Document& document = document_of(wanted.source);
      document.edit(label_, [&]
      {
         std::string text = document.data().text_or(kText, "");
         text += text.empty() || text.ends_with('\n') ? "" : "\n";
         document.edit_data().set(kText, text + line + "\n");
      });
   });

   return line;
}

int ScriptProject::rename(const std::string& old_name, const std::string& name, const ScriptLanguage& language,
                          const ScriptOutline& outline, const EngineFinder& engine)
{
   check_name(name, language);
   auto found = outline.find(old_name);

   if (!found || found->first == ScriptOutline::Kind::Map)
   {
      throw DocumentError(json::repr(old_name) + " is not a declared script, flag, variable, constant or native");
   }

   check_undeclared(name, outline);
   int count = 0;

   edit("rename " + old_name, [&]
   {
      change_texts([&](const std::string& source, const std::string& text)
      {
         std::vector<ScriptToken> uses;

         try
         {
            std::vector<ScriptToken> tokens = script_lexer::tokens(text, source, language.keywords);

            for (size_t place : script_uses::places_of(old_name, tokens))
            {
               uses.push_back(tokens[place]);
            }
         }
         catch (const ScriptError& e)
         {
            throw DocumentError(message("fix the syntax error first: ", e.what()));
         }

         count += static_cast<int>(uses.size());
         return script_uses::replaced(uses, old_name, name, text);
      });

      count += count_of(follow_in_battle(found->first, old_name, name, engine));
   });

   return count;
}

std::vector<std::string> ScriptProject::follow_in_battle(ScriptOutline::Kind kind, const std::string& old,
                                                         const std::string& name, const EngineFinder& engine)
{
   static const std::map<ScriptOutline::Kind, const char*> kFollowed = {
      {ScriptOutline::Kind::Script, "script"}, {ScriptOutline::Kind::Flag, "flag"},
      {ScriptOutline::Kind::Variable, "var"},
   };
   const std::string* battle_file = manifest().text("battle");
   auto word = kFollowed.find(kind);

   if (word == kFollowed.end() || battle_file == nullptr || !is_there(path().parent_path() / *battle_file))
   {
      return {};
   }

   try
   {
      battle_edits::BattleProject battle(path().parent_path() / *battle_file, workspace_, engine);
      auto follow = [&](const battle_edits::NewName& new_name)
      {
         battle_edits::LiveData data = battle.live();
         return kind == ScriptOutline::Kind::Script
                   ? battle_edits::structure_words::follow_script(data, old, new_name)
                   : battle_edits::structure_words::follow_game_name(data, word->second, old, new_name);
      };
      std::vector<std::string> places = follow(std::nullopt);

      if (!places.empty())
      {
         std::shared_ptr<Document> structure = workspace_->find(battle.structure().path());
         structure->edit(message("Follow the scripts' rename of ", old), [&] { follow(name); });
         followers_.push_back(std::move(structure));
      }

      return places;
   }
   catch (const DocumentError&)
   {
      // The Battle page reports data that cannot be opened.
      return {};
   }
}

} // namespace jasper
