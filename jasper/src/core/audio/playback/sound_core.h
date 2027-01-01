/// @file
/// The engine's audio core, for listening in the editor: players and tracks run the songs' commands, notes take
/// channels, the sampled ones are mixed into a ring and the tones are played by the ToneModel. The numbers are the
/// engine's (src/audio), so a render gives the samples that the engine's own renderer gives.
#pragma once

#include <array>
#include <cstdint>
#include <span>
#include <vector>

#include "audio/playback/clip_options.h"
#include "audio/playback/sound_bank.h"
#include "audio/playback/sound_state.h"
#include "audio/playback/tone_model.h"
#include "compilers/audio/song_format.h"

namespace jasper::audio
{

class SoundCore
{
public:
   /// How many times the samples the fine mix has.
   static constexpr int kFineFactor = 4;

   /// The output's sides.
   static constexpr int kSides = 2;

   /// Makes a core ready to play.
   /// @param bank     what it plays; it has to live as long as the core
   /// @param is_mono  whether both sides get the same, whatever the manifest says
   /// @param is_fine  whether it mixes four times the samples, in 16 bits
   SoundCore(SoundBank& bank, bool is_mono, bool is_fine);

   /// Plays a sound of the song table.
   void play(int sound);

   /// The player a sound of the song table plays on.
   int player_of(int sound) const;

   /// Plays a clip.
   /// @return the player it plays on
   int play(int clip, const ClipOptions& options);

   /// Whether a player has ended; a clip has when its first track has no channel left.
   bool has_ended(int player) const;

   /// Whether a player has tracks that have not run their end; a clip only counts while it is heard.
   bool has_tracks(int player) const;

   /// Samples of one frame and side in the output.
   int output_samples() const;

   /// Samples a second in the output.
   int output_rate() const;

   /// Runs one frame.
   /// @param output  gets the frame's samples, left and right in turn
   void run_frame(std::span<int16_t> output);

   /// What each player, track and channel does now.
   SoundFrame state(int frame) const;

   /// Each track's player and its number there.
   std::vector<TrackPlace> owners() const;

private:
   static constexpr int kNone = 0xFF;          ///< No channel.
   static constexpr int kCallsMax = 3;
   static constexpr int kClipPlayers = 2;
   static constexpr int kToneChannels = 4;
   static constexpr int kNoSound = 0xFFFF;
   static constexpr int kRingBytes = 1584;     ///< Of a side.

   struct Track
   {
      PlayedVoice voice = {};
      std::array<int, kCallsMax> stack = {};
      int offset = 0;
      int flags = 0;
      int wait = 0;
      int depth = 0;
      int repeat = 0;
      int hold = 0;
      uint32_t start_offset = 0;
      int running = 0;
      int program = 0;
      int gate = 0;
      int key = 0;
      int velocity = 0;
      int key_offset = 0;
      int pitch_offset = 0;
      int transpose = 0;
      int tune = 0;
      int bend = 0;
      int bend_range = 0;
      int volume = 0;
      int volume_scale = 0;
      int pan = 0;
      int right = 0;
      int left = 0;
      int mod = 0;
      int mod_depth = 0;
      int mod_type = 0;
      int lfo_speed = 0;
      int lfo_phase = 0;
      int lfo_delay = 0;
      int lfo_delay_left = 0;
      int priority = 0;
      int echo_volume = 0;
      int echo_length = 0;
      int channel = kNone;
   };

   struct Channel
   {
      PlayedVoice voice = {};
      int status = 0;
      int track = 0;
      int previous = kNone;
      int next = kNone;
      int key = 0;
      int played_key = 0;
      int velocity = 0;
      int priority = 0;
      int gate = 0;
      int drum_pan = 0;
      int right = 0;
      int left = 0;
      int attack = 0;
      int decay = 0;
      int sustain = 0;
      int release = 0;
      int echo_volume = 0;
      int echo_length = 0;
      int envelope = 0;
      uint32_t frequency = 0;

      /// @name Samples only
      ///@{
      int position = 0;
      uint32_t count = 0;
      uint32_t fraction = 0;
      int envelope_right = 0;
      int envelope_left = 0;
      ///@}

      /// @name Tones only
      ///@{
      int goal = 0;
      int sustain_goal = 0;
      int counter = 0;
      int pan = 0;
      int pan_mask = 0;
      int control = 0;
      int changes = 0;
      int length = 0;
      int sweep = 0;
      const ToneModel::Wave* loaded_wave = nullptr;
      ///@}
   };

   struct Player
   {
      int first;
      int count;
      bool has_start_check;
      bool has_song = false;
      PlayedSong song = {};
      uint32_t status = kPlayerPaused;
      uint32_t clock = 0;
      int sound = kNoSound;
      int priority = 0;
      int tempo = 0;
      int tempo_left = 0;
   };

   /// A tone channel's registers.
   struct ToneRegisters
   {
      int first;     ///< The sweep of the first square, or the wave's switch.
      int length;    ///< Its duty and length.
      int volume;    ///< Its volume and envelope.
      int pitch;     ///< The low bits of its frequency.
      int control;   ///< The high ones, and its start.
   };

   /// What a tone's envelope does next.
   enum class ToneStep
   {
      Done,      ///< The frame's step is done.
      Counted,   ///< It counts on.
      Off,       ///< The tone ends.
   };

   /// Where playback is in a sample.
   struct Place
   {
      int position;
      int count;       ///< Levels left.
      int direction;   ///< 1, or -1 for backwards.
      int loop;        ///< Levels of its loop, or 0.
      int loop_start;

