/// @file
/// A menu run with a script's keys, frame by frame.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "assets/boxes/typing_run.h"
#include "compilers/assets/asset_records.h"
#include "compilers/images.h"
#include "json/value.h"

namespace jasper
{

/// A list's scroll arrows in a frame.
struct MenuArrows
{
   bool has_up = false;     ///< Whether the upper one shows.
   bool has_down = false;   ///< Whether the lower one shows.
   int up_shift = 0;        ///< Pixels the upper one is moved down.
   int down_shift = 0;      ///< Pixels the lower one is moved down.
};

struct MenuRun
{
   /// Most frames of a run.
   static constexpr int kMostFrames = 3600;

   /// Something that happened.
   struct Event
   {
      int frame;
      std::string text;
   };

   struct Answer
   {
      int option;
      int frame;
   };

   json::Object style;                      ///< The style with the window the menu opened in.
   int width = 0;                           ///< Pixels across the window.
   int height = 0;                          ///< Pixels down it.
   std::vector<TypingRun::Pixels> frames;   ///< The window after each frame.
   std::vector<int> cursors;                ///< The option under the cursor after each frame.
   std::vector<int> scrolls;                ///< The first option on show after each frame.
   std::vector<MenuArrows> arrows;          ///< The arrows after each frame; empty for a menu without.
   std::vector<Event> events;
   std::optional<Answer> answer;

   /// Runs a style's menu with its preview's keys.
   /// @param items         the options' texts
   /// @param folder        the manifest's folder
   /// @param placeholders  what placeholders stand for
   static MenuRun of(const json::Object& style, const CompiledFont& font, const std::vector<CodePage::Codes>& items,
                     const std::filesystem::path& folder, const text_picture::StandIns& placeholders = {});

   /// The screen after a frame, or after the nearest one there is.
   PixelImage draw(int frame, const std::filesystem::path& folder) const;

   /// How long it ran and what happened.
   std::string text() const;
};

} // namespace jasper
