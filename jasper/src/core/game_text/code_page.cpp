/// @file
/// See code_page.h.
#include "game_text/code_page.h"

#include <algorithm>
#include <cstdio>

#include "compilers/manifests.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

using Codes = CodePage::Codes;

const manifests::Keys kKeys = {"schema", "id", "name", "ranges", "map", "aliases", "names", "editor"};
const manifests::Keys kRangeKeys = {"first", "chars"};
constexpr int kDigits = 10;

/// Shown for a code without a character.
constexpr const char* kUnmapped = "\uFFFD";

constexpr uint32_t kOpen = '{';
constexpr uint32_t kClose = '}';
constexpr uint32_t kTermMark = '@';

std::string hex_digits(int code)
{
   constexpr size_t kLongest = 16;
   char text[kLongest];
   std::snprintf(text, sizeof text, "%02X", static_cast<unsigned>(code));
   return text;
}

/// A code as messages show it, such as 0x0A.
std::string hex(int code)
{
   return "0x" + hex_digits(code);
}

int read_code(const json::Value& value, const std::string& where)
{
   std::optional<int64_t> code;

   if (const int64_t* number = value.integer())
   {
      code = *number;
   }
   else if (const std::string* text = value.text())
   {
      bool is_hex = text->starts_with("0x") || text->starts_with("0X");
      code = is_hex ? written_number(*text) : std::nullopt;
   }

   if (!code || *code < 0 || *code > text_format::kMaxGlyphCode)
   {
      throw ManifestError(message(where, ": code ", json::repr(value), " must be 0x00-",
                                  hex(text_format::kMaxGlyphCode), " (\"0x..\" or a number)"));
   }

   return static_cast<int>(*code);
}

std::string read_character(const json::Value& value, const std::string& where)
{
   const std::string* text = value.text();

   if (text == nullptr || text->empty())
   {
      throw ManifestError(message(where, ": a character must be a non-empty string"));
   }

   if (CodePoints points = code_points(*text); composed_form(points) != points)
   {
      throw ManifestError(message(where, ": character ", json::repr(*text), " is not NFC-normalised"));
   }

   if (text->find('\n') != std::string::npos)
   {
      throw ManifestError(message(where, ": the newline is not a character (it is always ",
                                  hex(text_format::kNewline), ")"));
   }

   return *text;
}

/// The character at a position with the combining marks after it.
CodePoints with_marks(const CodePoints& text, size_t position)
{
   auto start = text.begin() + static_cast<ptrdiff_t>(position);
   return CodePoints(start, std::find_if_not(start + 1, text.end(), is_combining));
}

/// The text of a term in a form; throws ManifestError.
std::string term(const std::string& concept_name, const std::string& form, const std::string& where,
                 const json::Object& terms)
{
   const json::Value& given = terms.get(concept_name);

   if (given.is_null())
   {
      throw ManifestError(message(where, ": unknown term {@", concept_name, "}",
                                  terms.empty() ? " (no terms here)" : ""));
   }

   if (form != kOneForm && form != kManyForm)
   {
      throw ManifestError(message(where, ": term {@", concept_name, ":", form, "}: the form is one of ",
                                  kOneForm, ", ", kManyForm));
   }

   const std::string* text = given.object() != nullptr ? given.object()->text(form) : nullptr;

   // A plain text is the one form.
   if (text == nullptr && form == kOneForm)
   {
      text = given.text();
   }

   if (text == nullptr)
   {
      throw ManifestError(message(where, ": term {@", concept_name, "} has no ", json::repr(form), " form"));
   }

   return *text;
}

/// Replaces {@concept} and {@concept:many} with the terms' texts.
CodePoints expand_terms(const CodePoints& text, const std::string& where, const json::Object& terms)
{
   CodePoints expanded;

   for (size_t position = 0; position < text.size(); position++)
   {
      if (text[position] != kOpen || position + 1 == text.size() || text[position + 1] != kTermMark)
      {
         expanded.push_back(text[position]);
         continue;
      }

      auto start = text.begin() + static_cast<ptrdiff_t>(position);
      auto end = std::find(start, text.end(), kClose);

      if (end == text.end())
      {
         throw ManifestError(message(where, ": term ", json::repr(text_of({start, end})), " has no closing brace"));
      }

      constexpr size_t kMarks = 2;   // "{@"
      auto [concept_name, form] = split_once(text_of({start + kMarks, end}), ':');
      CodePoints found = composed_form(code_points(term(concept_name, form.empty() ? kOneForm : form, where,
                                                        terms)));
      expanded.insert(expanded.end(), found.begin(), found.end());
      position = static_cast<size_t>(end - text.begin());
   }

   return expanded;
}

