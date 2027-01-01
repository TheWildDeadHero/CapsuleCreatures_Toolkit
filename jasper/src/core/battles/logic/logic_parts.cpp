/// @file
/// See logic_parts.h.
#include "battles/logic/logic_parts.h"

#include <string_view>

#include "battles/entry_tools.h"
#include "compilers/effects/effect_formatter.h"
#include "compilers/effects/effect_parser.h"
#include "compilers/manifests.h"
#include "text.h"

namespace jasper::battle_edits::logic_parts
{

namespace
{

/// Reads source, with what is wrong told as a refused edit.
template <typename Parse>
json::Value read(const Parse& parse)
{
   try
   {
      return parse();
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }
}

std::string without_line_ends(std::string text)
{
   text.erase(text.find_last_not_of('\n') + 1);
   return text;
}

} // namespace

json::Object statement(const std::string& text)
{
   return *read([&] { return effects::parse_statement(text); }).object();
}

json::Value expression(const std::string& text)
{
   return read([&] { return effects::parse_expression(text); });
}

std::string text_of(const json::Object& statement)
{
   return without_line_ends(effects::format_body({statement}));
}

std::string handler_text(const json::Object& handler)
{
   json::Object named = {{"kind", "field"}, {kName, "x"}};
   json::Object owner = {{"owner", named}, {"handlers", json::Array{handler}}};
   std::vector<std::string> lines = split(owner_text(owner), '\n');
   std::vector<std::string> kept;

   // The first and the last line are the owner's.
   for (size_t i = 1; i + 1 < lines.size(); i++)
   {
      bool is_indented = lines[i].starts_with(effects::kSourceIndent);
      kept.push_back(is_indented ? lines[i].substr(std::string_view(effects::kSourceIndent).size()) : lines[i]);
   }

   return join(kept, "\n");
}

std::string owner_text(const json::Object& owner)
{
   json::Object bare = owner;
   bare.remove("schema");
   return without_line_ends(effects::format_logic(bare));
}

} // namespace jasper::battle_edits::logic_parts
