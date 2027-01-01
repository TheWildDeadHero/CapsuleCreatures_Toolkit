/// @file
/// See placeholder_edits.h.
#include "scripts/placeholder_edits.h"

#include <algorithm>
#include <functional>
#include <set>

#include "errors.h"
#include "game_text/text_format.h"
#include "json/json_text.h"
#include "scripts/script_characters.h"
#include "scripts/script_lexer.h"
#include "scripts/script_uses.h"
#include "text.h"

namespace jasper::placeholder_edits
{

namespace
{

constexpr const char* kPlaceholders = "placeholders";
constexpr const char* kTerms = "terms";

const char* key_of(Kind kind)
{
   return ScriptPlaceholders::kKinds.at(static_cast<size_t>(kind));
}

json::Object section(const ScriptProject& project, const char* key)
{
   const json::Object* found = project.manifest().child(key);
   return found != nullptr ? *found : json::Object();
}

/// A name as the texts write it.
std::string braced(const std::string& name)
{
   return "{" + name + "}";
}

// -- the texts in the sources -----------------------------------------------------------------------------------------

/// A quoted text of a source, as the source writes it.
struct Literal
{
   int line;
   size_t start;    ///< In bytes.
   size_t length;   ///< The quotes included.
};

/// The length of a quoted text in a source; its lexer has read it, so it is closed.
size_t length_of(const std::string& source, size_t start)
{
   constexpr size_t kEscaped = 2;
   size_t at = start + 1;

   while (at < source.size() && source[at] != '"')
   {
      at += source[at] == '\\' ? kEscaped : 1;
   }

   return std::min(at + 1, source.size()) - start;
}

/// The quoted texts of a source, or none when it can't be read as a script.
std::vector<Literal> literals_in(const std::string& source, const ScriptLanguage& language)
{
   std::vector<ScriptToken> tokens;
   std::vector<Literal> found;

   try
   {
      tokens = script_lexer::tokens(source, "", language.keywords);
   }
   catch (const ScriptError&)
   {
      return found;
   }

   script_uses::Places places(source);

   for (const ScriptToken& token : tokens)
   {
      size_t start = token.kind == ScriptToken::Kind::Text ? places.of(token) : source.size();

      if (start < source.size() && source[start] == '"')
      {
         found.push_back({token.line, start, length_of(source, start)});
      }
   }

   return found;
}

/// A quoted text and its place in words.
struct PlacedText
{
   std::string place;
   std::string text;
};

/// The quoted texts of all sources.
std::vector<PlacedText> texts_of(const ScriptProject& project, const ScriptLanguage& language)
{
   std::vector<PlacedText> found;

   for (const std::string& source : project.sources())
   {
      auto text = project.texts().find(source);

      if (text == project.texts().end())
      {
         continue;
      }

      for (const Literal& literal : literals_in(text->second, language))
      {
         found.push_back({message(source, " line ", literal.line), text->second.substr(literal.start, literal.length)});
      }
   }

   return found;
}

/// The terms a text names: "{@concept}" or "{@concept:many}".
std::set<std::string> terms_in(const std::string& text)
{
   constexpr std::string_view kStart = "{@";
   std::set<std::string> found;

   for (size_t at = text.find(kStart); at != std::string::npos; at = text.find(kStart, at + 1))
   {
      size_t end = text.find('}', at);

      if (end == std::string::npos)
      {
         break;
      }

      size_t name = at + kStart.size();
      auto [concept_name, form] = split_once(std::string_view(text).substr(name, end - name), ':');
      bool has_form = concept_name.size() < end - name;
      bool is_form = !form.empty() && std::ranges::all_of(form, [](char c) { return c >= 'a' && c <= 'z'; });

      if (text_format::is_name(concept_name) && (!has_form || is_form))
      {
         found.insert(concept_name);
      }
   }

   return found;
}

/// The places of the texts that fulfil a condition.
std::vector<std::string> places_with(const ScriptProject& project, const ScriptLanguage& language,
                                     const std::function<bool(const std::string&)>& condition)
{
   std::vector<std::string> places;

   for (const PlacedText& literal : texts_of(project, language))
   {
      if (condition(literal.text))
      {
         places.push_back(literal.place);
      }
   }

   return places;
}

std::string with_all_replaced(std::string text, const std::string& old_part, const std::string& part)
{
   for (size_t at = text.find(old_part); at != std::string::npos; at = text.find(old_part, at + part.size()))
   {
      text.replace(at, old_part.size(), part);
   }

   return text;
}

ScriptPlaceholders compiled(const ScriptProject& project, const ScriptSurroundings& surroundings)
{
   return ScriptPlaceholders(project.manifest(), surroundings.page(),
                             surroundings.record(project.manifest()));
}

// -- changing ---------------------------------------------------------------------------------------------------------

/// Runs a change of the manifest. One that makes right placeholders wrong is refused.
void change(ScriptProject& project, const std::string& label, const ScriptSurroundings& surroundings,
            const std::function<void(json::Object& manifest)>& work)
{
   bool was_right = !problem(project, surroundings);

   project.edit(label, [&]
   {
      work(project.edit_manifest());

      if (std::optional<std::string> found = was_right ? problem(project, surroundings) : std::nullopt)
      {
         throw DocumentError(*found);
      }
   });
}

void require(const ScriptProject& project, const std::string& name)
{
   if (!section(project, kPlaceholders).contains(name))
   {
      throw DocumentError("no placeholder " + braced(name));
   }
}

std::string new_name(const ScriptProject& project, const std::string& given)
{
   std::string name = trimmed(given);

   if (name.empty())
   {
      throw DocumentError("placeholder names can't be empty");
   }

   if (section(project, kPlaceholders).contains(name))
   {
      throw DocumentError("there is already a placeholder " + braced(name));
   }

   return name;
}

} // namespace

// -- reading ----------------------------------------------------------------------------------------------------------

bool has_markup(const ScriptProject& project)
{
   return project.manifest().contains(kPlaceholders);
}

std::optional<std::string> problem(const ScriptProject& project, const ScriptSurroundings& surroundings)
{
   try
   {
      compiled(project, surroundings);
      return std::nullopt;
   }
   catch (const StudioError& e)
   {
      return e.what();
   }
}

std::vector<Row> rows(const ScriptProject& project, const ScriptSurroundings& surroundings)
{
   std::map<std::string, int> widths;
   std::vector<PlacedText> texts = texts_of(project, surroundings.language());
   std::vector<Row> found;

   try
   {
      ScriptPlaceholders placeholders = compiled(project, surroundings);
      widths = placeholders.field() ? placeholders.field()->widths : widths;
   }
   catch (const StudioError&)
   {
      // The panel shows what is wrong below the list.
   }

   for (const auto& [name, value] : section(project, kPlaceholders))
   {
      Row row = {.name = name, .kind = {}, .value = {}, .extra = {}, .cells = {}, .uses = 0};
      row.extra = value.object() != nullptr ? *value.object() : json::Object();

      for (size_t kind = 0; kind < ScriptPlaceholders::kKinds.size() && !row.kind; kind++)
      {
         if (const json::Value* bound = row.extra.find(ScriptPlaceholders::kKinds[kind]))
         {
            row.kind = static_cast<Kind>(kind);
            row.value = *bound;
         }
      }

      if (row.kind)
      {
         row.extra.remove(key_of(*row.kind));
      }

      auto width = widths.find(name);
      row.cells = width != widths.end() ? std::optional(width->second) : std::nullopt;
      row.uses = static_cast<int>(std::ranges::count_if(texts, [&](const PlacedText& literal)
      {
         return literal.text.find(braced(name)) != std::string::npos;
      }));
      found.push_back(std::move(row));
   }

   return found;
}

std::vector<TermRow> term_rows(const ScriptProject& project, const ScriptLanguage& language)
{
   std::vector<PlacedText> texts = texts_of(project, language);
   json::Object bindings = section(project, kPlaceholders);
   std::vector<TermRow> found;

   for (const auto& [concept_name, value] : section(project, kTerms))
   {
      const json::Object* forms = value.object();
      TermRow row = {concept_name, "", "", {}, 0};
      row.word = value.text() != nullptr ? *value.text()
                 : forms != nullptr      ? forms->text_or(ScriptPlaceholders::kOneForm, "")
                                         : "";
      row.plural = forms != nullptr ? forms->text_or(ScriptPlaceholders::kManyForm, "") : "";

      for (const auto& [name, binding] : bindings)
      {
         if (binding.object() != nullptr && binding.object()->get(key_of(Kind::Term)).is(concept_name))
         {
            row.bindings.push_back(name);
         }
      }

      row.uses = static_cast<int>(std::ranges::count_if(texts, [&](const PlacedText& literal)
      {
         return terms_in(literal.text).contains(concept_name);
      }));
      found.push_back(std::move(row));
   }

   return found;
}

// -- placeholders -----------------------------------------------------------------------------------------------------

void set_markup(ScriptProject& project, bool is_on)
{
   json::Object bindings = section(project, kPlaceholders);

   if (!is_on && !bindings.empty())
   {
      throw DocumentError("remove the placeholders first (field texts use markup while they exist)");
   }

   project.set(kPlaceholders, is_on ? std::optional<json::Value>(bindings) : std::nullopt, "markup");
}

void add(ScriptProject& project, const std::string& name, const ScriptSurroundings& surroundings)
{
   std::string added = new_name(project, name);

   change(project, "add placeholder", surroundings, [&](json::Object& manifest)
   {
      manifest.child_or_new(kPlaceholders)
         .set(added, json::Object{{key_of(Kind::Name), ScriptPlaceholders::kMaxCodes}});
   });
}

void bind(ScriptProject& project, const std::string& name, Kind kind, const json::Value& value,
          const json::Object& extra, const ScriptSurroundings& surroundings)
{
   require(project, name);
   const char* allowed = ScriptPlaceholders::extra_key(kind);
   json::Object binding = {{key_of(kind), value}};

   for (const auto& [key, extra_value] : extra)
   {
      if (allowed == nullptr || key != allowed)
      {
         throw DocumentError(message("a ", key_of(kind), " binding takes ",
                                     allowed != nullptr ? allowed : "no other keys", ", got ", json::repr(key)));
      }

      binding.set(key, extra_value);
   }

   change(project, "placeholder", surroundings, [&](json::Object& manifest)
   {
      manifest.child_or_new(kPlaceholders).set(name, binding);
   });
}

void rename(ScriptProject& project, const std::string& old_name, const std::string& name,
            const ScriptSurroundings& surroundings)
{
   require(project, old_name);
   std::string renamed = new_name(project, name);

   change(project, "rename placeholder", surroundings, [&](json::Object& manifest)
   {
      manifest.child_or_new(kPlaceholders).rename(old_name, renamed);

      project.change_texts([&](const std::string&, const std::string& source)
      {
         std::vector<Literal> literals = literals_in(source, surroundings.language());
         std::string text = source;

         // From the end, so the places before stay right.
         for (auto literal = literals.rbegin(); literal != literals.rend(); ++literal)
         {
            std::string quoted = source.substr(literal->start, literal->length);
            text.replace(literal->start, literal->length, with_all_replaced(quoted, braced(old_name), braced(renamed)));
         }

         return text;
      });
   });
}

void remove(ScriptProject& project, const std::string& name, const ScriptLanguage& language)
{
   require(project, name);
   std::vector<std::string> used = places_with(project, language, [&](const std::string& text)
   {
      return text.find(braced(name)) != std::string::npos;
   });

   if (!used.empty())
   {
      throw DocumentError(message(braced(name), " is still used: ", join(used, ", ")));
   }

   project.edit("remove placeholder", [&] { project.edit_manifest().child_or_new(kPlaceholders).remove(name); });
}

void move(ScriptProject& project, const std::string& name, int step)
{
   require(project, name);
   json::Object bindings = section(project, kPlaceholders);
   std::vector<std::string> names = bindings.keys();
   int from = index_of(names, name);
   int place = from + step;

   if (place < 0 || place >= static_cast<int>(names.size()))
   {
      return;
   }

   std::swap(names[static_cast<size_t>(from)], names[static_cast<size_t>(place)]);
   json::Object ordered;

   for (const std::string& key : names)
   {
      ordered.set(key, bindings.get(key));
   }

   project.set(kPlaceholders, std::move(ordered), "move placeholder");
}

// -- terms ------------------------------------------------------------------------------------------------------------

void set_term(ScriptProject& project, const std::string& concept_name, const std::string& word,
              const std::string& plural, const ScriptSurroundings& surroundings)
{
   std::string name = trimmed(concept_name);

   if (!text_format::is_name(name))
   {
      throw DocumentError("a concept is a lower-case identifier, got " + json::repr(concept_name));
   }

   if (word.empty())
   {
      throw DocumentError("a term needs its word");
   }

   change(project, "term", surroundings, [&](json::Object& manifest)
   {
      json::Object forms = {{ScriptPlaceholders::kOneForm, word}, {ScriptPlaceholders::kManyForm, plural}};
      manifest.child_or_new(kTerms).set(name, plural.empty() ? json::Value(word) : json::Value(forms));
   });
}

void remove_term(ScriptProject& project, const std::string& concept_name, const ScriptLanguage& language)
{
   std::vector<TermRow> terms = term_rows(project, language);
   auto row = std::ranges::find(terms, concept_name, &TermRow::concept_name);

   if (row == terms.end())
   {
      throw DocumentError("no term " + json::repr(concept_name));
   }

   std::vector<std::string> used;

   for (const std::string& name : row->bindings)
   {
      used.push_back("placeholder " + braced(name));
   }

   std::vector<std::string> places = places_with(project, language, [&](const std::string& text)
   {
      return terms_in(text).contains(concept_name);
   });
   used.insert(used.end(), places.begin(), places.end());

   if (!used.empty())
   {
      throw DocumentError(message("term ", json::repr(concept_name), " is still used: ", join(used, ", ")));
   }

   project.edit("remove term", [&]
   {
      json::Object& manifest = project.edit_manifest();
      json::Object& terms_left = manifest.child_or_new(kTerms);
      terms_left.remove(concept_name);

      if (terms_left.empty())
      {
         manifest.remove(kTerms);
      }
   });
}

} // namespace jasper::placeholder_edits