void append(Codes& codes, const Codes& more)
{
   codes.insert(codes.end(), more.begin(), more.end());
}

} // namespace

std::string expanded_terms(const std::string& text, const std::string& where, const json::Object& terms)
{
   return text_of(expand_terms(code_points(text), where, terms));
}

TextMarkup TextMarkup::field(const text_format::Arguments& arguments, const json::Object& terms)
{
   TextMarkup made;
   made.known = arguments;
   made.terms = terms;
   made.controls = true;

   for (const auto& [name, argument] : arguments)
   {
      made.placeholders.insert(name);
   }

   return made;
}

CodePage::CodePage(const json::Object& data, const std::string& where)
{
   std::vector<std::string> unknown;

   for (const auto& [key, value] : data)
   {
      if (!kKeys.contains(key))
      {
         unknown.push_back(key);
      }
   }

   if (!unknown.empty())
   {
      std::sort(unknown.begin(), unknown.end());
      throw ManifestError(message(where, ": unknown keys ", json::repr(json::Array::of(unknown))));
   }

   if (!data.get("schema").is(kSchema))
   {
      throw ManifestError(message(where, ": schema must be ", json::repr(kSchema)));
   }

   id_ = data.text_or("id", "");

   if (id_.empty())
   {
      throw ManifestError(message(where, ": needs an id (the language)"));
   }

   name_ = json::words(data.get("name", id_));
   read_characters(data, where);
   check_fixed_codes(where);

   for (const auto& [character, codes] : table_)
   {
      longest_ = std::max(longest_, character.size());
   }

   read_aliases(data, where);
   read_names(data, where);
}

const std::string& CodePage::id() const
{
   return id_;
}

const std::string& CodePage::name() const
{
   return name_;
}

const std::map<int, std::string>& CodePage::characters() const
{
   return characters_;
}

const std::map<std::string, Codes>& CodePage::named_glyphs() const
{
   return named_glyphs_;
}

// -- reading ----------------------------------------------------------------------------------------------------------

void CodePage::read_characters(const json::Object& data, const std::string& where)
{
   json::Value ranges = data.get("ranges", json::Array());

   if (ranges.array() == nullptr)
   {
      throw ManifestError(message(where, ": ranges is a list"));
   }

   for (size_t i = 0; i < ranges.array()->size(); i++)
   {
      std::string at = message(where, ": ranges[", i, "]");
      const json::Object* range = (*ranges.array())[i].object();
      const std::string* listed = range != nullptr ? range->text("chars") : nullptr;
      bool is_known = listed != nullptr &&
                      std::all_of(range->begin(), range->end(), [](const json::Object::Entry& entry)
      {
         return kRangeKeys.contains(entry.first);
      });

      if (!is_known)
      {
         throw ManifestError(message(at, ": {\"first\": \"0x..\", \"chars\": \"...\"}"));
      }

      int first = read_code(range->get("first"), at);
      CodePoints points = code_points(*listed);

      for (size_t k = 0; k < points.size(); k++)
      {
         int code = read_code(first + static_cast<int>(k), message(at, " character ", k));
         add(code, read_character(text_of({points[k]}), at), at);
      }
   }

   json::Value single = data.get("map", json::Object());

   if (single.object() == nullptr)
   {
      throw ManifestError(message(where, ": map is an object of code -> character"));
   }

   for (const auto& [code, value] : *single.object())
   {
      std::string at = message(where, ": map ", code);
      int number = read_code(code, message(where, ": map"));
      add(number, read_character(value, at), at);
   }
}

void CodePage::add(int code, const std::string& character, const std::string& where)
{
   if (auto other = characters_.find(code); other != characters_.end())
   {
      throw ManifestError(message(where, ": code ", hex(code), " is given twice (", json::repr(other->second), " and ",
                                  json::repr(character), ")"));
   }

   CodePoints key = code_points(character);

   if (auto other = table_.find(key); other != table_.end())
   {
      throw ManifestError(message(where, ": character ", json::repr(character), " is given twice (",
                                  hex(other->second.front()), " and ", hex(code), ")"));
   }

   characters_[code] = character;
   table_[key] = {code};
}

void CodePage::check_fixed_codes(const std::string& where) const
{
   auto has = [&](uint32_t character, int code)
   {
      auto found = table_.find({character});
      return found != table_.end() && found->second == Codes{code};
   };

   if (!has(' ', text_format::kSpace))
   {
      throw ManifestError(message(where, ": the space must be code ", hex(text_format::kSpace)));
   }

   for (int digit = 0; digit < kDigits; digit++)
   {
      if (!has(static_cast<uint32_t>('0' + digit), text_format::kDigitZero + digit))
      {
         throw ManifestError(message(where, ": the digit ", json::repr(std::to_string(digit)), " must be code ",
                                     hex(text_format::kDigitZero + digit)));
      }
   }
}

