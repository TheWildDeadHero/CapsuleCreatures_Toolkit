/// @file
/// One language's code page: which 8-bit glyph code each character has (the engine's tools/text_encoder.py).
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "game_text/text_format.h"
#include "json/value.h"
#include "unicode.h"

namespace jasper
{

/// The forms of a term.
inline constexpr const char* kOneForm = "one";
inline constexpr const char* kManyForm = "many";

/// What a text may hold besides characters.
struct TextMarkup
{
   std::set<std::string> placeholders = {};   ///< The placeholders allowed.

   /// Every placeholder's argument, also of those not allowed here, for the messages.
   text_format::Arguments known = text_format::battle_placeholders();
   json::Object terms = {};                   ///< {@concept} terms: a text, or {"one": text, "many": text}.
   bool controls = false;                     ///< Whether controls such as {prompt} are allowed.

   /// The markup of a game's field texts: its own placeholders, and controls.
   static TextMarkup field(const text_format::Arguments& arguments, const json::Object& terms = {});
};

/// A text with {@concept} and {@concept:many} replaced by the terms' texts; throws ManifestError.
std::string expanded_terms(const std::string& text, const std::string& where, const json::Object& terms);

class CodePage
{
public:
   using Codes = std::vector<int>;

   /// The manifest's schema.
   static constexpr const char* kSchema = "capsule.codepage/1";

   /// Reads and checks a parsed code page; throws ManifestError.
   /// @param where  what messages call it, such as its file's name
   explicit CodePage(const json::Object& data, const std::string& where = "code page");

   /// The language.
   const std::string& id() const;

   /// The page's display name.
   const std::string& name() const;

   /// The character of each code.
   const std::map<int, std::string>& characters() const;

   /// The codes of each named glyph ({#name}).
   const std::map<std::string, Codes>& named_glyphs() const;

   /// The codes of a character or alias, or null when the page lacks it.
   const Codes* codes_of(const std::string& text) const;

   /// The codes of characters, which the page's font must have.
   Codes glyph_codes() const;

   /// The codes only named glyphs have.
   Codes named_codes() const;

   /// The lowest code a font for this page covers, and how many follow it, gaps included.
   std::pair<int, int> font_span() const;

   /// The characters of a text the page lacks, each once, in order. Newlines and braces are never missing.
   std::vector<std::string> missing(const std::string& text) const;

   /// The same for a text without markup, in which a brace is a character like any other.
   std::vector<std::string> missing_plain(const std::string& text) const;

   /// A part of a text and what the page has for it.
   struct Piece
   {
      std::string text;      ///< Composed (NFC); a character the page lacks has its combining marks with it.
      const Codes* codes;    ///< Null when the page lacks it. The page keeps them.
   };

   /// A text in the parts the page maps. A newline is one the page lacks.
   std::vector<Piece> pieces(const std::string& text) const;

   /// A code as pages and messages write it, such as 0x0A.
   static std::string code_name(int code);

   /// A text's codes, ending with the end code; throws ManifestError.
   /// @param markup  what braces may hold, or nothing when they are plain characters
   Codes encode(const json::Value& value, const std::string& where, const std::optional<TextMarkup>& markup) const;

   /// The text of codes, for previews: placeholders by name, control escapes left out.
   /// @param field  the game's own placeholders; without them they show as {80}, ...
   std::string decode(const Codes& codes, const text_format::Arguments& field = {}) const;

private:
   void read_characters(const json::Object& data, const std::string& where);
   void add(int code, const std::string& character, const std::string& where);
   void check_fixed_codes(const std::string& where) const;
   void read_aliases(const json::Object& data, const std::string& where);
   void read_names(const json::Object& data, const std::string& where);

   /// The codes of the longest text of the table at a position, and its length; or null.
   const std::pair<const CodePoints, Codes>* match(const CodePoints& text, size_t position) const;

   /// The same, with an error for a character the page lacks.
   const std::pair<const CodePoints, Codes>& matched(const CodePoints& text, size_t position,
                                                     const std::string& where) const;

   std::vector<std::string> missing(const std::string& text, bool are_braces_known) const;

   /// The codes of what stands between braces.
   Codes item(const std::string& name, const TextMarkup& markup, const std::string& where) const;

   std::string id_;
   std::string name_;
   std::map<int, std::string> characters_;
   std::map<std::string, Codes> named_glyphs_;

   /// Characters and aliases, with their codes.
   std::map<CodePoints, Codes> table_;

   /// Code points of the table's longest text.
   size_t longest_ = 1;
};

} // namespace jasper
