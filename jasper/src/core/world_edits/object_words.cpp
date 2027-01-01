/// @file
/// See object_words.h.
#include "world_edits/object_words.h"

#include <algorithm>
#include <map>

#include "compilers/object_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "text.h"
#include "unicode.h"
#include "world_edits/event_edits.h"
#include "world_edits/object_checks.h"
#include "world_edits/object_edits.h"
#include "worlds/map_cells.h"
#include "worlds/world.h"

namespace jasper::object_words
{

namespace
{

std::string words_of(const json::Object& of, const char* key, const json::Value& missing = {})
{
   return json::words(of.get(key, missing));
}

/// Whether a field is said: a page also says what is the default, as it replaces the object's own.
bool is_said(const json::Object& of, const char* key, const json::Value& normal, bool is_page)
{
   return of.contains(key) && (is_page || of.get(key) != normal);
}

/// The movement options that are on, then those that are off.
std::string options_words(const json::Object& options)
{
   std::vector<std::string> on;
   std::vector<std::string> off;

   for (const auto& [name, value] : options)
   {
      if (value == json::Value(true))
      {
         on.push_back(name);
      }
      else if (value == json::Value(false))
      {
         off.push_back("no " + name);
      }
   }

   on.insert(on.end(), off.begin(), off.end());
   return on.empty() ? "default" : join(on, ", ");
}

/// The parts of an object about how it moves.
std::vector<std::string> motion(const json::Object& of, bool is_page)
{
   std::vector<std::string> parts;

   if (is_said(of, "speed", object_format::kDefaultSpeed, is_page))
   {
      parts.push_back("speed " + words_of(of, "speed"));
   }

   if (is_said(of, "frequency", object_format::kDefaultFrequency, is_page))
   {
      parts.push_back("frequency " + words_of(of, "frequency"));
   }

   if (const json::Object* options = of.child("options"); options != nullptr && (is_page || !options->empty()))
   {
      parts.push_back("options " + options_words(*options));
   }

   if (const json::Object* route = of.child("route"))
   {
      size_t count = route->array("steps") != nullptr ? route->array("steps")->size() : 0;
      parts.push_back(message("route of ", count, " step(s)",
                              route->get("repeat", true).is_truthy() ? "" : ", once"));
   }

   if (is_said(of, "trigger", object_checks::kAction, is_page))
   {
      parts.push_back("trigger " + words_of(of, "trigger"));
   }

   return parts;
}

/// A range as "1x2", or nothing.
std::optional<std::string> range_words(const json::Value& value)
{
   constexpr size_t kAxes = 2;
   const json::Array* sides = value.array();
   bool is_range = sides != nullptr && sides->size() == kAxes;
   return is_range ? std::optional(message(json::words((*sides)[0]), "x", json::words((*sides)[1]))) : std::nullopt;
}

/// A movement's settings in parentheses, or nothing.
std::string settings_words(const json::Object& of)
{
   const json::Object* given = of.child("movement_args");

   if (given == nullptr || given->empty())
   {
      return "";
   }

   std::vector<std::string> parts;

   for (const auto& [key, value] : *given)
   {
      if (value == json::Value(true))
      {
         std::string words = key;
         std::ranges::replace(words, '_', ' ');
         parts.push_back(words);
         continue;
      }

      std::vector<std::string> listed;

      if (value.array() != nullptr)
      {
         std::ranges::transform(*value.array(), std::back_inserter(listed), json::words);
      }

      parts.push_back(message(key, " ", value.array() != nullptr ? join(listed, ", ") : json::words(value)));
   }

   return message(" (", join(parts, "; "), ")");
}

/// The conditions of a page.
std::string condition_words(const json::Value& value)
{
   const json::Object* when = value.object();

   if (when == nullptr)
   {
      return "?";
   }

   std::vector<std::string> parts;

   if (when->contains("flag"))
   {
      parts.push_back(words_of(*when, "flag"));
   }

   if (when->contains("var"))
   {
      parts.push_back(message(words_of(*when, "var"), when->get("equal").is_truthy() ? " == " : " >= ",
                              words_of(*when, "value", "?")));
   }

   if (when->get("self").is_truthy())
   {
      bool is_list = when->array("self") != nullptr;
      parts.push_back("self " + (is_list ? join(when->texts("self"), "+") : words_of(*when, "self")));
   }

   return parts.empty() ? "nothing" : join(parts, ", ");
}

/// A reference as the engine compares it: its name in capitals, with single spaces.
std::string canonical(const std::string& reference)
{
   auto [kind, name] = split_once(reference, ':');
   return message(kind, ":", single_spaced(capitals(name)));
}

/// What is wrong with one object of a map.
class ObjectReport
{
public:
   ObjectReport(const std::string& map, const object_edits::Row& row)
      : label_(message("map ", map, ": object ", row.index, " (", row.name(), ")"))
   {
   }

   void add(const char* level, const std::string& words)
   {
      lines.push_back(message(level, ": ", label_, words));
   }

