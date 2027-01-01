/// @file
/// See text_format.h.
#include "game_text/text_format.h"

#include <algorithm>
#include <climits>
#include <numeric>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::text_format
{

namespace
{

using ControlCodes = std::map<std::string, ControlCode>;

constexpr size_t kNameParts = 2;

bool is_letter(char c)
{
   return (c >= 'a' && c <= 'z') || c == '_';
}

bool is_digit(char c)
{
   return c >= '0' && c <= '9';
}

} // namespace

const Arguments& battle_placeholders()
{
   static const Arguments kArguments = {{"user", 0}, {"target", 1}, {"move", 2}, {"value", 3}, {"stat", 4},
                                        {"party", 5}, {"passive", 6}, {"item", 7}, {"status", 8}};
   return kArguments;
}

const std::map<std::string, int>& simple_controls()
{
   static const std::map<std::string, int> kControls = {{"prompt", kPrompt}, {"page", kPageBreak}};
   return kControls;
}

const std::map<std::string, ControlCode>& control_codes()
{
   static const ControlCodes kControls = {
      {"color", {0x01, {1}}},        {"highlight", {0x02, {1}}},   {"shadow", {0x03, {1}}},
      {"colors", {0x04, {1, 1, 1}}}, {"palette", {0x05, {1}}},     {"font", {0x06, {1}}},
      {"reset_font", {0x07, {}}},    {"pause", {0x08, {1}}},       {"wait_button", {0x09, {}}},
      {"wait_se", {0x0A, {}}},       {"bgm", {0x0B, {2}}},         {"escape", {0x0C, {1}}},
      {"shift_right", {0x0D, {1}}},  {"shift_down", {0x0E, {1}}},  {"fill", {0x0F, {}}},
      {"se", {0x10, {2}}},           {"clear", {0x11, {1}}},       {"skip_to", {0x12, {1}}},
      {"clear_to", {0x13, {1}}},     {"min_spacing", {0x14, {1}}}, {"lang_jp", {0x15, {}}},
      {"lang_en", {0x16, {}}},       {"pause_music", {0x17, {}}},  {"resume_music", {0x18, {}}},
      {"scroll", {0x19, {}}},        {"icon", {0x1A, {1}}},        {"name_end", {0x1B, {}}},
      {"dynamic", {0x1C, {1}}},
   };
   return kControls;
}

std::string control_name(int code)
{
   for (const auto& [name, control] : control_codes())
   {
      if (control.code == code)
      {
         return name;
      }
   }

   return "";
}

std::vector<int> control(const std::string& name, const ControlCode& control, const std::string& written,
                         const std::string& where)
{
   std::vector<std::string> values = written.empty() ? std::vector<std::string>() : split(written, ',');

   if (values.size() != control.widths.size())
   {
      throw ManifestError(message(where, ": {", name, "} takes ", control.widths.size(), " argument(s)"));
   }

   std::vector<int> codes = {kControl, control.code};

   for (size_t i = 0; i < values.size(); i++)
   {
      std::string value = trimmed(values[i]);
      std::optional<int64_t> number = written_number(value);

      if (!number)
      {
         throw ManifestError(message(where, ": {", name, "}: ", json::repr(value), " is not a number"));
      }

      if (*number < 0 || *number >= int64_t{1} << (CHAR_BIT * control.widths[i]))
      {
         throw ManifestError(message(where, ": {", name, "}: ", *number, " does not fit ", control.widths[i],
                                     " byte(s)"));
      }

      for (int byte = 0; byte < control.widths[i]; byte++)
      {
         int part = static_cast<int>(*number >> (CHAR_BIT * byte)) & UCHAR_MAX;

         if (part == kEnd)
         {
            throw ManifestError(message(where, ": {", name,
                                        "}: an argument byte of 0xFF would read as the end of the text"));
         }

         codes.push_back(part);
      }
   }

   return codes;
}

Arguments field_placeholders(const std::vector<std::string>& names, const std::string& where)
{
   // For the message: the simple ones first, each group sorted.
   std::vector<std::string> controls;

   for (const auto& [name, code] : simple_controls())
   {
      controls.push_back(name);
   }

   for (const auto& [name, code] : control_codes())
   {
      controls.push_back(name);
   }

   Arguments arguments;

   for (const std::string& name : names)
   {
      if (!is_name(name, true))
      {
         throw ManifestError(
            message(where, ": placeholder name ", json::repr(name), " must be a lower-case identifier"));
      }

      if (contains(controls, name))
      {
         throw ManifestError(message(where, ": {", name, "} is a control (", join(controls, ", "), " are reserved)"));
      }

      if (arguments.contains(name))
      {
         throw ManifestError(message(where, ": placeholder {", name, "} is declared twice"));
      }

      if (arguments.size() >= static_cast<size_t>(kMaxFieldPlaceholders))
      {
         throw ManifestError(message(where, ": at most ", kMaxFieldPlaceholders, " field placeholders"));
      }

      arguments.emplace(name, kFirstFieldArgument + static_cast<int>(arguments.size()));
   }

   return arguments;
}

size_t length_at(const std::vector<int>& codes, size_t position)
{
   int code = codes[position];

   if (code == kPlaceholder)
   {
      return kEscapeHead;
   }

   if (code != kControl || position + 1 >= codes.size())
   {
      return 1;
   }

   size_t length = kEscapeHead;

   for (const auto& [name, control] : control_codes())
   {
      if (control.code == codes[position + 1])
      {
         length += static_cast<size_t>(std::accumulate(control.widths.begin(), control.widths.end(), 0));
      }
   }

   return length;
}

bool is_name(std::string_view text, bool allows_part)
{
   std::vector<std::string> parts = split(text, ':');
   auto is_whole = [](const std::string& part)
   {
      return !part.empty() && std::all_of(part.begin(), part.end(), [](char c) { return is_letter(c) || is_digit(c); });
   };

   return parts.size() <= (allows_part ? kNameParts : 1) && std::all_of(parts.begin(), parts.end(), is_whole) &&
          is_letter(parts.front().front());
}

} // namespace jasper::text_format
