/// @file
/// What the Scripts page does, for the comparison with the Python editor.
#include <memory>

#include "calls.h"
#include "errors.h"
#include "json/json_text.h"
#include "scripts/placeholder_edits.h"
#include "scripts/script_project.h"
#include "scripts/script_surroundings.h"
#include "scripts/script_words.h"

namespace jasper::probe
{

namespace
{

/// What was read for a manifest.
struct Read
{
   std::string path;
   ScriptProject project;
   ScriptSurroundings surroundings;
   ScriptCheck check;
};

/// The manifest asked last is kept, as reading it anew for every request takes too long.
const Read& read(const json::Object& request)
{
   static std::unique_ptr<Read> last;
   std::string path = request.text_or("path", "");

   if (!last || last->path != path)
   {
      ScriptProject project = ScriptProject::open(path);
      ScriptSurroundings surroundings(project.manifest(), path, request.text_or("engine", ""));
      ScriptCheck check = surroundings.check(project.manifest(), project.texts());
      last = std::make_unique<Read>(Read{path, std::move(project), std::move(surroundings), std::move(check)});
   }

   return *last;
}

json::Value outline_of(const ScriptCheck& check)
{
   json::Array items;

   for (size_t kind = 0; kind < ScriptOutline::kKinds.size(); kind++)
   {
      for (const ScriptOutline::Item& item : check.outline.items(static_cast<ScriptOutline::Kind>(kind)))
      {
         items.add(json::Array{ScriptOutline::kKinds[kind].word, item.name, item.file, item.line, item.detail});
      }
   }

   return json::Array{check.summary, items};
}

void change(ScriptProject& project, const Read& known, const std::string& call, const json::Object& request)
{
   /// The values a random variable is declared with.
   constexpr std::pair<int64_t, int64_t> kRange = {1, 9};

   const ScriptLanguage& language = known.surroundings.language();
   std::string old_name = request.text_or("old", "");
   std::string name = request.text_or("new", "");

   if (call == "rename")
   {
      project.rename(old_name, name, language, known.check.outline,
                     [&] { return std::filesystem::path(request.text_or("engine", "")); });
   }
   else if (call == "declare")
   {
      ScriptProject::Declaration wanted = {.is_variable = true, .name = name, .type = "u16", .range = kRange};
      wanted.source = request.text_or("source", "");
      wanted.lifetime = request.text_or("lifetime", "");
      project.declare(wanted, language, known.check.outline);
   }
   else if (call == "rename placeholder")
   {
      placeholder_edits::rename(project, old_name, name, known.surroundings);
   }
   else if (call == "remove placeholder")
   {
      placeholder_edits::remove(project, old_name, language);
   }
   else if (call == "move placeholder")
   {
      placeholder_edits::move(project, old_name, static_cast<int>(request.integer("step", 0)));
   }
   else if (call == "term")
   {
      placeholder_edits::set_term(project, name.empty() ? old_name : name, old_name, name, known.surroundings);
   }
   else
   {
      placeholder_edits::remove_term(project, old_name, language);
   }
}

} // namespace

json::Value use_scripts_page(const json::Object& request)
{
   const Read& known = read(request);
   std::string call = request.text_or("do", "");

   if (call == "outline")
   {
      return outline_of(known.check);
   }

   if (call == "complete")
   {
      ScriptWords words(known.surroundings.language());
      return json::Array::of(words.completions(request.text_or("text", ""), known.check));
   }

   // Each change starts from the files again.
   ScriptProject project = ScriptProject::open(known.path);
   change(project, known, call, request);
   json::Array texts;

   for (const std::string& source : project.sources())
   {
      texts.add(project.texts().at(source));
   }

   return json::Array{json::format_plain(project.manifest()), texts};
}

} // namespace jasper::probe
