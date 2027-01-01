/// @file
/// See linked_symbols.h.
#include "project/linked_symbols.h"

#include <algorithm>
#include <array>
#include <charconv>

#include "text.h"

namespace jasper::linked_symbols
{

namespace
{

constexpr int kHex = 16;

/// The module of what is in none.
constexpr const char* kOther = "other";

/// The start of a mangled name, and the engine's namespace.
constexpr std::string_view kMangled = "_Z";
constexpr std::string_view kEngine = "capsule";

/// Namespaces of the engine that are in a module of another name.
constexpr std::array<std::pair<std::string_view, std::string_view>, 4> kNamespaceModules = {{
   {"rng", "core"}, {"clock", "core"}, {"rules", "battle"}, {"video", "gfx"},
}};

/// Kinds of symbols that take no memory of their own: fixed values, debugging, weak references to nothing.
constexpr std::string_view kSkippedKinds = "aANnUwv-";

/// @name Parts of names as the Itanium C++ ABI writes them
///@{
/// What comes before the name of a guard variable, a virtual table and the like.
constexpr std::array<std::string_view, 7> kSpecial = {"GV", "TV", "TI", "TS", "TT", "TH", "TW"};
constexpr std::string_view kStandard = "St";
constexpr std::string_view kAnonymous = "_GLOBAL__N_1";
constexpr std::string_view kQualifiers = "rVKRO";
constexpr char kNested = 'N';
constexpr char kLocal = 'Z';
constexpr char kInternal = 'L';
///@}

/// Reads one name with its length before it, such as 7capsule, and adds it to the scopes.
/// @return whether there was one
bool read_name(std::string_view& rest, std::vector<std::string>& scopes)
{
   std::string_view name = rest;
   name.remove_prefix(name.starts_with(kInternal) ? 1 : 0);
   size_t length = 0;
   auto [end, problem] = std::from_chars(name.data(), name.data() + name.size(), length);

   if (problem != std::errc())
   {
      return false;
   }

   name.remove_prefix(static_cast<size_t>(end - name.data()));
   rest = name.substr(std::min(length, name.size()));
   name = name.substr(0, length);

   if (name != kAnonymous)
   {
      scopes.emplace_back(name);
   }

   return true;
}

/// Drops what stands before the name of a table, a guard variable or something inside a function.
void skip_special(std::string_view& rest)
{
   while (true)
   {
      auto prefix = std::ranges::find_if(kSpecial, [&](std::string_view text) { return rest.starts_with(text); });

      if (prefix != kSpecial.end())
      {
         rest.remove_prefix(prefix->size());
      }
      else if (rest.starts_with(kLocal))
      {
         rest.remove_prefix(1);
      }
      else
      {
         return;
      }
   }
}

/// The symbol that a piece of linker glue between ARM and Thumb code leads to, or the name itself.
std::string_view target_of(std::string_view name)
{
   constexpr std::string_view kStart = "__";

   for (std::string_view end : {"_from_arm", "_from_thumb"})
   {
      if (name.starts_with(kStart) && name.ends_with(end) && name.size() > kStart.size() + end.size())
      {
         return name.substr(kStart.size(), name.size() - kStart.size() - end.size());
      }
   }

   return name;
}

/// A line of the listing: the address, the size, the kind and the name.
struct Line
{
   int64_t size;
   char kind;
   std::string_view name;
};

constexpr std::string_view kHexDigits = "0123456789abcdefABCDEF";

std::optional<int64_t> hex_number(std::string_view text)
{
   bool is_hex = !text.empty() && text.find_first_not_of(kHexDigits) == std::string_view::npos;
   return is_hex ? whole_number(text, kHex) : std::nullopt;
}

std::optional<Line> parse_line(std::string_view line)
{
   constexpr size_t kFields = 4;
   constexpr std::string_view kBlanks = " \t";

   // An address starts the line; nothing follows the name.
   std::array<std::string_view, kFields> fields;

   for (size_t i = 0; i < kFields; i++)
   {
      line.remove_prefix(i > 0 ? std::min(line.find_first_not_of(kBlanks), line.size()) : 0);
      size_t end = std::min(line.find_first_of(kBlanks), line.size());
      fields[i] = line.substr(0, end);
      line.remove_prefix(end);
   }

   auto [address, size, kind, name] = fields;
   std::optional<int64_t> bytes = hex_number(size);

   if (!hex_number(address) || !bytes || kind.size() != 1 || name.empty() || !line.empty())
   {
      return std::nullopt;
   }

   return Line{*bytes, kind.front(), name};
}

} // namespace

std::vector<std::string> scopes_of(std::string_view name)
{
   std::vector<std::string> scopes;

   if (!name.starts_with(kMangled))
   {
      return scopes;
   }

   std::string_view rest = name.substr(kMangled.size());
   skip_special(rest);
   bool is_nested = rest.starts_with(kNested);

   if (is_nested)
   {
      rest.remove_prefix(1);
      rest.remove_prefix(std::min(rest.find_first_not_of(kQualifiers), rest.size()));
   }

   if (rest.starts_with(kStandard))
   {
      rest.remove_prefix(kStandard.size());
      scopes.emplace_back("std");
   }

   // A name in no namespace is one name; a nested one ends at its template arguments or its end.
   while (read_name(rest, scopes) && is_nested)
   {
   }

   return scopes;
}

std::optional<std::string> module_of(std::string_view name, const std::vector<std::string>& modules)
{
   size_t start = name.find(kMangled);

   if (start == std::string_view::npos)
   {
      return std::nullopt;
   }

   std::vector<std::string> scopes = scopes_of(target_of(name.substr(start)));

   if (scopes.size() <= 1 || scopes.front() != kEngine)
   {
      return std::nullopt;
   }

   auto other = std::ranges::find(kNamespaceModules, scopes[1], &std::pair<std::string_view, std::string_view>::first);
   std::string module = other != kNamespaceModules.end() ? std::string(other->second) : scopes[1];
   return contains(modules, module) ? std::optional(module) : std::nullopt;
}

std::map<std::string, int64_t> bytes_by_module(const std::string& listing, const std::vector<std::string>& modules)
{
   std::map<std::string, int64_t> found;

   for (const std::string& text : lines_of(listing))
   {
      std::optional<Line> line = parse_line(text);

      if (line && kSkippedKinds.find(line->kind) == std::string_view::npos)
      {
         found[module_of(line->name, modules).value_or(kOther)] += line->size;
      }
   }

   return found;
}

} // namespace jasper::linked_symbols
