/// @file
/// See scanline_effect.h.
#include "assets/animation/scanline_effect.h"

#include <algorithm>
#include <cstdlib>

#include "assets/animation/affine_math.h"
#include "assets/texts/screen_picture.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

namespace
{

using screen_picture::kHeight;
using screen_picture::kWidth;

constexpr int kHalf = 2;
constexpr int kLowMask = 0xFF;
constexpr int kLayerSize = 256;
constexpr int kSamples = 256;

constexpr Rgb kDarkCheck = {48, 48, 112};
constexpr Rgb kLightCheck = {80, 80, 160};
constexpr Rgb kGreenStripe = {24, 176, 72};
constexpr Rgb kGreyStripe = {56, 144, 88};
constexpr Rgb kRing = {248, 216, 64};
constexpr Rgb kBar = {240, 96, 64};

/// The rest of a division, never below 0.
int modulo(int value, int by)
{
   return (value % by + by) % by;
}

/// A pixel of the front layer, or nothing where it is see-through.
std::optional<Rgb> front_color(int x, int y)
{
   constexpr int kOuter = 40;
   constexpr int kInner = 28;
   constexpr int kBarHeight = 6;
   constexpr int kStripeWidth = 8;
   constexpr int kStripes = 4;
   int column = modulo(x, kLayerSize);
   int dx = column - kWidth / kHalf;
   int dy = modulo(y, kLayerSize) - kHeight / kHalf;
   int distance = dx * dx + dy * dy;

   if (distance >= kInner * kInner && distance < kOuter * kOuter)
   {
      return kRing;
   }

   if (std::abs(dy) < kBarHeight)
   {
      return kBar;
   }

   int stripe = column / kStripeWidth % kStripes;
   return stripe == 0 ? std::optional(kGreenStripe) : stripe == kHalf ? std::optional(kGreyStripe) : std::nullopt;
}

Rgb back_color(int x, int y)
{
   constexpr int kCheck = 8;
   return (x / kCheck + y / kCheck) % kHalf == 0 ? kDarkCheck : kLightCheck;
}

Rgb blended(Rgb front, Rgb back, int first, int second, int most)
{
   constexpr int kMostLevel = 255;
   auto mixed = [&](int a, int b)
   {
      int level = (a * std::min(first, most) + b * std::min(second, most)) / most;
      return static_cast<uint8_t>(std::clamp(level, 0, kMostLevel));
   };
   return {mixed(front.r, back.r), mixed(front.g, back.g), mixed(front.b, back.b)};
}

bool has(const ScanlineEffect::Names& names, const std::string& name)
{
   return std::ranges::find(names, name, &std::pair<std::string, std::string>::first) != names.end();
}

} // namespace

ScanlineLimits ScanlineLimits::of(const std::filesystem::path& engine)
{
   constexpr const char* kHeader = "capsule/hal/video.h";
   constexpr int kBlendMax = 16;
   constexpr int kHighShift = 8;
   auto constant = [&](const char* name, int missing)
   {
      return static_cast<int>(engine_folder::header_constant(engine, kHeader, name, missing));
   };
   return {constant("kScreenHeight", kHeight) + 1, constant("kBlendMax", kBlendMax),
           constant("kWindowLineShift", kHighShift)};
}

const ScanlineEffect::Names& ScanlineEffect::registers()
{
   static const Names kRegisters = {
      {kLayerX, "Layer A x scroll (BGnHOFS)"},
      {kLayerY, "Layer A y scroll (BGnVOFS)"},
      {kWindow, "Window 0 edges (WIN0H: left << 8 | right)"},
      {kBlend, "Blend weights (BLDALPHA: eva | evb << 8)"},
   };
   return kRegisters;
}

const ScanlineEffect::Names& ScanlineEffect::sources()
{
   static const Names kSources = {
      {kWave, "Wave (the engine's start_wave)"}, {kRamp, "Weight ramp"}, {kDiamond, "Growing diamond"}};
   return kSources;
}

std::string ScanlineEffect::usual_source(const std::string& screen_register)
{
   return screen_register == kWindow ? kDiamond : screen_register == kBlend ? kRamp : kWave;
}

ScanlineEffect::ScanlineEffect(const ScanlineLimits& limits) : end_line(limits.lines - 1), limits_(limits)
{
}

