/// @file
/// See json_text.h.
#include "json/json_text.h"

#include <algorithm>
#include <array>
#include <charconv>
#include <cmath>
#include <cstdio>
#include <optional>

#include "errors.h"
#include "files.h"
#include "text.h"
#include "unicode.h"

namespace jasper::json
{

namespace
{

/// Deepest nesting read: a damaged file cannot exhaust the stack.
constexpr int kMaxDepth = 256;

/// Characters below this are written as escapes.
constexpr unsigned char kFirstPrintable = ' ';

/// Decimal exponents outside these are written in scientific form, as Python does.
constexpr int kMinPlainExponent = -4;
constexpr int kMaxPlainExponent = 16;

/// Room for any decimal in its shortest form.
constexpr size_t kNumberRoom = 64;

/// Digits of a \u escape, and the base they are in.
constexpr size_t kEscapeDigits = 4;
constexpr int kHexBase = 16;

/// @name How a \u escape pair makes one character past the first 65,536
///@{
constexpr uint32_t kHighSurrogate = 0xD800;
constexpr uint32_t kLowSurrogate = 0xDC00;
constexpr uint32_t kPastSurrogates = 0xE000;
constexpr int kSurrogateBits = 10;
constexpr uint32_t kFirstPaired = 0x10000;

/// The first character plain text has as an escape, besides the control characters.
constexpr uint32_t kFirstEscaped = 0x7F;
///@}

/// Escapes with a letter: the character, and the letter after the backslash.
constexpr std::pair<char, char> kEscapes[] = {
   {'"', '"'}, {'\\', '\\'}, {'\n', 'n'}, {'\r', 'r'}, {'\t', 't'}, {'\f', 'f'}, {'\b', 'b'},
};

// -- reading ----------------------------------------------------------------------------------------------------------

/// Reads one JSON text.
class Parser
{
public:
   explicit Parser(std::string_view text) : text_(text)
   {
   }

   Value read_document()
   {
      Value value = read_value(0);
      skip_blanks();

      if (at_ != text_.size())
      {
         fail("more text after the end");
      }

      return value;
   }

private:
   [[noreturn]] void fail(std::string_view problem) const
   {
      auto line = std::count(text_.begin(), text_.begin() + static_cast<std::ptrdiff_t>(at_), '\n') + 1;
      throw JsonError(message("not valid JSON: ", problem, " (line ", static_cast<int64_t>(line), ")"));
   }

   bool is_done() const
   {
      return at_ >= text_.size();
   }

   char peek() const
   {
      return is_done() ? '\0' : text_[at_];
   }

   void skip_blanks()
   {
      while (!is_done() && std::string_view(" \t\r\n").find(text_[at_]) != std::string_view::npos)
      {
         at_++;
      }
   }

   /// Steps over a character when it comes next.
   bool take(char wanted)
   {
      if (is_done() || text_[at_] != wanted)
      {
         return false;
      }

      at_++;
      return true;
   }

   void expect(char wanted)
   {
      if (!take(wanted))
      {
         fail(message("expected '", std::string_view(&wanted, 1), "'"));
      }
   }

   bool take_word(std::string_view word)
   {
      if (text_.substr(at_, word.size()) != word)
      {
         return false;
      }

      at_ += word.size();
      return true;
   }

   Value read_value(int depth)
   {
      if (depth > kMaxDepth)
      {
         fail("nested too deep");
      }

      skip_blanks();

      switch (peek())
      {
      case '{':
         return read_object(depth);

      case '[':
         return read_array(depth);

      case '"':
         return read_string();

      case 't':
      case 'f':
      case 'n':
         return read_word();

      default:
         return read_number();
      }
   }

   Value read_word()
   {
      if (take_word("true"))
      {
         return true;
      }

      if (take_word("false"))
      {
         return false;
      }

      if (take_word("null"))
      {
         return nullptr;
      }

      fail("unknown word");
   }

   Value read_object(int depth)
   {
      Object found;
      expect('{');
      skip_blanks();

      if (take('}'))
      {
         return found;
      }

      do
      {
         skip_blanks();
         std::string key = read_string();
         skip_blanks();
         expect(':');
         found.set(key, read_value(depth + 1));
         skip_blanks();
      }
      while (take(','));

      expect('}');
      return found;
   }

   Value read_array(int depth)
   {
      Array found;
      expect('[');
      skip_blanks();

      if (take(']'))
      {
         return found;
      }

      do
      {
         found.add(read_value(depth + 1));
         skip_blanks();
      }
      while (take(','));

      expect(']');
      return found;
   }

