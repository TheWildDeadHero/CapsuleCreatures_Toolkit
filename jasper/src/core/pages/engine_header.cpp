/// @file
/// See engine_header.h.
#include "pages/engine_header.h"

#include <regex>

#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper::engine_header
{

namespace
{

constexpr const char* kHeaders = "include";
constexpr std::string_view kCountPrefix = "NUM_";

/// The body of an enum, or nothing when the header has none of this name.
std::string body_of(const std::string& text, const std::string& name)
{
   for (const std::string& start : {"enum class " + name, "enum " + name})
   {
      for (size_t at = text.find(start); at != std::string::npos; at = text.find(start, at + 1))
      {
         size_t after = at + start.size();
         size_t open = text.find_first_of("{;", after);
         bool is_whole = after < text.size() && std::string_view(" \n:{").find(text[after]) != std::string_view::npos;

         if (is_whole && open != std::string::npos && text[open] == '{')
         {
            size_t close = text.find("};", open);
            return close == std::string::npos ? std::string() : text.substr(open + 1, close - open - 1);
         }
      }
   }

   return {};
}

} // namespace

std::map<std::string, std::string> remarks(const std::filesystem::path& engine, const std::string& header,
                                           const std::string& name)
{
   static const std::regex kMember(R"(^\s*[\w:]+\*?\s+(\w+)\s*(?:=[^;]+|\{\})\s*;\s*///<\s*(.*)$)");
   std::string text = text_of(engine, header);
   size_t start = text.find(message("struct ", name, "\n"));
   std::map<std::string, std::string> found;

   if (start == std::string::npos)
   {
      return found;
   }

   constexpr int kRemark = 2;   // the group of the member's comment
   size_t end = std::min(text.find("\n};", start), text.size());

   for (const std::string& line : lines_of(text.substr(start, end - start)))
   {
      if (std::smatch parts; std::regex_match(line, parts, kMember))
      {
         auto remark = parts.begin() + kRemark;
         found[parts[1]] = trimmed(remark->str());
      }
   }

   return found;
}

std::vector<std::string> values(const std::filesystem::path& engine, const std::string& header, const std::string& name)
{
   std::string plain;

   for (const std::string& line : lines_of(body_of(text_of(engine, header), name)))
   {
      plain += line.substr(0, line.find("//")) + "\n";
   }

   std::vector<std::string> found;

   for (const std::string& part : split(plain, ','))
   {
      std::string value = trimmed(split_once(part, '=').first);

      if (!value.empty() && !value.starts_with(kCountPrefix))
      {
         found.push_back(value);
      }
   }

   return found;
}

std::string text_of(const std::filesystem::path& engine, const std::string& header)
{
   if (engine.empty())
   {
      return {};
   }

   try
   {
      return join(lines_of(read_text_file(engine / kHeaders / header)), "\n");
   }
   catch (const StudioError&)
   {
      return {};
   }
}

} // namespace jasper::engine_header