std::vector<std::string> ScanlineEffect::problems() const
{
   std::vector<std::string> found;

   if (!has(registers(), screen_register))
   {
      found.push_back(message("unknown register ", json::repr(screen_register)));
   }

   if (!has(sources(), source))
   {
      found.push_back(message("unknown source ", json::repr(source)));
   }

   if (source == kWave && frequency < 1)
   {
      found.emplace_back("the wave's frequency is 1 or more");
   }

   if (source == kWave && (start_line < 0 || start_line > end_line || end_line > limits_.lines))
   {
      found.push_back(message("the wave's lines must keep 0 <= start <= end <= ", limits_.lines));
   }

   if (source == kRamp && period < 1)
   {
      found.emplace_back("the ramp's period is 1 or more");
   }

   return found;
}

std::vector<std::vector<int>> ScanlineEffect::tables(int frames) const
{
   if (source == kWave)
   {
      return wave_tables(frames);
   }

   std::vector<std::vector<int>> made;

   for (int frame = 0; frame < frames; frame++)
   {
      std::vector<int>& table = made.emplace_back();

      for (int line = 0; line < limits_.lines; line++)
      {
         table.push_back(source == kRamp ? ramp(line + frame * speed) : diamond(line, radius + frame * growth));
      }
   }

   return made;
}

PixelImage ScanlineEffect::draw(const std::vector<int>& table) const
{
   PixelImage image = PixelImage::blank(kWidth, kHeight);

   for (int y = 0; y < kHeight; y++)
   {
      int value = table[static_cast<size_t>(y)];
      int high = value >> limits_.high_shift;
      int low = value & kLowMask;
      int scroll_x = screen_register == kLayerX ? static_cast<int16_t>(value) : 0;
      int scroll_y = screen_register == kLayerY ? static_cast<int16_t>(value) : 0;

      for (int x = 0; x < kWidth; x++)
      {
         Rgb back = back_color(x, y);
         std::optional<Rgb> front = front_color(x + scroll_x, y + scroll_y);
         bool is_cut = screen_register == kWindow && (x < high || x >= low);
         Rgb shown = front && !is_cut ? *front : back;

         if (front && screen_register == kBlend)
         {
            shown = blended(*front, back, low, high, limits_.blend_max);
         }

         image.set(static_cast<size_t>(y * kWidth + x), shown);
      }
   }

   return image;
}

std::vector<std::vector<int>> ScanlineEffect::wave_tables(int frames) const
{
   constexpr int kSineScale = 256;
   constexpr int kSineToQ8 = 6;
   std::vector<int> samples;

   for (int i = 0; i < kSamples; i++)
   {
      int angle = static_cast<uint8_t>(i * frequency) << affine_math::kRotationShift;
      int height = (affine_math::sine(angle) >> kSineToQ8) * amplitude / kSineScale;
      samples.push_back(modulo(height, affine_math::kWordValues));
   }

   int length = kSamples / frequency;
   int offset = 0;
   int wait = delay;
   std::vector<std::vector<int>> made;

   for (int frame = 0; frame < frames; frame++)
   {
      std::vector<int>& table = made.emplace_back(static_cast<size_t>(limits_.lines), 0);

      for (int line = start_line; line < end_line; line++)
      {
         // A line past the samples reads 0.
         auto place = static_cast<size_t>(offset + line - start_line);
         int sample = place < samples.size() ? samples[place] : 0;
         table[static_cast<size_t>(line)] = modulo(sample + base, affine_math::kWordValues);
      }

      if (wait != 0)
      {
         wait--;
         continue;
      }

      wait = delay;
      offset = offset + 1 == length ? 0 : offset + 1;
   }

   return made;
}

int ScanlineEffect::ramp(int line) const
{
   int weight = std::min(modulo(line, std::max(1, period)), limits_.blend_max);
   return weight | (limits_.blend_max - weight) << limits_.high_shift;
}

int ScanlineEffect::diamond(int line, int size) const
{
   constexpr int kMiddle = kWidth / kHalf;
   int half = std::max(0, size - std::abs(line - kHeight / kHalf));
   return half == 0 ? 0 : (kMiddle - half) << limits_.high_shift | (kMiddle + half);
}

} // namespace jasper