   std::string read_string()
   {
      std::string found;
      expect('"');

      while (!take('"'))
      {
         if (is_done() || static_cast<unsigned char>(text_[at_]) < kFirstPrintable)
         {
            fail("text without its closing quote");
         }

         char c = text_[at_++];

         if (c == '\\')
         {
            read_escape(found);
         }
         else
         {
            found.push_back(c);
         }
      }

      return found;
   }

   void read_escape(std::string& found)
   {
      char letter = peek();
      at_++;

      if (letter == 'u')
      {
         append_utf8(found, read_code_point());
         return;
      }

      if (letter == '/')
      {
         found.push_back(letter);
         return;
      }

      auto escape = std::find_if(std::begin(kEscapes), std::end(kEscapes),
                                 [&](const auto& pair) { return pair.second == letter; });

      if (escape == std::end(kEscapes))
      {
         fail("unknown escape in a text");
      }

      found.push_back(escape->first);
   }

   uint32_t read_code_point()
   {
      uint32_t first = read_hex();

      if (first < kHighSurrogate || first >= kPastSurrogates)
      {
         return first;
      }

      if (first >= kLowSurrogate || !take_word("\\u"))
      {
         fail("half a character in a text");
      }

      uint32_t second = read_hex();

      if (second < kLowSurrogate || second >= kPastSurrogates)
      {
         fail("half a character in a text");
      }

      return kFirstPaired + ((first - kHighSurrogate) << kSurrogateBits) + (second - kLowSurrogate);
   }

   uint32_t read_hex()
   {
      std::string_view digits = text_.substr(std::min(at_, text_.size()), kEscapeDigits);
      uint32_t found = 0;
      auto [end, problem] = std::from_chars(digits.data(), digits.data() + digits.size(), found, kHexBase);

      if (problem != std::errc() || digits.size() != kEscapeDigits || end != digits.data() + digits.size())
      {
         fail("a \\u escape needs four hex digits");
      }

      at_ += kEscapeDigits;
      return found;
   }

   void read_digits()
   {
      size_t start = at_;

      while (peek() >= '0' && peek() <= '9')
      {
         at_++;
      }

      if (at_ == start)
      {
         fail("a value is missing or broken");
      }
   }

   Value read_number()
   {
      size_t start = at_;
      bool is_decimal = false;
      take('-');
      size_t first_digit = at_;
      read_digits();

      if (text_[first_digit] == '0' && at_ - first_digit > 1)
      {
         fail("a number starts with 0");
      }

      if (take('.'))
      {
         is_decimal = true;
         read_digits();
      }

      if (take('e') || take('E'))
      {
         is_decimal = true;
         take('+') || take('-');
         read_digits();
      }

      const char* begin = text_.data() + start;
      const char* end = text_.data() + at_;

      if (is_decimal)
      {
         return read_decimal(begin, end);
      }

      int64_t number = 0;

      if (std::from_chars(begin, end, number).ec == std::errc())
      {
         return number;
      }

      return BigNumber{std::string(begin, end)};
   }

   static Value read_decimal(const char* begin, const char* end)
   {
      double number = 0;

      if (std::from_chars(begin, end, number).ec == std::errc())
      {
         return number;
      }

      // Out of a decimal's range: strtod() gives the 0 or the infinity that Python reads.
      return std::strtod(std::string(begin, end).c_str(), nullptr);
   }

