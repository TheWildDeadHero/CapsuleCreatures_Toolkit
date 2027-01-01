/// @file
/// Pictures that are shown again alone while a sound plays: a sound's curve, a song's notes and the channels.
#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "audio/playback/sound_pair.h"
#include "audio/playback/sound_render.h"
#include "audio/song_view.h"
#include "panels/panel.h"

namespace jasper
{

/// A picture with a mark that moves over it. The picture is drawn again only when what it shows changes.
class MarkedPicture : public Panel
{
public:
   Node view() final;

protected:
   /// Draws the picture, and the texts on it.
   virtual PixelImage draw(std::vector<Caption>& captions) = 0;

   /// What is said over the picture, or an empty text.
   virtual std::string hint() const;

   /// Where the mark is, or nothing.
   virtual std::optional<int> mark_x() const = 0;

   /// Takes a click or a drag at a place from the picture's left edge.
   virtual void pressed(int x);

   /// Whether how wide it is drawn can be chosen.
   virtual bool has_zoom() const;

   /// Draws it again the next time it is shown.
   void forget();

   /// Shows a mark that moved.
   void show_mark();

   int zoom_ = 0;   ///< The position of the zoom slider.

private:
   Node content();

   std::shared_ptr<const PixelImage> drawn_;
   std::vector<Caption> captions_;
   std::shared_ptr<LivePart> part_ = std::make_shared<LivePart>();
};

/// The curve of a sound.
class WavePicture final : public MarkedPicture
{
public:
   static constexpr int kSamplePeak = 127;

   /// @param empty_text  what is said while there is nothing to draw
   explicit WavePicture(std::string empty_text = "No sample");

   void say_when_empty(const std::string& text);

   /// Shows a curve.
   /// @param highest     the highest level there can be
   /// @param loop_start  where its loop starts, or nothing
   void show(std::vector<int> levels, int highest = kSamplePeak, std::optional<int> loop_start = std::nullopt);

   /// How many levels are shown.
   int count() const;

   /// Marks a place from 0 to 1, or none.
   void mark(std::optional<double> place);

private:
   PixelImage draw(std::vector<Caption>& captions) override;
   std::string hint() const override;
   std::optional<int> mark_x() const override;

   std::string empty_text_;
   std::vector<int> levels_;
   int peak_ = 1;
   std::optional<int> loop_;
   std::optional<double> place_;
};

/// A song's notes: keys upwards, time to the right.
class NoteRoll final : public MarkedPicture
{
public:
   NoteRoll();

   /// Told the tick of a click; may be empty.
   std::function<void(int64_t tick)> on_pick;

   /// Shows a song, whole, or none.
   void show(const std::optional<audio::SongView>& song);

   /// Shows some tracks faintly.
   void mute(const std::set<int>& tracks);

   /// Marks a tick, or none.
   void mark(std::optional<int64_t> tick);

   /// The tick that is marked, or nothing.
   const std::optional<int64_t>& marked() const;

private:
   struct Line
   {
      int64_t tick;
      int64_t length;
      int key;
      int track;
   };

   PixelImage draw(std::vector<Caption>& captions) override;
   std::optional<int> mark_x() const override;
   void pressed(int x) override;
   bool has_zoom() const override;

   double tick_width() const;
   int x_of(int64_t tick) const;
   int y_of(int key) const;

   std::vector<Line> notes_;
   std::vector<int64_t> loops_;
   int64_t length_ = 0;
   bool has_song_ = false;
   std::set<int> silent_;
   int lowest_;
   int highest_;
   std::optional<int64_t> tick_;
};

/// A lane for each channel: what a render did, or how two sounds share the channels.
class ChannelLanes final : public MarkedPicture
{
public:
   /// @param empty_text  what is said while there is nothing to show
   explicit ChannelLanes(std::string empty_text);

   /// Told the place of a clicked frame in the render's frames; may be empty.
   std::function<void(int place)> on_pick;

   /// Shows a render, or nothing; the tracks of one player get their colors.
   void show(std::shared_ptr<const audio::SoundRender> render, int player);

   /// Shows two sounds, whole, or nothing.
   void show(std::shared_ptr<const audio::SoundPair> pair);

   /// Marks a frame of the render by its place, or none.
   void mark(std::optional<int> place);

private:
   PixelImage draw(std::vector<Caption>& captions) override;
   std::string hint() const override;
   std::optional<int> mark_x() const override;
   void pressed(int x) override;
   bool has_zoom() const override;

   std::vector<int> channels() const;
   int frames() const;
   double frame_width() const;
   int x_of(int place) const;
   int bar_width(int place) const;
   void draw_render(PixelImage& image) const;
   void draw_pair(PixelImage& image) const;

   std::string empty_text_;
   std::shared_ptr<const audio::SoundRender> render_;
   std::shared_ptr<const audio::SoundPair> pair_;
   int player_ = 0;
   std::optional<int> place_;
};

} // namespace jasper
