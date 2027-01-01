/// @file
/// See script_following.h.
#include "scripts/script_following.h"

#include <algorithm>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "scripts/script_error.h"
#include "scripts/script_lexer.h"
#include "scripts/script_uses.h"
#include "text.h"

namespace jasper::script_following
{

namespace
{

constexpr const char* kSources = "sources";
constexpr const char* kText = "text";
constexpr const char* kEnd = ";";

/// Tokens from a statement's first word to the name it takes.
constexpr size_t kNameAhead = 2;

/// A piece of a source and what replaces it.
struct Replacement
{
   size_t start;
   size_t length;
   const std::string* text;

   bool operator<(const Replacement& other) const
   {
      return start < other.start;
   }
};

/// The place of the word after a mark, in the statement that goes on at a place.
std::optional<size_t> after_mark(const std::vector<ScriptToken>& tokens, size_t place, const std::string& mark)
{
   for (; place + 1 < tokens.size() && tokens[place].text != kEnd; place++)
   {
      if (tokens[place].kind == ScriptToken::Kind::Name && tokens[place].text == mark)
      {
         return place + 1;
      }
   }

   return std::nullopt;
}

/// Where the statements name something.
std::vector<size_t> names_in(const std::vector<ScriptToken>& tokens, const StatementName& where)
{
   std::vector<size_t> found;

   for (size_t i = 0; i + kNameAhead < tokens.size(); i++)
   {
      if (tokens[i].kind != ScriptToken::Kind::Name || tokens[i].text != where.word ||
          !contains(where.kinds, tokens[i + 1].text))
      {
         continue;
      }

      std::optional<size_t> place = where.mark ? after_mark(tokens, i + kNameAhead, *where.mark)
                                    : std::optional(i + kNameAhead);

      if (place)
      {
         found.push_back(*place);
      }
   }

   return found;
}

std::string renamed_source(const std::string& source, const std::string& text, const std::set<std::string>& keywords,
                           const StatementName& where, const Renamed& name, const std::vector<Renamed>& identifiers)
{
   std::vector<ScriptToken> tokens;

   try
   {
      tokens = script_lexer::tokens(text, source, keywords);
   }
   catch (const ScriptError& e)
   {
      throw DocumentError(message("fix the syntax error first: ", e.what()));
   }

   script_uses::Places places(text);
   std::vector<Replacement> changes;

   for (size_t i : names_in(tokens, where))
   {
      if (tokens[i].text == name.first)
      {
         changes.push_back({places.of(tokens[i]), name.first.size(), &name.second});
      }
   }

   for (const auto& [old, now] : identifiers)
   {
      for (size_t i : script_uses::places_of(old, tokens))
      {
         changes.push_back({places.of(tokens[i]), old.size(), &now});
      }
   }

   std::ranges::sort(changes, std::less());
   std::string made;
   size_t last = 0;

   for (const Replacement& change : changes)
   {
      made.append(text, last, change.start - last);
      made.append(*change.text);
      last = change.start + change.length;
   }

   return made.append(text, last);
}

int changed_lines(const std::string& before, const std::string& after)
{
   std::vector<std::string> old = split(before, '\n');
   std::vector<std::string> now = split(after, '\n');
   int count = 0;

   for (size_t i = 0; i < std::min(old.size(), now.size()); i++)
   {
      count += old[i] != now[i] ? 1 : 0;
   }

   return count;
}

std::vector<std::string> sources_of(const std::filesystem::path& manifest, const Workspace& workspace)
{
   std::shared_ptr<Document> open = workspace.find(real_path(manifest));
   return distinct(open ? open->data().texts(kSources) : json::load(manifest).texts(kSources));
}

/// A source's document, or null when it can't be read.
std::shared_ptr<Document> source_document(const std::filesystem::path& file, Workspace& workspace)
{
   try
   {
      return workspace.open(file, kSourceSchema, [](const std::filesystem::path& path, std::string_view schema)
      {
         return Document::of_text(path, schema, read_text_file(path));
      });
   }
   catch (const StudioError&)
   {
      return nullptr;   // The Scripts page says so.
   }
}

} // namespace

ScriptFollowing follow(const std::filesystem::path& manifest, Workspace& workspace,
                       const std::set<std::string>& keywords, const StatementName& where, const Renamed& name,
                       const std::vector<Renamed>& identifiers)
{
   std::vector<std::string> sources;

   try
   {
      sources = sources_of(manifest, workspace);
   }
   catch (const StudioError&)
   {
      return {};
   }

   struct Change
   {
      std::shared_ptr<Document> document;
      std::string text;
   };
   std::vector<Change> changes;
   ScriptFollowing done;

   for (const std::string& source : sources)
   {
      if (std::shared_ptr<Document> document = source_document(manifest.parent_path() / source, workspace))
      {
         std::string before = document->data().text_or(kText, "");
         std::string after = renamed_source(source, before, keywords, where, name, identifiers);

         if (before != after)
         {
            done.places.push_back(message(source, " (", changed_lines(before, after), ")"));
            done.documents.push_back(document);
            changes.push_back({document, std::move(after)});
         }
      }
   }

   EditGroup::run([&]
   {
      for (const Change& change : changes)
      {
         change.document->edit("Rename " + name.first, [&]
         {
            change.document->edit_data().set(kText, change.text);
         });
      }
   });

   return done;
}

} // namespace jasper::script_following
