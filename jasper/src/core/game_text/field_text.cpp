/// @file
/// See field_text.h.
#include "game_text/field_text.h"

#include <algorithm>

#include "compilers/assets/asset_input.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

std::optional<FieldText> FieldText::of(const json::Object& manifest, std::shared_ptr<const CodePage> page)
{
   if (!manifest.contains("placeholders"))
   {
      return std::nullopt;
   }

   const json::Object* declared = manifest.child("placeholders");

   if (declared == nullptr)
   {
      throw ManifestError("placeholders: an object of name -> binding");
   }

   FieldText field = {std::move(page), {}, {}, terms_of(manifest)};
   field.placeholders = text_format::field_placeholders(declared->keys());

   for (const auto& [name, binding] : *declared)
   {
      if (const json::Object* given = binding.object(); given != nullptr && given->contains("term"))
      {
         field.term_codes[field.placeholders.at(name)] = codes_of_term(field.terms, given->get("term"),
                                                                       given->get("form", kOneForm), *field.page,
                                                                       message("placeholder {", name, "}"));
      }
   }

   return field;
}

std::optional<FieldText> FieldText::load(const std::filesystem::path& file, std::shared_ptr<const CodePage> page)
{
   json::Value manifest = asset_input::read_json(file, "cannot read " + file.string());
   return manifest.object() != nullptr ? of(*manifest.object(), std::move(page)) : std::nullopt;
}

CodePage::Codes FieldText::encode(const json::Value& value, const std::string& where) const
{
   return page->encode(value, where, TextMarkup::field(placeholders, terms));
}

int FieldText::cells(const CodePage::Codes& codes) const
{
   std::map<int, int> width_of;

   for (const auto& [name, width] : widths)
   {
      if (auto found = placeholders.find(name); found != placeholders.end())
      {
         width_of.emplace(found->second, width);
      }
   }

   int cells = 0;
   auto end = std::find(codes.begin(), codes.end(), text_format::kEnd);

   for (auto at = codes.begin(); at < end; ++at)
   {
      if (*at == text_format::kPlaceholder || *at == text_format::kControl)
      {
         bool is_text = *at == text_format::kPlaceholder;
         ++at;

         if (auto width = at < end ? width_of.find(*at) : width_of.end(); is_text && width != width_of.end())
         {
            cells += width->second;
         }
      }
      else if (*at <= text_format::kMaxGlyphCode)
      {
         cells++;
      }
   }

   return cells;
}

json::Object terms_of(const json::Object& manifest)
{
   const json::Value& terms = manifest.get("terms");
   auto is_term = [](const json::Object::Entry& entry)
   {
      const json::Object* forms = entry.second.object();
      return entry.second.text() != nullptr || (forms != nullptr && forms->text(kOneForm) != nullptr);
   };

   if (terms.is_null())
   {
      return {};
   }

   if (terms.object() == nullptr || !std::all_of(terms.object()->begin(), terms.object()->end(), is_term))
   {
      throw ManifestError("terms: an object of concept -> \"text\" or {\"one\": text, \"many\": text}");
   }

   return *terms.object();
}

CodePage::Codes codes_of_term(const json::Object& terms, const json::Value& term, const json::Value& form,
                              const CodePage& page, const std::string& where)
{
   const json::Value* entry = term.text() != nullptr ? terms.find(*term.text()) : nullptr;

   if (entry == nullptr)
   {
      std::string known = join(terms.keys(), ", ");
      throw ManifestError(message(where, ": term names a concept of \"terms\" (", known.empty() ? "none" : known, ")"));
   }

   if (!form.is(kOneForm) && !form.is(kManyForm))
   {
      throw ManifestError(message(where, ": form is ", kOneForm, " or ", kManyForm));
   }

   // A term given as a plain text has one form.
   const std::string* text = entry->object() != nullptr ? entry->object()->text(*form.text())
                             : form.is(kOneForm)        ? entry->text()
                                                        : nullptr;

   if (text == nullptr)
   {
      throw ManifestError(message(where, ": term ", json::repr(term), " has no ", json::repr(form), " form"));
   }

   CodePage::Codes codes = page.encode(*text, where, std::nullopt);
   codes.pop_back();

   if (codes.size() > kMaxPlaceholderCodes)
   {
      throw ManifestError(message(where, ": the term's text is longer than ", kMaxPlaceholderCodes, " characters"));
   }

   return codes;
}

} // namespace jasper
