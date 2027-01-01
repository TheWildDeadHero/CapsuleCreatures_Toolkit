/// @file
/// See page_text.h.
#include "assets/texts/page_text.h"

#include <algorithm>

#include "assets/asset_list.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::page_text
{

std::vector<std::optional<int>> cells(const CodePage& page, const std::string& line)
{
   std::vector<std::optional<int>> found;

   for (const CodePage::Piece& piece : page.pieces(line))
   {
      if (piece.codes == nullptr)
      {
         found.emplace_back();
      }
      else
      {
         found.insert(found.end(), piece.codes->begin(), piece.codes->end());
      }
   }

   return found;
}

std::vector<std::string> check(const CodePage& page, const std::string& text, size_t columns,
                               std::optional<size_t> rows)
{
   std::vector<std::string> found;
   std::vector<std::string> missing = page.missing_plain(text);
   std::ranges::sort(missing);
   std::ranges::transform(missing, missing.begin(), [](const std::string& part) { return json::repr(part); });

   if (!missing.empty())
   {
      found.push_back(message(kError, " not in the code page ", json::repr(page.id()), ": ", join(missing, " ")));
   }

   std::vector<std::string> lines = split(text, '\n');

   for (size_t i = 0; i < lines.size(); i++)
   {
      if (size_t width = cells(page, lines[i]).size(); width > columns)
      {
         found.push_back(message("line ", i + 1, " is ", width, " characters; ", columns, " fit"));
      }
   }

   if (rows && lines.size() > *rows)
   {
      found.push_back(message(lines.size(), " lines; ", *rows, " fit"));
   }

   return found;
}

void set_text(Document& manifest, const std::string& key, const std::string& text)
{
   const json::Object* asset = asset_list::find(manifest.data(), key);

   if (asset == nullptr)
   {
      asset_list::add(manifest, {{"key", key}, {"kind", "text"}, {"text", text}});
      return;
   }

   if (!asset->get("kind").is("text"))
   {
      throw DocumentError(message(json::repr(key), " is a ", json::words(asset->get("kind")), ", not a text"));
   }

   asset_list::edit(manifest, key).set("text", text);
}

} // namespace jasper::page_text
