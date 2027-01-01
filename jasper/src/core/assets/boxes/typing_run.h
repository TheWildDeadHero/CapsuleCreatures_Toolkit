/// @file
/// A text typed in a window, frame by frame.
#pragma once

#include <array>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "assets/boxes/text_window.h"

namespace jasper
{

/// How a text is typed.
struct TypingOptions
{
   /// Most frames of a run.
   static constexpr int kMostFrames = 3600;

   /// @name What the keys do
   ///@{
   static constexpr const char* kNoKeys = "none";       ///< Nothing.
   static constexpr const char* kAdvance = "advance";   ///< A press at each wait.
   static constexpr const char* kHold = "hold";         ///< The button is held down.
   static constexpr std::array<const char*, 3> kKeys = {kNoKeys, kAdvance, kHold};
   ///@}

   std::string keys = kAdvance;
   TextWindow::Fonts fonts = {};                   ///< The fonts it can switch to.
   text_picture::StandIns placeholders = {};       ///< What placeholders stand for.
   int most = kMostFrames;                         ///< Most frames.
   int sound_frames = 0;                           ///< Frames a sound effect plays.
};

class TypingRun
{
public:
   using Pixels = std::shared_ptr<const TextWindow::Pixels>;

   static TypingRun of(const TextWindowSettings& settings, const CompiledFont& font, const CodePage::Codes& codes,
                       const TypingOptions& options = {});

   int width = 0;                    ///< Pixels across.
   int height = 0;                   ///< Pixels down.
   std::vector<Pixels> frames;       ///< The window after each frame. Frames that show the same share their pixels.
   std::vector<int> waits;           ///< The frames at which it began to wait.
   std::vector<int> presses;         ///< The frames at which a button went down.
   std::optional<int> done;          ///< The frame at which it was done.
   int drawn = 0;                    ///< Frames that changed the picture.
   std::vector<TextSound> sounds;    ///< The sounds it asked for.

   /// The frames worth looking at: each wait, and the end.
   std::vector<int> wait_frames() const;

   /// The pixels of a frame, or of the nearest one there is.
   const TextWindow::Pixels& frame_at(int number) const;

   /// When it was done and when it waited.
   std::string text() const;

private:
   void keep(const TextWindow& window, int frame, bool is_pressed, bool was_typing);
};

/// Pixels of a line up to a line break, as the engine measures it.
int line_width(const CompiledFont& font, const CodePage::Codes& codes);

} // namespace jasper