   std::vector<std::string> lines;

private:
   std::string label_;
};

} // namespace

std::string describe(const json::Object& object)
{
   std::string movement = words_of(object, "movement", object_checks::kStanding);

   if (object_checks::is_ranged(movement))
   {
      std::optional<std::string> range = range_words(object.get("range", json::Array{1, 1}));
      movement += range ? " " + *range : "";
   }

   std::vector<std::string> parts = {message(words_of(object, "sprite", "?"), ", ", movement, settings_words(object),
                                             ", facing ", words_of(object, "facing", "down"))};
   std::vector<std::string> moves = motion(object, false);
   parts.insert(parts.end(), moves.begin(), moves.end());

   if (const json::Object* spotter = object.child("spotter"))
   {
      parts.push_back(message("spotter, sight ", words_of(*spotter, "sight"),
                              spotter->contains("until") ? " until " + words_of(*spotter, "until") : ""));
   }

   if (object.contains("script"))
   {
      parts.push_back("talk: " + words_of(object, "script"));
   }

   if (object.contains("flag"))
   {
      parts.push_back("hidden while " + words_of(object, "flag"));
   }

   if (object.get("self_switches").is_truthy())
   {
      parts.push_back("self switches");
   }

   if (size_t pages = object_edits::pages(object).size(); pages > 0)
   {
      parts.push_back(message(pages, " page(s)"));
   }

   if (object.get("elevation").is_truthy())
   {
      parts.push_back("level " + words_of(object, "elevation"));
   }

   return join(parts, "; ");
}

std::string describe_page(const json::Object& page)
{
   std::string head = message("when ", condition_words(page.get("when")), ": ");

   if (page.get("hidden").is_truthy())
   {
      return head + "hidden";
   }

   std::vector<std::string> parts;

   for (const char* key : {"sprite", "movement", "facing", "script"})
   {
      if (page.contains(key))
      {
         parts.push_back(message(key, " ", words_of(page, key)));
      }
   }

   if (page.contains("range"))
   {
      parts.push_back("range " + range_words(page.get("range")).value_or("?"));
   }

   std::vector<std::string> moves = motion(page, true);
   parts.insert(parts.end(), moves.begin(), moves.end());
   return head + (parts.empty() ? "nothing" : join(parts, ", "));
}

// -- problems ---------------------------------------------------------------------------------------------------------

std::vector<std::string> problems(World& world, const std::optional<std::string>& error,
                                  const std::optional<std::set<std::string>>& sprites,
                                  const std::vector<std::string>& maps)
{
   std::vector<std::string> found;

   if (error)
   {
      found.push_back("error: " + *error);
   }

   for (const std::string& name : maps)
   {
      if (world.map_problem(name))
      {
         continue;
      }

      const json::Object& map = world.map(name).data();
      std::vector<Cell> warps;

      for (const json::Object& warp : event_edits::events(map, EventKind::Warp))
      {
         if (std::optional<Cell> cell = event_edits::cell_of(warp))
         {
            warps.push_back(*cell);
         }
      }

      bool is_stacked = map.get(object_edits::kStacked) == json::Value(true);
      std::unordered_map<Cell, std::string, CellHash> standing;

      for (const object_edits::Row& row : object_edits::rows(map))
      {
         std::optional<Cell> cell = event_edits::cell_of(row.object);

         if (!cell)
         {
            continue;
         }

         ObjectReport report(name, row);

         if (auto [other, is_first] = standing.try_emplace(*cell, row.name()); is_stacked && !is_first)
         {
            report.add("info", message(" shares its cell with ", other->second,
                                       " (stacked objects: the game's flags keep one there at a time)"));
         }

         std::optional<int64_t> attributes = map_cells::get_attribute(map, *cell);

         if (attributes && attribute_cell::get(*attributes, AttributeField::Collision) != 0)
         {
            report.add("warning", " stands on a cell with collision");
         }

         // The walker passes through it, so it hides no warp.
         const json::Object* options = row.object.child("options");
         bool is_open = options != nullptr && options->get("through") == json::Value(true);
         const std::string* sprite = row.object.text("sprite");

         if (sprites && sprite != nullptr && !sprites->contains(canonical(*sprite)))
         {
            report.add("warning", message(": the game's assets have no ", *sprite, "; it would be invisible (",
                                          is_open ? "the walker passes through it" : "but still solid", ")"));
         }

         if (!is_open && std::ranges::find(warps, *cell) != warps.end())
         {
            report.add("info", " stands on a warp, which the walker cannot reach while it is there");
         }

         found.insert(found.end(), report.lines.begin(), report.lines.end());
      }
   }

   return found;
}

std::optional<std::set<std::string>> sprites(const World& world)
{
   std::optional<std::filesystem::path> file = project_manifest::file_beside_world(world.file().path(), "assets");
   json::Object assets;

   if (!file)
   {
      return std::nullopt;
   }

   try
   {
      assets = json::load(*file);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }

   std::set<std::string> found;

   for (const json::Object* asset : assets.objects("assets"))
   {
      std::string key = asset->text_or("key", "");

      if (capitals(key).starts_with(capitals(object_checks::kSpritePrefix)))
      {
         found.insert(canonical(key));
      }
   }

   return found;
}

} // namespace jasper::object_words
