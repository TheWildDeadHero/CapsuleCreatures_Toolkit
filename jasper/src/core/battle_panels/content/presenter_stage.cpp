/// @file
/// See presenter_stage.h.
#include "battle_panels/content/presenter_stage.h"

#include <algorithm>

#include "battle_panels/fields.h"
#include "battle_panels/stage_drawing.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

/// How long the last frame stays, in frames, and how long each is, in seconds.
constexpr int kHoldFrames = 30;
constexpr double kFrameTime = 0.017;
constexpr int kZoom = 2;

constexpr Rgb kPresenter = {0xE0, 0x70, 0x50};
constexpr presenter_previews::Size kUnknownSize = {32, 32};

using Cues = std::vector<std::pair<std::string, std::vector<std::string>>>;

/// What can be played, by its title.
const Cues& all_cues()
{
   static const Cues kCues = {
      {"Enter", {presenter_previews::kEnter}},
      {"Exit", {presenter_previews::kExit}},
      {"Return", {presenter_previews::kReturn}},
      {"Enter, then exit", {presenter_previews::kEnter, presenter_previews::kExit}},
   };
   return kCues;
}

std::optional<presenter_previews::Size> size_of(const BattleProject& battle, const json::Object& entry)
{
   std::map<std::string, presenter_previews::Size> sizes = presenter_previews::sprite_sizes(battle);
   auto known = sizes.find(entry.text_or("sprite", ""));
   return known != sizes.end() ? std::optional(known->second) : std::nullopt;
}

stage_drawing::Places places_of(const std::vector<battles::ScreenPoint>& points)
{
   return mapped(points, [](const battles::ScreenPoint& one) { return std::pair<int64_t, int64_t>(one.x, one.y); });
}

} // namespace

PresenterStage::PresenterStage(BattlePanel& panel) : panel_(panel), cue_(all_cues().front().first)
{
}

void PresenterStage::stop()
{
   if (timer_ != nullptr)
   {
      timer_->cancel();
      timer_.reset();
   }
}

Node PresenterStage::node(const BattleProject& battle, const std::string& name, const json::Object& entry)
{
   auto missing = [](const std::string& why) { return fields::note(message("(no preview: ", why, ")")); };
   BattleProject::Compiled result = battle.compile();

   if (result.battle == nullptr || place_of_first(result.battle->presenters, [&](const battles::PresenterInfo& one)
       {
          return one.name == name;
       }) < 0)
   {
      return missing(result.problem.value_or("the battle has no such presenter"));
   }

   const battles::BattleInfo& compiled = *result.battle;
   std::vector<std::string> formats = battle.names("formats");
   format_ = contains(formats, format_) || formats.empty() ? format_ : formats.front();
   int place = index_of(formats, format_);

   if (place < 0 || place >= count_of(compiled.formats))
   {
      return missing("there is no format");
   }

   const battles::FormatInfo& format = at(compiled.formats, place);
   side_ = std::min<int64_t>(side_, format.sides - 1);
   std::vector<Frame> frames;

   try
   {
      frames = track(battle, compiled, name, entry);
   }
   catch (const StudioError& error)
   {
      return missing(error.what());
   }

   int count = count_of(frames);
   frame_ = std::min(frame_, count - 1);
   const auto& [now, caption] = at(frames, frame_);
   presenter_previews::Size size = size_of(battle, entry).value_or(kUnknownSize);
   PixelImage image = stage_drawing::of(places_of(format.layout), places_of(format.stands));
   stage_drawing::fill(image, {now.x, now.y, size.first, size.second}, kPresenter, now.weight);

   return nodes::column({
      nodes::label("Preview (as the engine's presenter_view plays it)"),
      fields::row({
         fields::choice("Format", formats, format_, restarts(format_)),
         nodes::number("side", side_, 0, format.sides - 1, restarts(side_)),
         fields::choice("", mapped(all_cues(), &Cues::value_type::first), cue_, restarts(cue_)).with({.key = "cue"}),
         timer_ == nullptr ? nodes::button("Play", [this, count] { play(count); })
                           : nodes::button("Stop", [this]
         {
            stop();
            panel_.refresh();
         }),
      }),
      nodes::picture(std::move(image), kZoom).with({.key = "stage"}),
      fields::note(caption),
   });
}

std::vector<PresenterStage::Frame> PresenterStage::track(const BattleProject& battle,
                                                         const battles::BattleInfo& compiled, const std::string& name,
                                                         const json::Object& entry) const
{
   std::optional<presenter_previews::Size> known = size_of(battle, entry);
   const std::string* sprite = entry.text("sprite");
   std::string guess = known || sprite == nullptr
                          ? "" : message("  (", *sprite, " is not in the game's assets: size guessed)");
   std::vector<Frame> frames;

   for (const auto& [title, cues] : all_cues())
   {
      if (title != cue_)
      {
         continue;
      }

      for (const std::string& cue : cues)
      {
         std::vector<PresenterPlace> places = presenter_previews::track(compiled, name, {
            .format = format_, .side = static_cast<int>(side_), .cue = cue, .size = known.value_or(kUnknownSize),
         });

         for (const PresenterPlace& place : places)
         {
            frames.emplace_back(place, message(cue, " ", place.frame, "/", places.back().frame, guess));
         }

         Frame last = frames.back();
         frames.insert(frames.end(), kHoldFrames, last);
      }
   }

   return frames;
}

void PresenterStage::play(int count)
{
   frame_ = 0;
   timer_ = panel_.wait(kFrameTime, [this, count] { tick(count); });
   panel_.refresh();
}

void PresenterStage::tick(int count)
{
   frame_++;
   timer_ = frame_ < count - 1 ? panel_.wait(kFrameTime, [this, count] { tick(count); }) : nullptr;
   panel_.refresh();
}

} // namespace jasper::battle_edits::views
