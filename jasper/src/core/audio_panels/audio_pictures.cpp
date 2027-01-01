/// @file
/// See audio_pictures.h.
#include "audio_panels/audio_pictures.h"

#include <algorithm>
#include <array>
#include <cmath>
#include <limits>

#include "collections.h"
#include "compilers/audio/audio_rules.h"
#include "compilers/audio/song_format.h"
#include "drawing/pixel_drawing.h"
#include "text.h"

namespace jasper::audio_pictures
{

namespace
{

constexpr int kFull = 255;
constexpr int kPercent = 100;
constexpr double kZoomSteps = 4;
constexpr int kLowestZoom = -12;
constexpr int kHighestZoom = 16;

constexpr int kWidth = 640;
constexpr int kInset = 2;

/// @name The envelope
///@{
constexpr int kEnvelopeHeight = 120;
constexpr int kEnvelopeTextTop = 100;
///@}

/// @name The keys
///@{
constexpr int kKeyWidth = 7;
constexpr int kKeysHeight = 34;
constexpr int kOctaveHeight = 14;
constexpr int kOctaveWidth = 14;
constexpr int kBlackKey = 200;      ///< How much darker a black key is.
constexpr int kLowestOctave = 1;    ///< The first octave has the number -1.
///@}

/// @name The banks
///@{
constexpr int kBankRow = 18;
constexpr int kBankLabel = 240;
constexpr double kVoiceWidth = 4;
constexpr int kOtherWindow = 120;   ///< How strongly the color of a set that is not chosen shows.
///@}

constexpr std::array<Rgb, 16> kTracks = {{
   {90, 170, 255}, {255, 150, 70}, {120, 210, 120}, {230, 110, 200}, {240, 220, 90}, {120, 220, 220}, {200, 140, 255},
   {255, 110, 110}, {170, 190, 120}, {150, 150, 255}, {255, 190, 160}, {140, 255, 180}, {210, 170, 120},
   {180, 120, 160}, {120, 160, 200}, {220, 220, 220},
}};

bool is_black(int key)
{
   static constexpr std::array<int, 5> kBlack = {1, 3, 6, 8, 10};
   return std::ranges::find(kBlack, key % audio::song_format::kOctave) != kBlack.end();
}

Node shown(PixelImage image, const char* key, std::vector<Caption> captions, std::string hint = {})
{
   PictureNode picture = {.image = std::make_shared<const PixelImage>(std::move(image))};
   picture.captions = std::move(captions);
   picture.hint = std::move(hint);
   return Node{std::move(picture)}.with({.key = key});
}

/// A line of the picture of the banks.
struct BankRow
{
   std::string label;
   int first;    ///< Its first voice.
   int count;    ///< How many voices.
   Rgb color;
};

} // namespace

Rgb of_track(int64_t track)
{
   return kTracks[static_cast<size_t>(track) % kTracks.size()];
}

Rgb faint(Rgb color, int strength)
{
   auto mixed = [strength](uint8_t own, uint8_t back)
   {
      return static_cast<uint8_t>((own * strength + back * (kFull - strength)) / kFull);
   };
   return {mixed(color.r, kBackground.r), mixed(color.g, kBackground.g), mixed(color.b, kBackground.b)};
}

Rgb darker(Rgb color, int percent)
{
   auto less = [percent](uint8_t own) { return static_cast<uint8_t>(own * kPercent / percent); };
   return {less(color.r), less(color.g), less(color.b)};
}

double zoom_of(int position)
{
   return std::exp2(position / kZoomSteps);
}

int position_of(double zoom)
{
   double position = std::floor(std::log2(std::max(zoom, std::numeric_limits<double>::min())) * kZoomSteps);
   return static_cast<int>(std::clamp<double>(position, kLowestZoom, kHighestZoom));
}

Node zoom_slider(int position, std::function<void(int position)> set)
{
   return nodes::slider(position, kLowestZoom, kHighestZoom, [set = std::move(set)](int64_t chosen)
   {
      set(static_cast<int>(chosen));
   }).with({.key = "zoom", .tip = "Zoom"});
}

PixelImage empty(int w, int h)
{
   PixelImage image = PixelImage::blank(w, h);
   pixel_drawing::fill(image, {0, 0, w, h}, kBackground);
   return image;
}

void dashes(PixelImage& image, int x, int top, int bottom, Rgb color, int dash)
{
   constexpr int kDashAndGap = 2;

   for (int y = top; y < bottom; y += dash * kDashAndGap)
   {
      pixel_drawing::fill(image, {x, y, 1, std::min(dash, bottom - y)}, color);
   }
}

Node envelope(const std::vector<int>& levels, int highest, int held)
{
   PixelImage image = empty(kWidth, kEnvelopeHeight);

   if (levels.empty())
   {
      return shown(std::move(image), "envelope", {}, "This voice has no envelope");
   }

   int span = std::max(count_of(levels), held + 1);
   auto x_of = [span](int frame) { return frame * (kWidth - 1) / span; };
   auto y_of = [highest](int level)
   {
      return kEnvelopeHeight - kInset - level * (kEnvelopeHeight - kInset - kInset) / std::max(highest, 1);
   };
   dashes(image, x_of(held), 0, kEnvelopeHeight, kLoop);

   for (int i = 1; i < count_of(levels); i++)
   {
      pixel_drawing::line(image, x_of(i - 1), y_of(at(levels, i - 1)), x_of(i), y_of(at(levels, i)), of_track(0));
   }

   std::string text = message(count_of(levels), " frames, note held ", held, ", full ", highest);
   return shown(std::move(image), "envelope", {{kInset, kEnvelopeTextTop, text, kText}});
}

Node keys(const std::vector<int>& values, const std::optional<Keys>& selected,
          std::function<void(int key, bool is_drag)> pick)
{
   PixelImage image = empty(kKeyWidth * audio::rules::kKeys + 1, kKeysHeight + kOctaveHeight);
   std::vector<Caption> captions;

   for (int key = 0; key < audio::rules::kKeys; key++)
   {
      int x = key * kKeyWidth;
      Rgb color = key < count_of(values) ? of_track(at(values, key)) : kGrid;
      pixel_drawing::fill(image, {x, 0, kKeyWidth - 1, kKeysHeight}, is_black(key) ? darker(color, kBlackKey) : color);

      if (selected && key >= selected->first && key <= selected->last)
      {
         pixel_drawing::frame(image, {x, 1, kKeyWidth - 1, kKeysHeight - kInset}, kPlayhead);
      }

      if (key % audio::song_format::kOctave == 0)
      {
         captions.push_back({x + 1, kKeysHeight, to_text(key / audio::song_format::kOctave - kLowestOctave), kText});
      }
   }

   Node node = shown(std::move(image), "keys", std::move(captions));
   std::get<PictureNode>(node.kind).on_event = [pick = std::move(pick)](const PictureEvent& event)
   {
      bool is_drag = event.kind == PictureEvent::Kind::Drag;

      if (is_drag || event.kind == PictureEvent::Kind::Press)
      {
         pick(std::clamp(event.x / kKeyWidth, 0, audio::rules::kKeys - 1), is_drag);
      }
   };
   return node;
}

Node banks(const std::vector<audio::BankWindows>& banks, const std::string& current)
{
   size_t lines = 1;

   for (const audio::BankWindows& bank : banks)
   {
      lines += bank.windows.size() + 1;
   }

   PixelImage image = empty(kWidth, static_cast<int>(lines) * kBankRow);
   std::vector<Caption> captions;
   int y = 0;

   for (const audio::BankWindows& bank : banks)
   {
      std::vector<BankRow> rows = {{message(bank.key, " (", bank.length, ")"), 0, bank.length, kGrid}};
      int span = std::max(bank.length, 1);

      for (size_t i = 0; i < bank.windows.size(); i++)
      {
         const audio::BankWindows::Window& window = bank.windows[i];
         Rgb color = of_track(static_cast<int64_t>(i));
         rows.push_back({window.set, window.offset, audio::rules::kSetVoices,
                         window.set == current ? color : faint(color, kOtherWindow)});
         span = std::max(span, window.offset + audio::rules::kSetVoices);
      }

      double scale = std::min(kVoiceWidth, static_cast<double>(kWidth - kBankLabel - kInset) / span);

      for (const BankRow& row : rows)
      {
         captions.push_back({kInset, y + 1, row.label, kText});
         pixel_drawing::fill(image, {kBankLabel + static_cast<int>(row.first * scale), y + kInset,
                                     std::max(1, static_cast<int>(row.count * scale)), kBankRow - kInset - kInset},
                             row.color);
         y += kBankRow;
      }
   }

   return shown(std::move(image), "banks", std::move(captions));
}

} // namespace jasper::audio_pictures
