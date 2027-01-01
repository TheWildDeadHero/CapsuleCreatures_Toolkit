/// @file
/// See icon_names.h.
#include "panels/icon_names.h"

#include <array>
#include <cctype>
#include <string>

#include "text.h"

namespace jasper
{

namespace
{

/// Words and the icon they stand for.
struct IconWords
{
   std::string_view words;   ///< In small letters.
   std::string_view icon;    ///< The icon's name in src/app/icons.rdef.
};

/// What the buttons begin with. Where two entries fit a label, the longer one counts.
constexpr auto kButtonIcons = std::to_array<IconWords>({
   {"add", "add"},
   {"append", "add"},
   {"declare", "add"},
   {"insert", "add"},
   {"remove", "remove"},
   {"take out", "remove"},
   {"exclude", "remove"},
   {"delete", "delete"},
   {"clear", "clear"},
   {"unset", "clear"},
   {"up", "up"},
   {"down", "down"},
   {"go", "go"},
   {"move", "go"},
   {"show on map", "find"},
   {"find", "find"},
   {"rename", "rename"},
   {"edit", "rename"},
   {"apply", "apply"},
   {"save", "save"},
   {"new", "new"},
   {"open", "open"},
   {"browse", "open"},
   {"scripts manifest", "open"},
   {"import", "import"},
   {"indexed sheet", "import"},
   {"read", "import"},
   {"fill from", "import"},
   {"from", "import"},
   {"copy from", "import"},
   {"export", "export"},
   {"copy", "copy"},
   {"duplicate", "copy"},
   {"reload", "reload"},
   {"repaint", "reload"},
   {"engine default", "reset"},
   {"reset", "reset"},
   {"take back", "reset"},
   {"pick", "choose"},
   {"choose", "choose"},
   {"use shared", "choose"},
   {"tilesets", "choose"},
   {"backdrop color", "choose"},
   {"select all", "select_all"},
   {"set", "settings"},
   {"convert", "convert"},
   {"replace", "convert"},
   {"migrate", "convert"},
   {"turn into", "convert"},
   {"check", "check"},
   {"play", "play"},
   {"run", "play"},
   {"pause", "pause"},
   {"stop", "stop"},
   {"record", "record"},
   {"render", "audio"},
   {"build", "build"},
   {"build and debug", "debug"},
   {"show build log", "listing"},

   // The map editor's tools beside the painting ones.
   {"events", "events"},
   {"objects", "objects"},
   {"encounters", "encounters"},
   {"override sets", "overrides"},
});

constexpr auto kPageIcons = std::to_array<IconWords>({
   {"world", "world"},
   {"assets", "assets"},
   {"scripts", "scripts"},
   {"battle", "battle"},
   {"project", "project"},
   {"audio", "audio"},
});

/// Whether a label begins with these words, and not only with a part of the last one.
bool begins_with_words(std::string_view label, std::string_view words)
{
   return label.starts_with(words) &&
          (label.size() == words.size() || std::isalnum(static_cast<unsigned char>(label[words.size()])) == 0);
}

} // namespace

std::string_view icon_of_button(std::string_view label)
{
   std::string small = lowered(label);
   IconWords best;

   for (const IconWords& entry : kButtonIcons)
   {
      if (entry.words.size() > best.words.size() && begins_with_words(small, entry.words))
      {
         best = entry;
      }
   }

   return best.icon;
}

std::string_view icon_of_page(std::string_view title)
{
   std::string small = lowered(title);

   for (const IconWords& entry : kPageIcons)
   {
      if (entry.words == small)
      {
         return entry.icon;
      }
   }

   return {};
}

std::vector<std::string_view> icons_in_use()
{
   std::vector<std::string_view> names;

   for (const IconWords& entry : kButtonIcons)
   {
      names.push_back(entry.icon);
   }

   for (const IconWords& entry : kPageIcons)
   {
      names.push_back(entry.icon);
   }

   return names;
}

} // namespace jasper
