/// @file
/// See scanline_panel.h.
#include "asset_panels/scanline_panel.h"

#include <algorithm>
#include <climits>

#include "assets/texts/screen_picture.h"
#include "drawing/pixel_drawing.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kSettingsWidth = 40;
constexpr float kTableWidth = 40;
constexpr int kZoom = 2;
constexpr int kMostFrames = 1000;
constexpr int kUsualFrames = 60;
constexpr int kPlotWidth = 96;

/// Pixels of a layer that repeats.
constexpr int kLayerSize = 256;
constexpr int kLowMask = UCHAR_MAX;

constexpr Rgb kPaper = {255, 255, 255};
constexpr Rgb kAxis = {160, 160, 160};
constexpr Rgb kCurve = {32, 96, 200};

/// A choice of a name by what it stands for.
Node named_choice(const std::string& label, const ScanlineEffect::Names& names, const std::string& chosen,
                  const std::function<void(const std::string&)>& pick)
{
   std::vector<std::string> texts;
   std::ranges::transform(names, std::back_inserter(texts), &std::pair<std::string, std::string>::second);
   auto found = std::ranges::find(names, chosen, &std::pair<std::string, std::string>::first);
   return nodes::choice_at(label, std::move(texts), static_cast<int>(found - names.begin()), [&names, pick](int place)
   {
      pick(names.at(static_cast<size_t>(place)).first);
   });
}

} // namespace

ScanlinePanel::ScanlinePanel(AssetSession& session) :
   AssetPanel(session), limits_(ScanlineLimits::of(session.engine())), effect_(limits_), frames_(kUsualFrames),
   bar_([this] { return frame_view(); })
{
   adopt(bar_);
   make();
}

void ScanlinePanel::stop()
{
   bar_.stop();
}

void ScanlinePanel::make()
{
   problems_ = effect_.problems();
   tables_ = problems_.empty() ? effect_.tables(frames_) : std::vector<std::vector<int>>();
   bar_.set_range(0, std::max(0, static_cast<int>(tables_.size()) - 1));
}

Node ScanlinePanel::view()
{
   return nodes::split(true, {nodes::scroll(settings()).with({.width = kSettingsWidth}),
                              nodes::embedded(bar_).with({.fills = true})}).with({.fills = true});
}

Node ScanlinePanel::settings()
{
   using Effect = ScanlineEffect;
   int lines = limits_.lines;

   return nodes::column({
      named_choice("Register", Effect::registers(), effect_.screen_register, [this](const std::string& name)
      {
         effect_.screen_register = name;
         effect_.source = Effect::usual_source(name);
         make();
         refresh();
      }),
      named_choice("Table", Effect::sources(), effect_.source, [this](const std::string& name)
      {
         effect_.source = name;
         make();
         refresh();
      }),
      field("First line", effect_.start_line, 0, lines, Effect::kWave),
      field("Line after the last", effect_.end_line, 0, lines, Effect::kWave),
      field("Frequency", effect_.frequency, 1, UCHAR_MAX, Effect::kWave),
      field("Amplitude", effect_.amplitude, 0, UCHAR_MAX, Effect::kWave),
      field("Delay", effect_.delay, 0, UCHAR_MAX, Effect::kWave),
      field("Base value", effect_.base, -kLayerSize, kLayerSize, Effect::kWave),
      field("Period", effect_.period, 1, kLayerSize, Effect::kRamp),
      field("Lines a frame", effect_.speed, -kLayerSize, kLayerSize, Effect::kRamp),
      field("First radius", effect_.radius, 0, screen_picture::kWidth, Effect::kDiamond),
      field("Radius a frame", effect_.growth, -screen_picture::kWidth, screen_picture::kWidth, Effect::kDiamond),
      nodes::number("Frames", frames_, 1, kMostFrames, [this](int64_t frames)
      {
         frames_ = static_cast<int>(frames);
         make();
         refresh();
      }),
      nodes::label(join(problems_, "\n"), TextStyle::Error).with({.key = kProblems}),
   });
}

Node ScanlinePanel::field(const std::string& label, int& held, int lowest, int highest, const char* source)
{
   return nodes::number(label, held, lowest, highest, [this, &held](int64_t number)
   {
      held = static_cast<int>(number);
      make();
      refresh();
   }).with({.enabled = effect_.source == source});
}

Node ScanlinePanel::frame_view()
{
   constexpr int kDigits = 4;

   if (tables_.empty())
   {
      return nodes::label("The settings do not make a table.");
   }

   const std::vector<int>& values = tables_.at(static_cast<size_t>(bar_.frame()));
   std::vector<std::vector<std::string>> rows;

   for (int value : values)
   {
      int y = static_cast<int>(rows.size());
      std::string hex = hex_text(static_cast<uint32_t>(std::abs(value)), kDigits);
      rows.push_back({y < screen_picture::kHeight ? std::to_string(y) : message(y, " (not shown)"),
                      value < 0 ? "-" + hex : hex, meaning(value)});
   }

   return nodes::split(true, {
      nodes::scroll(nodes::picture(effect_.draw(values), kZoom).with({.key = kPicture})).with({.fills = true}),
      nodes::split(false, {
         nodes::table({"Line", "Value", "Meaning"}, rows).with({.key = kTable, .fills = true}),
         nodes::scroll(nodes::picture(plot(values)).with({.key = "plot"})).with({.fills = true}),
      }).with({.width = kTableWidth}),
   }).with({.fills = true});
}

bool ScanlinePanel::is_scroll() const
{
   return effect_.screen_register == ScanlineEffect::kLayerX || effect_.screen_register == ScanlineEffect::kLayerY;
}

std::string ScanlinePanel::meaning(int value) const
{
   int high = value >> limits_.high_shift;
   int low = value & kLowMask;

   if (is_scroll())
   {
      return message("scroll ", static_cast<int>(static_cast<int16_t>(value)));
   }

   if (effect_.screen_register == ScanlineEffect::kWindow)
   {
      return low > high ? message("x ", high, " to ", low) : "closed";
   }

   return message("eva ", low, ", evb ", high);
}

PixelImage ScanlinePanel::plot(const std::vector<int>& table) const
{
   size_t lines = std::min(table.size(), static_cast<size_t>(screen_picture::kHeight));
   std::vector<int> values(lines);
   std::transform(table.begin(), table.begin() + static_cast<std::ptrdiff_t>(lines), values.begin(),
                  [this](int value) { return is_scroll() ? static_cast<int16_t>(value) : value & kLowMask; });
   PixelImage image = PixelImage::blank(kPlotWidth, limits_.lines);
   pixel_drawing::fill(image, {0, 0, image.w, image.h}, kPaper);

   if (values.empty())
   {
      return image;
   }

   int low = std::min(0, std::ranges::min(values));
   int span = std::max(1, std::max(0, std::ranges::max(values)) - low);
   auto x_of = [&](int value) { return (value - low) * (kPlotWidth - 1) / span; };
   pixel_drawing::fill(image, {x_of(0), 0, 1, image.h}, kAxis);

   for (size_t y = 1; y < values.size(); y++)
   {
      pixel_drawing::line(image, x_of(values[y - 1]), static_cast<int>(y) - 1, x_of(values[y]), static_cast<int>(y),
                          kCurve);
   }

   return image;
}

} // namespace jasper