   std::string_view text_;
   size_t at_ = 0;
};

// -- writing ----------------------------------------------------------------------------------------------------------

/// A character as a hex escape, like \u0001 or \x01.
std::string hex_escape(const char* form, uint32_t c)
{
   std::array<char, kNumberRoom> room{};
   std::snprintf(room.data(), room.size(), form, static_cast<unsigned>(c));
   return room.data();
}

void write_string(std::string& out, std::string_view value)
{
   out.push_back('"');

   for (char c : value)
   {
      auto escape = std::find_if(std::begin(kEscapes), std::end(kEscapes),
                                 [&](const auto& pair) { return pair.first == c; });

      if (escape != std::end(kEscapes))
      {
         out.push_back('\\');
         out.push_back(escape->second);
      }
      else if (static_cast<unsigned char>(c) < kFirstPrintable)
      {
         out.append(hex_escape("\\u%04x", static_cast<unsigned char>(c)));
      }
      else
      {
         out.push_back(c);
      }
   }

   out.push_back('"');
}

void write_plain_string(std::string& out, const std::string& value);

void write_flat(std::string& out, const Value& value, bool is_ascii = false)
{
   std::string_view separator;

   auto write_text = [&](const std::string& text)
   {
      is_ascii ? write_plain_string(out, text) : write_string(out, text);
   };

   if (const Object* entries = value.object())
   {
      out.push_back('{');

      for (const auto& [key, entry] : *entries)
      {
         out.append(separator);
         separator = ", ";
         write_text(key);
         out.append(": ");
         write_flat(out, entry, is_ascii);
      }

      out.push_back('}');
   }
   else if (const Array* list = value.array())
   {
      out.push_back('[');

      for (const Value& entry : *list)
      {
         out.append(separator);
         separator = ", ";
         write_flat(out, entry, is_ascii);
      }

      out.push_back(']');
   }
   else if (const std::string* text = value.text())
   {
      write_text(*text);
   }
   else if (const bool* flag = value.flag())
   {
      out.append(*flag ? "true" : "false");
   }
   else if (value.is_null())
   {
      out.append("null");
   }
   else
   {
      // Whole numbers and decimals look the same in Python's repr().
      out.append(repr(value));
   }
}

/// A text with everything but plain characters as escapes; characters past \uFFFF become two of them.
void write_plain_string(std::string& out, const std::string& value)
{
   std::string written;
   write_string(written, value);

   for (uint32_t point : code_points(written))
   {
      if (point < kFirstEscaped)
      {
         out.push_back(static_cast<char>(point));
      }
      else if (point < kFirstPaired)
      {
         out.append(hex_escape("\\u%04x", point));
      }
      else
      {
         uint32_t rest = point - kFirstPaired;
         out.append(hex_escape("\\u%04x", kHighSurrogate + (rest >> kSurrogateBits)));
         out.append(hex_escape("\\u%04x", kLowSurrogate + (rest & (kLowSurrogate - kHighSurrogate - 1))));
      }
   }
}

void indent(std::string& out, size_t level)
{
   for (size_t i = 0; i < level; i++)
   {
      out.append(kIndent);
   }
}

void write_layout(std::string& out, const Value& value, size_t level)
{
   const Object* entries = value.object();
   const Array* list = value.array();
   std::string flat = format_flat(value);

   if ((entries == nullptr && list == nullptr) || character_count(flat) + kIndent.size() * level <= kLineWidth)
   {
      out.append(flat);
      return;
   }

   std::string_view separator = entries != nullptr ? "{\n" : "[\n";

   auto start_entry = [&]
   {
      out.append(separator);
      separator = ",\n";
      indent(out, level + 1);
   };

   if (entries != nullptr)
   {
      for (const auto& [key, entry] : *entries)
      {
         start_entry();
         write_string(out, key);
         out.append(": ");
         write_layout(out, entry, level + 1);
      }
   }
   else
   {
      for (const Value& entry : *list)
      {
         start_entry();
         write_layout(out, entry, level + 1);
      }
   }

   out.push_back('\n');
   indent(out, level);
   out.push_back(entries != nullptr ? '}' : ']');
}

/// How a layout with every entry on its own line is written.
struct LineStyle
{
   size_t indent;     ///< Spaces for each level.
   bool is_ascii;     ///< Whether other characters are escaped.
};

constexpr LineStyle kPlainStyle = {2, true};
constexpr LineStyle kToolStyle = {1, false};

/// The indents a file's layout is looked for with, then on one line.
constexpr std::array<std::optional<size_t>, 5> kIndents = {1, 2, 3, 4, std::nullopt};

void write_lines(std::string& out, const Value& value, const LineStyle& style, size_t level)
{
   const Object* entries = value.object();
   const Array* list = value.array();
   bool is_empty = (entries != nullptr && entries->empty()) || (list != nullptr && list->empty());

   auto write_text = [&](const std::string& text)
   {
      style.is_ascii ? write_plain_string(out, text) : write_string(out, text);
   };

   if (value.text() != nullptr)
   {
      write_text(*value.text());
      return;
   }

   if ((entries == nullptr && list == nullptr) || is_empty)
   {
      out.append(format_flat(value));
      return;
   }

   std::string_view separator = entries != nullptr ? "{\n" : "[\n";

   auto start_entry = [&]
   {
      out.append(separator);
      separator = ",\n";
      out.append(style.indent * (level + 1), ' ');
   };

   if (entries != nullptr)
   {
      for (const auto& [key, entry] : *entries)
      {
         start_entry();
         write_text(key);
         out.append(": ");
         write_lines(out, entry, style, level + 1);
      }
   }
   else
   {
      for (const Value& entry : *list)
      {
         start_entry();
         write_lines(out, entry, style, level + 1);
      }
   }

   out.push_back('\n');
   out.append(style.indent * level, ' ');
   out.push_back(entries != nullptr ? '}' : ']');
}

std::string repr_string(const std::string& text)
{
   bool has_single = text.find('\'') != std::string::npos;
   bool has_double = text.find('"') != std::string::npos;
   char quote = has_single && !has_double ? '"' : '\'';
   std::string shown(1, quote);

   for (char c : text)
   {
      switch (c)
      {
      case '\n':
         shown.append("\\n");
         break;

      case '\r':
         shown.append("\\r");
         break;

      case '\t':
         shown.append("\\t");
         break;

      default:
         if (static_cast<unsigned char>(c) < kFirstPrintable)
         {
            shown.append(hex_escape("\\x%02x", static_cast<unsigned char>(c)));
            break;
         }

         if (c == quote || c == '\\')
         {
            shown.push_back('\\');
         }

         shown.push_back(c);
         break;
      }
   }

   shown.push_back(quote);
   return shown;
}

} // namespace

Value parse(std::string_view text)
{
   if (!is_utf8(text))
   {
      throw JsonError("not valid JSON: the text is not UTF-8");
   }

   return Parser(text).read_document();
}

Object load(const std::filesystem::path& path)
{
   Value value = parse(read_text_file(path));
   const Object* found = value.object();

   if (found == nullptr)
   {
      throw JsonError(message(path.string(), ": expected an object"));
   }

   return *found;
}

std::string format(const Value& value)
{
   std::string out;
   write_layout(out, value, 0);
   return out;
}

std::string format_plain(const Value& value)
{
   std::string out;
   write_lines(out, value, kPlainStyle, 0);
   return out;
}

std::string format_as_tools(const Value& value)
{
   std::string out;
   write_lines(out, value, kToolStyle, 0);
   return out;
}

std::string format_flat(const Value& value)
{
   std::string out;
   write_flat(out, value);
   return out;
}

std::string format_in(const Value& value, const Layout& layout)
{
   std::string out;

   if (layout.indent)
   {
      write_lines(out, value, {*layout.indent, layout.is_ascii}, 0);
   }
   else
   {
      write_flat(out, value, layout.is_ascii);
   }

   return out;
}

std::optional<Layout> layout_of(std::string_view text, const Value& value)
{
   for (const std::optional<size_t>& indent : kIndents)
   {
      for (bool is_ascii : {false, true})
      {
         if (format_in(value, {indent, is_ascii}) + "\n" == text)
         {
            return Layout{indent, is_ascii};
         }
      }
   }

   return std::nullopt;
}

void save(const std::filesystem::path& path, const Value& value, const std::optional<Layout>& layout)
{
   write_text_file(path, (layout ? format_in(value, *layout) : format(value)) + "\n");
}

std::string number_text(double number)
{
   if (std::isnan(number))
   {
      return "NaN";
   }

   if (std::isinf(number))
   {
      return number < 0 ? "-Infinity" : "Infinity";
   }

   std::string sign = std::signbit(number) ? "-" : "";

   if (number == 0)
   {
      return sign + "0.0";
   }

   // The shortest digits that read back the same, laid out again by Python's rules.
   std::array<char, kNumberRoom> room{};
   auto result = std::to_chars(room.data(), room.data() + room.size(), std::abs(number), std::chars_format::scientific);
   std::string shortest(room.data(), result.ptr);
   auto [mantissa, scale] = split_once(shortest, 'e');
   int exponent = std::stoi(scale);
   std::string digits = mantissa;
   std::erase(digits, '.');

   if (exponent < kMinPlainExponent || exponent >= kMaxPlainExponent)
   {
      std::snprintf(room.data(), room.size(), "e%c%02d", exponent < 0 ? '-' : '+', std::abs(exponent));
      return sign + mantissa + room.data();
   }

   if (exponent < 0)
   {
      return sign + "0." + std::string(static_cast<size_t>(-exponent - 1), '0') + digits;
   }

   size_t whole = static_cast<size_t>(exponent) + 1;
   digits.resize(std::max(digits.size(), whole + 1), '0');
   return sign + digits.substr(0, whole) + "." + digits.substr(whole);
}

std::string repr(const Value& value)
{
   if (const Object* entries = value.object())
   {
      std::vector<std::string> shown;

      for (const auto& [key, entry] : *entries)
      {
         shown.push_back(repr(key) + ": " + repr(entry));
      }

      return "{" + join(shown, ", ") + "}";
   }

   if (const Array* list = value.array())
   {
      std::vector<std::string> shown;

      for (const Value& entry : *list)
      {
         shown.push_back(repr(entry));
      }

      return "[" + join(shown, ", ") + "]";
   }

   if (const std::string* text = value.text())
   {
      return repr_string(*text);
   }

   if (const bool* flag = value.flag())
   {
      return *flag ? "True" : "False";
   }

   if (const int64_t* number = value.integer())
   {
      return std::to_string(*number);
   }

   if (const BigNumber* number = value.big())
   {
      return number->digits;
   }

   if (const double* number = value.decimal())
   {
      return number_text(*number);
   }

   return "None";
}

std::string words(const Value& value)
{
   return value.text() != nullptr ? *value.text() : repr(value);
}

} // namespace jasper::json
