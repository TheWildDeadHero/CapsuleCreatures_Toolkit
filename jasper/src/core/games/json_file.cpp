/// @file
/// See json_file.h.
#include "games/json_file.h"

#include <algorithm>

#include "documents/empty_documents.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr size_t kCharactersShown = 80;
constexpr size_t kGroupSize = 200;

} // namespace

JsonPart::JsonPart(json::Value value) : value_(std::move(value))
{
}

JsonPart::JsonPart(json::Value value, size_t start, size_t end) :
   value_(std::move(value)), range_(std::pair(start, end))
{
}

size_t JsonPart::count() const
{
   if (const json::Array* list = value_.array())
   {
      return list->size();
   }

   return value_.object() != nullptr ? value_.object()->size() : 0;
}

bool JsonPart::opens() const
{
   return count() > 0;
}

std::string JsonPart::summary() const
{
   if (range_)
   {
      return message("(", range_->second - range_->first, " of ", count(), ")");
   }

   if (value_.object() != nullptr)
   {
      return message("{", count(), " keys}");
   }

   if (value_.array() != nullptr)
   {
      return message("[", count(), " items]");
   }

   std::string text = json::format_flat(value_);
   return character_count(text) <= kCharactersShown ? text : first_characters(text, kCharactersShown - 1) + "\u2026";
}

std::vector<std::pair<std::string, JsonPart>> JsonPart::inside() const
{
   if (range_)
   {
      return entries(range_->first, range_->second);
   }

   size_t total = count();

   if (total <= kGroupSize)
   {
      return entries(0, total);
   }

   std::vector<std::pair<std::string, JsonPart>> groups;

   for (size_t start = 0; start < total; start += kGroupSize)
   {
      size_t end = std::min(start + kGroupSize, total);
      std::string span = message(start, "-", end - 1);
      groups.emplace_back(value_.array() != nullptr ? "[" + span + "]" : span + " (keys)",
                          JsonPart(value_, start, end));
   }

   return groups;
}

std::vector<std::pair<std::string, JsonPart>> JsonPart::entries(size_t start, size_t end) const
{
   std::vector<std::pair<std::string, JsonPart>> found;

   for (size_t i = start; i < end; i++)
   {
      if (const json::Array* list = value_.array())
      {
         found.emplace_back(message("[", i, "]"), JsonPart((*list)[i]));
      }
      else
      {
         const json::Object::Entry& entry = value_.object()->begin()[static_cast<std::ptrdiff_t>(i)];
         found.emplace_back(entry.first, JsonPart(entry.second));
      }
   }

   return found;
}

JsonFile JsonFile::open(const std::filesystem::path& path)
{
   try
   {
      std::string text = read_text_file(path);
      size_t size = text.size();
      return {real_path(path), json::parse(text), size};
   }
   catch (const StudioError& e)
   {
      throw DocumentError(message(path.filename().string(), ": ", e.what()));
   }
}

bool JsonFile::is_other(const std::filesystem::path& path, std::string_view wanted)
{
   try
   {
      return open(path).schema() != wanted;
   }
   catch (const DocumentError&)
   {
      return false;
   }
}

std::string JsonFile::schema() const
{
   return data.object() != nullptr ? data.object()->text_or("schema", "") : "";
}

std::string JsonFile::banner() const
{
   std::string kind = schema();
   return message(path.filename().string(), " (", size, " bytes, ", kind.empty() ? "no schema" : "schema " + kind,
                  "): read-only here; ",
                  empty_documents::knows(kind) ? "a studio editor opens it for editing"
                                               : "no studio editor: importer / game data, shown read-only");
}

} // namespace jasper
