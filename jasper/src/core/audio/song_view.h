/// @file
/// A song as the editor shows it: its tracks, their notes, and the frame of each tick.
#pragma once

#include <cstdint>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/audio/song_assembler.h"
#include "compilers/audio/song_walk.h"
#include "documents/document.h"

namespace jasper::audio
{

/// A note of a song.
struct SongNote
{
   int track;
   int64_t tick;      ///< When it starts.
   int64_t length;    ///< Its ticks.
   int key;           ///< The key written.
   int played;        ///< The key heard, shifted by the track.
   int velocity;
   int program;       ///< Its instrument, or -1.
   bool is_held;      ///< Whether it sounds until it is ended.
   int at;            ///< Where its command stands.
};

/// A change of the speed.
struct TempoChange
{
   int64_t tick;
   int track;     ///< The track that sets it.
   int tempo;     ///< Beats per minute, halved.
};

/// A track of a song.
struct TrackView
{
   /// Ticks followed of a track that neither ends nor loops.
   static constexpr int kTickLimit = 1 << 16;

   int index;
   int start;                                ///< Where it starts in the song.
   std::vector<SongStep> steps = {};         ///< What it plays.
   std::vector<SongNote> notes = {};
   std::optional<int64_t> end_tick = {};
   std::optional<int64_t> loop_tick = {};    ///< When it jumps back.
   std::optional<int> loop_to = {};          ///< Where it jumps back to.
   std::vector<int> programs = {};           ///< The instruments it uses.
   std::optional<std::string> error = {};    ///< Why it can't be followed.
   bool runs_on = false;                     ///< Whether it neither ends nor loops.

   /// Follows a track.
   static TrackView of(const Bytes& data, int index, int start);
};

class SongView
{
public:
   static constexpr int kTicksPerBeat = 24;

   /// The first frame of a rendered song with sound: the one before starts it.
   static constexpr int kFirstRenderFrame = 2;

   explicit SongView(AssembledSong song);

   /// Reads a song of a manifest; throws DocumentError when it can't be made.
   static SongView of(const Document& document, const std::string& key);

   const AssembledSong& song() const;
   const std::vector<TrackView>& tracks() const;

   /// The changes of its speed.
   const std::vector<TempoChange>& tempo() const;

   /// The frame on which each tick is played.
   const std::vector<int>& tick_frames() const;

   /// Its ticks.
   int64_t length() const;

   /// Whether a track loops.
   bool loops() const;

   /// The frame it ends on, or nothing.
   std::optional<int> end_frame() const;

   /// The frame of a tick.
   int frame_of(int64_t tick) const;

   /// The last tick played up to a frame.
   int tick_at(int frame) const;

   /// What a track plays, a command a line.
   std::vector<std::string> listing(int track) const;

   /// Frames as seconds.
   static double seconds(int frames);

private:
   void find_frames();

   AssembledSong song_;
   std::vector<TrackView> tracks_;
   std::vector<TempoChange> tempo_;
   std::vector<int> tick_frames_;
   int64_t length_ = 0;
};

/// A command in words.
std::string step_text(const SongStep& step);

/// A number with something before it up to a width.
std::string padded(int64_t number, size_t width, char with = ' ');

/// A song with some tracks silent. They still play, so the others sound as before: they run through a copy of the song
/// whose volumes are 0. Throws DocumentError when the copy does not fit.
AssembledSong mute(const AssembledSong& song, const std::set<int>& muted);

/// The silent tracks when some are heard alone.
std::set<int> silent_tracks(int count, const std::set<int>& solo, const std::set<int>& muted);

} // namespace jasper::audio
