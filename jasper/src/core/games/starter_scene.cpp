/// @file
/// See starter_scene.h.
#include "games/starter_scene.h"

#include <algorithm>
#include <cctype>
#include <regex>
#include <vector>

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::starter_scene
{

namespace
{

constexpr const char* kSourceTemplate = "game.cpp.in";
constexpr const char* kPlayerTemplate = "player.json";

/// The mark in the source that the game's title replaces.
constexpr const char* kTitleMark = "@GAME_TITLE@";

constexpr const char* kSourceFile = "src/game.cpp";
constexpr const char* kSources = "sources";
constexpr const char* kKey = "key";
constexpr const char* kEditor = "editor";

/// The asset manifest of a game whose template has none.
constexpr const char* kAssetsFile = "data/assets.json";
constexpr const char* kAssetsSchema = "capsule.assets/1";
constexpr const char* kAssetsNote = "The game's art. sprite:PLAYER is the player's sprite in the first scene "
                                    "(src/game.cpp): simple shapes, replace them.";

constexpr size_t kRomTitleLength = 12;
constexpr const char* kDefaultRomTitle = "NEW GAME";
constexpr const char* kRomMaker = "00";

/// Characters inside the frame of the scene's text box.
constexpr size_t kTitleCells = 28;
constexpr const char* kDefaultTitle = "New game";

constexpr const char* kDefaultBuildName = "game";
constexpr const char* kBuildNamePrefix = "game_";

bool is_plain_letter_or_digit(char c)
{
   return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9');
}

/// The text with other characters as spaces, single ones, and none at the ends.
template <typename Keeps>
std::string spaced(const std::string& text, const Keeps& keeps)
{
   std::string out;

   for (char c : text)
   {
      if (c != ' ' && keeps(c))
      {
         out.push_back(c);
      }
      else if (!out.empty() && out.back() != ' ')
      {
         out.push_back(' ');
      }
   }

   return trimmed(out);
}

std::string source_text(const std::filesystem::path& templates, const std::string& name)
{
   std::filesystem::path path = templates / kSourceTemplate;
   std::string text = read_text_file(path);
   std::string title = title_text(name);
   std::string mark = kTitleMark;

   for (size_t at = text.find(mark); at != std::string::npos; at = text.find(mark, at + title.size()))
   {
      text.replace(at, mark.size(), title);
   }

   if (std::smatch left; std::regex_search(text, left, std::regex("@[A-Z_]+@")))
   {
      throw DocumentError(message(path.string(), ": ", left.str(), " is not a mark the Studio fills"));
   }

   return text;
}

/// Puts a key before another one, or at the end when that is missing.
void insert_before(json::Object& data, const std::string& key, json::Value value, std::string_view before)
{
   json::Object rebuilt;

   for (const auto& [name, held] : data)
   {
      if (name == before)
      {
         rebuilt.set(key, value);
      }

      rebuilt.set(name, held);
   }

   if (!rebuilt.contains(key))
   {
      rebuilt.set(key, std::move(value));
   }

   data = std::move(rebuilt);
}

void add_player(const std::filesystem::path& templates, const std::filesystem::path& game, json::Object& project,
                const std::string& name)
{
   json::Object player = json::load(templates / kPlayerTemplate);
   std::string named = project.text_or(kAssets, "");
   std::filesystem::path path = game / (named.empty() ? kAssetsFile : named);
   json::Object assets;

   if (!named.empty())
   {
      assets = json::load(path);

      if (!assets.get("schema").is(kAssetsSchema))
      {
         throw DocumentError(message(path.string(), ": not an asset manifest (", kAssetsSchema, ")"));
      }
   }
   else if (is_there(path))
   {
      throw DocumentError(message(path.string(), " exists already: a new game starts in a new folder"));
   }
   else
   {
      assets = {{"schema", kAssetsSchema}, {"id", name + "_assets"}, {kEditor, json::Object{{"notes", kAssetsNote}}},
                {kAssets, json::Array()}};
      insert_before(project, kAssets, kAssetsFile, kBattle);
   }

   for (const json::Object* asset : assets.objects(kAssets))
   {
      if (asset->get(kKey) == player.get(kKey))
      {
         throw DocumentError(message(path.string(), " has an asset ", json::repr(player.get(kKey)), " already"));
      }
   }

   assets.array_or_new(kAssets).add(std::move(player));
   json::save(path, assets);
}

} // namespace

std::string build_name(const std::string& name)
{
   std::string out;
   bool is_run = false;

   // Each run of other characters becomes one "_".
   for (char c : name)
   {
      bool fits = is_plain_letter_or_digit(c) || c == '_';

      if (fits || !is_run)
      {
         out.push_back(fits ? c : '_');
      }

      is_run = !fits;
   }

   out.erase(out.find_last_not_of('_') + 1);
   out.erase(0, out.find_first_not_of('_'));

   if (out.empty())
   {
      return kDefaultBuildName;
   }

   return std::isdigit(static_cast<unsigned char>(out.front())) ? kBuildNamePrefix + out : out;
}

std::string rom_title(const std::string& name)
{
   std::string title = spaced(capitals(name), is_plain_letter_or_digit);
   title = trimmed(title.substr(0, kRomTitleLength));
   return title.empty() ? kDefaultRomTitle : title;
}

std::string title_text(const std::string& name)
{
   std::string text = spaced(name, [](char c) { return c > ' ' && c <= '~' && c != '"' && c != '\\' && c != '@'; });
   text = trimmed(text.substr(0, kTitleCells));
   return text.empty() ? kDefaultTitle : text;
}

void add(const std::filesystem::path& templates, const std::filesystem::path& game, json::Object& project,
         const std::string& name)
{
   std::filesystem::path source = game / kSourceFile;

   if (is_there(source))
   {
      throw DocumentError(message(source.string(), " exists already: a new game starts in a new folder"));
   }

   std::string text = source_text(templates, name);
   add_player(templates, game, project, build_name(name));
   write_text_file(source, text);

   // After the manifest's own keys and before its data files, as the engine's games list them.
   json::Object rebuilt;
   json::Value rom = json::Object{{"title", rom_title(name)}, {"code", kRomCode}, {"maker", kRomMaker}};

   auto add_new = [&]
   {
      rebuilt.set(kRom, rom);
      rebuilt.set(kSources, json::Array{kSourceFile});
   };

   for (const auto& [key, value] : project)
   {
      if (key != kRom && key != kSources)
      {
         rebuilt.set(key, value);
      }

      if (key == kEditor)
      {
         add_new();
      }
   }

   if (!rebuilt.contains(kRom))
   {
      add_new();
   }

   project = std::move(rebuilt);
}

} // namespace jasper::starter_scene