void CodePage::read_aliases(const json::Object& data, const std::string& where)
{
   json::Value aliases = data.get("aliases", json::Object());

   if (aliases.object() == nullptr)
   {
      throw ManifestError(message(where, ": aliases is an object of text -> mapped text"));
   }

   // They go into the table together: an alias cannot stand for another one.
   std::map<CodePoints, Codes> folded;

   for (const auto& [source, target] : *aliases.object())
   {
      std::string at = message(where, ": alias ", json::repr(source));
      CodePoints key = code_points(read_character(source, at));

      if (table_.contains(key))
      {
         throw ManifestError(message(at, ": the character is mapped itself"));
      }

      CodePoints text = code_points(read_character(target, at));
      Codes& codes = folded[key];

      for (size_t position = 0; position < text.size();)
      {
         const auto& next = matched(text, position, at);
         append(codes, next.second);
         position += next.first.size();
      }
   }

   for (const auto& [key, codes] : folded)
   {
      longest_ = std::max(longest_, key.size());
   }

   table_.merge(folded);
}

void CodePage::read_names(const json::Object& data, const std::string& where)
{
   json::Value named = data.get("names", json::Object());

   if (named.object() == nullptr)
   {
      throw ManifestError(message(where, ": names is an object of name -> [codes]"));
   }

   for (const auto& [name, value] : *named.object())
   {
      std::string at = message(where, ": name ", json::repr(name));

      if (!text_format::is_name(name))
      {
         throw ManifestError(message(at, ": a glyph name is a lower-case identifier"));
      }

      if (value.array() == nullptr || value.array()->empty())
      {
         throw ManifestError(message(at, ": a list of codes"));
      }

      Codes codes;

      for (const json::Value& code : *value.array())
      {
         codes.push_back(read_code(code, at));
      }

      named_glyphs_[name] = codes;
   }
}

// -- what the page holds ----------------------------------------------------------------------------------------------

Codes CodePage::glyph_codes() const
{
   Codes codes;

   for (const auto& [code, character] : characters_)
   {
      codes.push_back(code);
   }

   return codes;
}

Codes CodePage::named_codes() const
{
   std::set<int> found;

   for (const auto& [name, codes] : named_glyphs_)
   {
      std::copy_if(codes.begin(), codes.end(), std::inserter(found, found.end()),
                   [&](int code) { return !characters_.contains(code); });
   }

   return Codes(found.begin(), found.end());
}

std::pair<int, int> CodePage::font_span() const
{
   Codes codes = glyph_codes();
   append(codes, named_codes());
   auto [first, last] = std::minmax_element(codes.begin(), codes.end());
   return {*first, *last - *first + 1};
}

// -- encoding ---------------------------------------------------------------------------------------------------------

const Codes* CodePage::codes_of(const std::string& text) const
{
   auto found = table_.find(code_points(text));
   return found != table_.end() ? &found->second : nullptr;
}

const std::pair<const CodePoints, Codes>* CodePage::match(const CodePoints& text, size_t position) const
{
   auto start = text.begin() + static_cast<ptrdiff_t>(position);

   for (size_t length = std::min(longest_, text.size() - position); length > 0; length--)
   {
      auto found = table_.find(CodePoints(start, start + static_cast<ptrdiff_t>(length)));

      if (found != table_.end())
      {
         return &*found;
      }
   }

   return nullptr;
}

const std::pair<const CodePoints, Codes>& CodePage::matched(const CodePoints& text, size_t position,
                                                            const std::string& where) const
{
   const auto* found = match(text, position);

   if (found == nullptr)
   {
      throw ManifestError(message(where, ": character ", json::repr(text_of(with_marks(text, position))),
                                  " is not in the code page ", json::repr(id_)));
   }

   return *found;
}

std::string CodePage::code_name(int code)
{
   return hex(code);
}

std::vector<CodePage::Piece> CodePage::pieces(const std::string& text) const
{
   CodePoints points = composed_form(code_points(text));
   std::vector<Piece> found;

   for (size_t position = 0; position < points.size();)
   {
      const auto* next = match(points, position);
      CodePoints part = next != nullptr ? next->first : with_marks(points, position);
      found.push_back({text_of(part), next != nullptr ? &next->second : nullptr});
      position += part.size();
   }

   return found;
}

std::vector<std::string> CodePage::missing(const std::string& text) const
{
   return missing(text, true);
}

std::vector<std::string> CodePage::missing_plain(const std::string& text) const
{
   return missing(text, false);
}

