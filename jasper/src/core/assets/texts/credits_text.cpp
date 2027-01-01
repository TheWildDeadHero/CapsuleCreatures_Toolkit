/// @file
/// See credits_text.h.
#include "assets/texts/credits_text.h"

#include <algorithm>
#include <map>
#include <optional>

#include "assets/asset_list.h"
#include "text.h"

namespace jasper::credits_text
{

namespace
{

/// The two parts of a page, as keys name them.
constexpr const char* kHead = "HEAD";
constexpr const char* kNames = "NAMES";

/// Digits of a page's number at least.
constexpr size_t kMinDigits = 2;

/// What a credits key says.
struct Place
{
   bool is_heading;
   int64_t number;
};

std::string small(std::string text)
{
   std::ranges::transform(text, text.begin(), [](char c)
   {
      return c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c;
   });
   return text;
}

/// Takes a word off the front of a text, whatever its case.
bool take(std::string_view& text, const std::string& word)
{
   if (small(std::string(text.substr(0, word.size()))) != small(word))
   {
      return false;
   }

   text.remove_prefix(word.size());
   return true;
}

/// Reads a key such as "text:CREDITS HEAD 01", or gives nothing for another one.
std::optional<Place> place_of(const std::string& key, const std::string& prefix)
{
   constexpr int kDecimal = 10;
   std::string_view rest = key;

   if (!take(rest, "text:" + prefix + " "))
   {
      return std::nullopt;
   }

   bool is_heading = take(rest, std::string(kHead) + " ");

   if ((!is_heading && !take(rest, std::string(kNames) + " ")) || rest.empty() ||
       rest.find_first_not_of("0123456789") != std::string_view::npos)
   {
      return std::nullopt;
   }

   std::optional<int64_t> number = whole_number(rest, kDecimal);
   return number ? std::optional(Place{is_heading, *number}) : std::nullopt;
}

bool is_credits(const json::Value& asset, const std::string& prefix)
{
   const json::Object* text = asset.object();
   return text != nullptr && text->get("kind").is("text") && place_of(text->text_or("key", ""), prefix).has_value();
}

json::Object text_asset(const std::string& prefix, const char* part, const std::string& number,
                        const std::string& text)
{
   return {{"key", message("text:", prefix, " ", part, " ", number)}, {"kind", "text"}, {"text", text}};
}

} // namespace

bool is_credits_key(const std::string& key, const std::string& prefix)
{
   return place_of(key, prefix).has_value();
}

std::vector<Page> pages_of(const Document& manifest, const std::string& prefix)
{
   std::map<int64_t, Page> pages;

   for (const json::Object* asset : asset_list::assets(manifest.data(), "text"))
   {
      if (std::optional<Place> place = place_of(asset->text_or("key", ""), prefix))
      {
         Page& page = pages[place->number];
         (place->is_heading ? page.heading : page.names) = asset->text_or("text", "");
      }
   }

   std::vector<Page> found;
   std::ranges::transform(pages, std::back_inserter(found), [](const auto& entry) { return entry.second; });
   return found;
}

void set_pages(Document& manifest, const std::vector<Page>& pages, const std::string& prefix)
{
   std::vector<json::Value>& all = manifest.edit_data().array_or_new("assets").edit_all();
   auto is_old = [&](const json::Value& asset) { return is_credits(asset, prefix); };
   auto first = std::ranges::find_if(all, is_old) - all.begin();
   std::erase_if(all, is_old);
   first = std::min(first, static_cast<ptrdiff_t>(all.size()));

   size_t digits = std::max(kMinDigits, std::to_string(pages.size()).size());
   std::vector<json::Value> added;

   for (size_t i = 0; i < pages.size(); i++)
   {
      std::string number = std::to_string(i + 1);
      number.insert(0, digits - number.size(), '0');
      added.emplace_back(text_asset(prefix, kHead, number, pages[i].heading));
      added.emplace_back(text_asset(prefix, kNames, number, pages[i].names));
   }

   all.insert(all.begin() + first, added.begin(), added.end());

   for (size_t i = 0; i < added.size(); i++)
   {
      asset_list::check_new_key(manifest.data(), added[i].object()->get("key"), static_cast<size_t>(first) + i);
   }
}

std::vector<Page> parse(const std::string& source)
{
   std::vector<Page> pages;
   std::vector<std::string> block;
   std::vector<std::string> lines = split(source, '\n');
   lines.emplace_back();

   for (const std::string& line : lines)
   {
      if (!trimmed(line).empty())
      {
         // The blanks at a line's start may be meant, those at its end are not.
         block.push_back(line.substr(0, line.find(trimmed(line)) + trimmed(line).size()));
      }
      else if (!block.empty())
      {
         std::string heading = trimmed(block.front());
         block.erase(block.begin());
         pages.push_back({heading, join(block, "\n")});
         block.clear();
      }
   }

   return pages;
}

std::string format(const std::vector<Page>& pages)
{
   std::vector<std::string> blocks;
   std::ranges::transform(pages, std::back_inserter(blocks), [](const Page& page)
   {
      return page.names.empty() ? page.heading : page.heading + "\n" + page.names;
   });
   return join(blocks, "\n\n") + (pages.empty() ? "" : "\n");
}

} // namespace jasper::credits_text