      /// Goes on in the sample.
      /// @return whether it goes on, rather than ending there
      bool advance(int steps);
   };

   bool has_channel(int player) const;
   void start(Player& player, const PlayedSong& song, int sound);

   /// Takes a channel from its track.
   void unlink(Channel& channel);

   /// Stops a track's channels at once.
   void silence(Track& track);

   /// @name Players and tracks: the songs' commands, notes and what changes them (sound_sequencer.cpp)
   ///@{

   /// Runs a player's ticks of one frame, then passes its tracks' changes on to their channels.
   void run_player(Player& player);

   /// One tick of a track.
   void run_track(Player& player, Track& track, int rank);
   void run_lfo(Track& track);
   void run_command(Player& player, Track& track, int command);

   /// A command that reckons with the song's variables, or jumps by them.
   void run_variable(Track& track, const Bytes& data);

   /// A command of the second table.
   void run_further(Track& track, const Bytes& data);

   /// The program's voice.
   PlayedVoice voice_of(const PlayedSong& song, int program);

   /// Ends a track: its notes are released and no longer belong to it.
   void end(Track& track);

   /// Releases the newest note of a key; without a key, of the last one played.
   void release_note(Track& track, const Bytes& data);
   void play_note(Player& player, Track& track, int rank, int length);

   /// Gives a note to its channel.
   void start_note(Track& track, int chosen, const PlayedVoice& voice, int key, int drum_pan, int priority, int rank);

   /// The channel of a tone, unless a more important note has it.
   int free_tone(VoiceKind kind, int priority, int rank) const;

   /// A channel for a sample: a silent one, else the least important of those being released, else the least important
   /// that is not above the new note; of equals, the one of the last track.
   int free_channel(int priority, int rank) const;
   void change_channels(Track& track);

   static void clear_mod(Track& track, bool is_off);

   /// Reckons a track's volumes and pitch from what the commands have set.
   static void reckon(Track& track);
   static void set_sides(Channel& channel, const Track& track);
   static uint32_t frequency_of(const Channel& channel, const Track& track);
   ///@}

   /// @name The channels for samples: their envelopes, and the mix into a ring (sound_mixer.cpp)
   ///@{
   void set_up_mixer();
   void mix();

   /// One frame of a sample's envelope.
   /// @return whether it still sounds
   bool run_sample_envelope(Channel& channel);

   /// Starts a sample, or ends it when nothing of it is left to play.
   void start_sample(Channel& channel);

   /// The step of an envelope that is not at its start or in its echo.
   void step_sample_envelope(Channel& channel);
   static void sample_attack(Channel& channel);
   static void sample_echo(Channel& channel);

   uint32_t step_of(const Channel& channel) const;
   static Place place_of(const Channel& channel);

   /// Mixes a channel's frame; between two of its levels it takes a straight line.
   void mix_channel(Channel& channel, std::span<int8_t> right, std::span<int8_t> left);

   void begin_fine(int segment, int next);

   /// Mixes a channel's frame with four times the samples; the channel stays where it is.
   void mix_fine(const Channel& channel);
   void end_fine(int segment);

   /// The segment of the ring that is mixed now.
   int current_segment() const;

   /// The fine mix of a segment, right and left in turn.
   std::span<int16_t> fine_part(int segment);

   /// Plays one frame: the tones with the ring, or with the fine mix.
   void play_out(std::span<int16_t> output);
   ///@}

   /// @name The tone channels: their envelopes, and the registers they write (sound_tones.cpp)
   ///@{
   static const ToneRegisters& registers_of(VoiceKind kind);

   /// Silences a tone channel.
   void stop_tone(VoiceKind kind);
   void run_tones();
   void run_tone(Channel& channel);
   void write_tone_pitch(Channel& channel);
   void write_tone_volume(Channel& channel, int slope);

   /// Starts, releases or goes on with a tone's envelope.
   /// @param slope  which way the hardware's own envelope goes, and how fast
   ToneStep run_envelope(Channel& channel, int& slope);
   ToneStep start_tone(Channel& channel, int& slope);

   /// Counts on, or takes the envelope to its next level.
   ToneStep next_level(Channel& channel, int& slope);

   /// A tone's level and sides. A tone is only ever on one side, on the other, or on both.
   void set_goal(Channel& channel) const;

   static ToneStep count_on(Channel& channel);
   static ToneStep start_decay(Channel& channel, int& slope);
   static ToneStep start_sustain(Channel& channel, int& slope);

   /// The quiet rest of a note, or its end.
   static ToneStep start_echo(Channel& channel, int& slope);
   ///@}

   SoundBank& bank_;
   ToneModel tones_;
   std::array<Channel, kFirstToneChannel + kToneChannels> channels_ = {};
   std::vector<Track> tracks_;
   std::vector<Player> players_;
   std::array<int, song_format::kVariables> variables_ = {};
   int player_count_;
   bool is_mono_;
   bool has_started_ = false;
   int envelope_frame_ = 0;

   std::array<int8_t, kRingBytes> ring_right_ = {};
   std::array<int8_t, kRingBytes> ring_left_ = {};
   int frame_samples_ = 0;
   int segments_ = 0;
   int rate_ = 0;             ///< Samples a second of the mix.
   uint32_t divider_ = 0;
   bool is_fine_;
   std::vector<int> fine_right_;
   std::vector<int> fine_left_;
   std::vector<int16_t> history_;   ///< The fine mix of each segment, for the reverb.
   int reverb_ = 0;
   int segments_left_ = 0;
   int read_position_ = 0;
};

} // namespace jasper::audio