std::vector<std::string> CodePage::missing(const std::string& text, bool are_braces_known) const
{
   CodePoints points = composed_form(code_points(text));
   std::vector<std::string> found;

   for (size_t position = 0; position < points.size();)
   {
      uint32_t point = points[position];

      if (point == '\n' || (are_braces_known && (point == kOpen || point == kClose)))
      {
         position++;
      }
      else if (const auto* next = match(points, position))
      {
         position += next->first.size();
      }
      else
      {
         CodePoints character = with_marks(points, position);
         position += character.size();
         found.push_back(text_of(character));
      }
   }

   return distinct(found);
}

Codes CodePage::encode(const json::Value& value, const std::string& where,
                       const std::optional<TextMarkup>& markup) const
{
   if (value.text() == nullptr)
   {
      throw ManifestError(message(where, ": text must be a string"));
   }

   CodePoints text = composed_form(code_points(*value.text()));
   Codes codes;

   if (markup)
   {
      text = expand_terms(text, where, markup->terms);
   }

   for (size_t position = 0; position < text.size();)
   {
      if (text[position] == kOpen && markup)
      {
         auto start = text.begin() + static_cast<ptrdiff_t>(position);
         auto end = std::find(start, text.end(), kClose);

         // An opening brace that never closes reads as an empty name, which nothing allows.
         append(codes, item(end != text.end() ? text_of({start + 1, end}) : "", *markup, where));
         position = static_cast<size_t>(end - text.begin()) + 1;
      }
      else if (text[position] == '\n')
      {
         codes.push_back(text_format::kNewline);
         position++;
      }
      else
      {
         const auto& next = matched(text, position, where);
         append(codes, next.second);
         position += next.first.size();
      }
   }

   codes.push_back(text_format::kEnd);
   return codes;
}

Codes CodePage::item(const std::string& name, const TextMarkup& markup, const std::string& where) const
{
   if (auto control = text_format::simple_controls().find(name);
       markup.controls && control != text_format::simple_controls().end())
   {
      return {control->second};
   }

   if (name.starts_with('#'))
   {
      auto codes = named_glyphs_.find(name.substr(1));

      if (codes == named_glyphs_.end())
      {
         std::vector<std::string> names;

         for (const auto& [known, unused] : named_glyphs_)
         {
            names.push_back(known);
         }

         throw ManifestError(message(where, ": unknown glyph {", name, "} (the code page ", json::repr(id_), " names ",
                                     names.empty() ? "none" : join(names, ", "), ")"));
      }

      return codes->second;
   }

   auto argument = markup.known.find(name);
   bool is_known = argument != markup.known.end();
   auto [base, written] = split_once(name, ':');

   if (auto control = text_format::control_codes().find(base);
       markup.controls && !is_known && control != text_format::control_codes().end())
   {
      return text_format::control(base, control->second, written, where);
   }

   if (!is_known || !markup.placeholders.contains(name))
   {
      std::vector<std::string> listed;

      for (const std::string& allowed : markup.placeholders)
      {
         listed.push_back("{" + allowed + "}");
      }

      throw ManifestError(
         message(where, ": ", is_known ? "placeholder" : "unknown placeholder", " {", name, "} is not available here",
                 listed.empty() ? " (no placeholders here)" : " (available: " + join(listed, ", ") + ")"));
   }

   return {text_format::kPlaceholder, argument->second};
}

std::string CodePage::decode(const Codes& codes, const text_format::Arguments& field) const
{
   std::map<int, std::string> names;

   for (const text_format::Arguments* arguments : {&text_format::battle_placeholders(), &field})
   {
      for (const auto& [name, argument] : *arguments)
      {
         names[argument] = name;
      }
   }

   std::string text;
   auto end = std::find(codes.begin(), codes.end(), text_format::kEnd);

   for (auto at = codes.begin(); at < end; ++at)
   {
      switch (*at)
      {
      case text_format::kNewline:
         text += '\n';
         break;

      case text_format::kPlaceholder:
      {
         ++at;
         int argument = at < end ? *at : text_format::kEnd;
         auto name = names.find(argument);
         text += message("{", name != names.end() ? name->second : hex_digits(argument), "}");
         break;
      }

      case text_format::kControl:
         ++at;

         for (const auto& [name, control] : text_format::control_codes())
         {
            if (at < end && control.code == *at)
            {
               for (int width : control.widths)
               {
                  at += std::min<ptrdiff_t>(width, end - at - 1);
               }

               break;
            }
         }

         break;

      case text_format::kPrompt:
         text += "{prompt}";
         break;

      case text_format::kPageBreak:
         text += "{page}";
         break;

      default:
         text += characters_.contains(*at) ? characters_.at(*at) : kUnmapped;
      }
   }

   return text;
}

} // namespace jasper
