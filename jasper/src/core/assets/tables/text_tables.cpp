/// @file
/// See text_tables.h.
#include "assets/tables/text_tables.h"

#include <algorithm>
#include <cctype>

#include "assets/tables/asset_tables.h"
#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/asset_input.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::text_tables
{

const std::vector<std::string> kWrapModes = {asset_expansion::kWrapOriginal, asset_expansion::kWrapAuto};

namespace
{

/// @name Keys of a table and of its texts
///@{
constexpr const char* kTexts = "texts";
constexpr const char* kText = "text";
constexpr const char* kWrap = "wrap";
constexpr const char* kFont = "font";
constexpr const char* kBox = "box";
constexpr const char* kWidth = "width";
constexpr const char* kLines = "lines";
///@}

/// The mode of a text that names none.
constexpr const char* kUsualWrap = asset_expansion::kWrapAuto;

DocumentError no_text(const std::string& key)
{
   return DocumentError(message("the table has no text ", json::repr(key)));
}

std::optional<Row> row_of(const std::string& key, const json::Value& value)
{
   if (const std::string* text = value.text())
   {
      return Row{key, *text, kUsualWrap, std::nullopt, false};
   }

   const json::Object* settings = value.object();

   if (settings == nullptr)
   {
      return std::nullopt;
   }

   const std::string* font = settings->text(kFont);
   return Row{key, json::words(settings->get(kText, "")), json::words(settings->get(kWrap, kUsualWrap)),
              font != nullptr ? std::optional(*font) : std::nullopt,
              settings->contains(kWrap) || settings->contains(kFont)};
}

/// The texts of a table that has a key.
json::Object& texts_with(Document& table, const std::string& key)
{
   json::Object* texts = table.edit_data().edit_child(kTexts);

   if (texts == nullptr || !texts->contains(key))
   {
      throw no_text(key);
   }

   return *texts;
}

/// The settings of a text; one that is only a text becomes an object.
json::Object& settings_of(json::Object& texts, const std::string& key)
{
   if (texts.child(key) == nullptr)
   {
      json::Value text = texts.get(key);
      texts.set(key, json::Object{{kText, text}});
   }

   return *texts.edit_child(key);
}

void check_key(const std::string& key)
{
   try
   {
      asset_input::key_of(key, "asset");
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

void refuse_taken(const json::Object& texts, const std::string& key, const TakenKeys& taken)
{
   if (texts.contains(key) || contains(taken, key))
   {
      throw DocumentError(message("there is a text ", json::repr(key), " already"));
   }
}

/// A table the compiler refuses is no change to keep.
void check(const Document& table)
{
   try
   {
      asset_expansion::table_texts(table.data(), table.path());
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

bool is_language_code(const std::string& text)
{
   auto is_letter_or_digit = [](char c) { return std::isalnum(static_cast<unsigned char>(c)) != 0; };
   return !text.empty() && is_letter_or_digit(text.front()) && std::ranges::all_of(text, [&](char c)
   {
      return is_letter_or_digit(c) || c == '-' || c == '_';
   });
}

} // namespace

std::vector<Row> rows(const Document& table)
{
   std::vector<Row> found;

   if (const json::Object* texts = table.data().child(kTexts))
   {
      for (const auto& [key, value] : *texts)
      {
         if (std::optional<Row> row = row_of(key, value))
         {
            found.push_back(std::move(*row));
         }
      }
   }

   return found;
}

Row row(const Document& table, const std::string& key)
{
   const json::Object* texts = table.data().child(kTexts);
   std::optional<Row> found = texts != nullptr && texts->contains(key) ? row_of(key, texts->get(key)) : std::nullopt;

   if (!found)
   {
      throw no_text(key);
   }

   return *found;
}

std::vector<std::string> fonts(const Document& table)
{
   const json::Object* named = table.data().child("fonts");
   return named != nullptr ? named->keys() : std::vector<std::string>();
}

std::optional<Box> box(const Document& table)
{
   const json::Object* given = table.data().child(kBox);

   if (given == nullptr || given->empty())
   {
      return std::nullopt;
   }

   const std::string* font = given->text(kFont);
   return Box{font != nullptr ? std::optional(*font) : std::nullopt, given->integer(kWidth, 0),
              given->integer(kLines, 0)};
}

std::optional<std::filesystem::path> font_path(const Document& table, const std::optional<std::string>& name)
{
   const json::Object* named = table.data().child("fonts");
   const std::string* relative = name && named != nullptr ? named->text(*name) : nullptr;
   return relative != nullptr ? std::optional(real_path(table.path().parent_path() / *relative)) : std::nullopt;
}

void set_text(Document& table, const std::string& key, const std::string& text)
{
   json::Object& texts = texts_with(table, key);

   if (json::Object* settings = texts.edit_child(key))
   {
      settings->set(kText, text);
   }
   else
   {
      texts.set(key, text);
   }

   check(table);
}

void set_wrap(Document& table, const std::string& key, const std::string& wrap)
{
   if (!contains(kWrapModes, wrap))
   {
      throw DocumentError(message("wrap is one of ", join(kWrapModes, ", ")));
   }

   json::Object& texts = texts_with(table, key);

   if (texts.child(key) != nullptr || wrap != kUsualWrap)
   {
      settings_of(texts, key).set(kWrap, wrap);
      check(table);
   }
}

void set_font(Document& table, const std::string& key, const std::optional<std::string>& font)
{
   json::Object& texts = texts_with(table, key);

   if (texts.child(key) == nullptr && !font)
   {
      return;
   }

   json::Object& settings = settings_of(texts, key);

   if (font)
   {
      settings.set(kFont, *font);
   }
   else
   {
      settings.remove(kFont);
   }

   check(table);
}

void add(Document& table, const std::string& key, const TakenKeys& taken)
{
   check_key(key);
   json::Object& texts = table.edit_data().child_or_new(kTexts);
   refuse_taken(texts, key, taken);
   texts.set(key, "");
   check(table);
}

void remove(Document& table, const std::string& key)
{
   texts_with(table, key).remove(key);
}

void rename(Document& table, const std::string& old, const std::string& key, const TakenKeys& taken)
{
   json::Object& texts = texts_with(table, old);
   check_key(key);

   if (key != old)
   {
      refuse_taken(texts, key, taken);
      texts.rename(old, key);
   }
}

void set_box(Document& table, const std::optional<std::string>& font, std::optional<int64_t> width,
             std::optional<int64_t> lines)
{
   json::Object box;

   if (font)
   {
      box.set(kFont, *font);
   }

   for (const auto& [name, value] : {std::pair(kWidth, width), std::pair(kLines, lines)})
   {
      if (value && *value < 0)
      {
         throw DocumentError(message("the box's ", name, " is a number of pixels or lines"));
      }

      if (value)
      {
         box.set(name, *value);
      }
   }

   if (box.empty())
   {
      table.edit_data().remove(kBox);
   }
   else
   {
      table.edit_data().set(kBox, box);
   }

   check(table);
}

void set_language(Document& table, const std::string& language)
{
   if (language.empty())
   {
      table.edit_data().remove(asset_tables::kLanguage);
   }
   else if (is_language_code(language))
   {
      table.edit_data().set(asset_tables::kLanguage, language);
   }
   else
   {
      throw DocumentError(message(json::repr(language), " is not a language code (letters, digits, - or _)"));
   }

   check(table);
}

} // namespace jasper::text_tables
