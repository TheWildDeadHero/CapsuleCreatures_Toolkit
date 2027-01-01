/// @file
/// See contributions.h.
#include "plugins/contributions.h"

#include <map>
#include <regex>

#include "collections.h"
#include "text.h"

namespace jasper
{

namespace
{

/// One thing in the answer: its values by their places.
class Row
{
public:
   explicit Row(const json::Array& values) : values_(values)
   {
   }

   std::string text(size_t column) const
   {
      const std::string* found = value(column).text();
      return found != nullptr ? *found : "";
   }

   std::vector<std::string> texts(size_t column) const
   {
      const json::Array* found = value(column).array();
      return found != nullptr ? found->texts() : std::vector<std::string>();
   }

   bool flag(size_t column) const
   {
      const bool* found = value(column).flag();
      return found != nullptr && *found;
   }

   const json::Value& value(size_t column) const
   {
      static const json::Value nothing;
      return column < values_.size() ? values_[column] : nothing;
   }

private:
   const json::Array& values_;
};

/// The places of the values every row starts with, and of those after them.
enum Column : size_t
{
   kPlugin,
   kId,
   kTitle,
   kFourth,
   kFifth,
   kSixth,
};

/// What each row of a list in the answer gives.
template <typename Read>
auto rows(const json::Object& answer, const char* kind, Read read)
{
   std::vector<decltype(read(std::declval<const Row&>()))> found;

   if (const json::Array* list = answer.array(kind))
   {
      for (const json::Value& entry : *list)
      {
         if (entry.array() != nullptr)
         {
            found.push_back(read(Row(*entry.array())));
         }
      }
   }

   return found;
}

bool flag_of(const json::Object& object, const char* key)
{
   const bool* found = object.get(key).flag();
   return found != nullptr && *found;
}

std::optional<std::string> text_of(const json::Object& object, const char* key)
{
   const std::string* found = object.text(key);
   return found != nullptr ? std::optional(*found) : std::nullopt;
}

CommandArgument argument_of(const json::Object* described)
{
   static const std::map<std::string, ArgumentKind, std::less<>> kinds = {
      {"list", ArgumentKind::List}, {"repeated", ArgumentKind::Repeated}, {"switch", ArgumentKind::Switch}};
   auto kind = kinds.find(described->text_or("kind", ""));
   return {.name = described->text_or("name", ""),
           .flag = text_of(*described, "flag"),
           .help = described->text_or("help", ""),
           .kind = kind != kinds.end() ? kind->second : ArgumentKind::Text,
           .choices = described->texts("choices"),
           .is_required = flag_of(*described, "required"),
           .usual = text_of(*described, "default")};
}

/// The endings of a file filter such as "CSV files (*.csv);;All files (*)": those of its first kind.
std::vector<std::string> endings_of(const std::string& filter)
{
   static const std::regex pattern(R"(\*(\.[^\s()*;]+))");
   std::string first = filter.substr(0, filter.find(";;"));
   std::vector<std::string> found;

   for (std::sregex_iterator match(first.begin(), first.end(), pattern), end; match != end; ++match)
   {
      found.push_back((*match)[1]);
   }

   return found;
}

Contributions::Pair pair_of(const Row& row)
{
   return {row.text(0), row.text(1)};
}

} // namespace

Contributions Contributions::of(const json::Value& answer)
{
   Contributions made;

   if (answer.object() == nullptr)
   {
      return made;
   }

   const json::Object& given = *answer.object();
   made.follows_renames = flag_of(given, "follows_renames");
   made.checks_worlds = flag_of(given, "checks_worlds");
   made.checks_bestiaries = flag_of(given, "checks_bestiaries");
   made.loaded = given.texts("loaded");
   made.errors = rows(given, "errors", pair_of);
   made.templates = rows(given, "templates", pair_of);

   made.windows = rows(given, "panels", [](const Row& row)
   {
      return PluginWindow{row.text(kPlugin), row.text(kId), row.text(kTitle), row.text(kFourth), row.texts(kFifth),
                          row.texts(kSixth)};
   });
   made.commands = rows(given, "commands", [](const Row& row)
   {
      // A command has its group and its name where others have their id and title.
      const json::Array* arguments = row.value(kFifth).array();
      return PluginCommand{row.text(kPlugin), row.text(kId), row.text(kTitle), row.text(kFourth),
                           arguments != nullptr ? mapped(arguments->objects(), argument_of)
                                                : std::vector<CommandArgument>()};
   });
   made.formats = rows(given, "formats", [](const Row& row)
   {
      return PluginFormat{row.text(kPlugin), row.text(kId), row.text(kTitle), row.text(kFourth), row.flag(kFifth),
                          row.flag(kSixth)};
   });
   made.previews = rows(given, "previews", [](const Row& row)
   {
      return PluginPreview{row.text(kPlugin), row.text(kId), row.text(kTitle), row.texts(kFourth)};
   });
   made.importers = rows(given, "importers", [](const Row& row)
   {
      return BestiaryImporter{row.text(kPlugin), row.text(kId), row.text(kTitle), row.text(kFourth),
                              endings_of(row.text(kFifth))};
   });
   made.extras = rows(given, "others", [](const Row& row)
   {
      return PluginExtra{row.text(kPlugin), row.text(kId), row.text(kTitle)};
   });
   return made;
}

} // namespace jasper
