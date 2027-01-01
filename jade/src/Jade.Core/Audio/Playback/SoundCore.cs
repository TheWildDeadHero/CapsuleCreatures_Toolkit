using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;

namespace Jade.Core.Audio.Playback;

/// <summary>
/// The engine's audio core, for listening in the editor: players and tracks run the songs' commands, notes take
/// channels, the sampled ones are mixed into a ring and the tones are played by <see cref="ToneModel"/>. The numbers
/// are the engine's (src/audio), so a render gives the samples that the engine's own renderer gives.
/// </summary>
internal sealed partial class SoundCore
{
   /// <summary>No channel.</summary>
   public const int NONE = 0xFF;

   /// <summary>The place of the first tone channel; those for samples come before.</summary>
   public const int TONES_FIRST = 12;

   /// <summary>The bits of a channel's status that say it sounds.</summary>
   public const int CHANNEL_ON = CHANNEL_START | CHANNEL_STOP | CHANNEL_ECHO | CHANNEL_PHASE;

   /// <summary>The bit of a player's status that says it is paused or done.</summary>
   public const uint PLAYER_PAUSED = 0x80000000;

   /// <summary>The bits of a player's status that say which tracks run.</summary>
   public const uint PLAYER_TRACKS = 0xFFFF;

   private const int CHANNEL_START = 0x80;
   private const int CHANNEL_STOP = 0x40;
   private const int CHANNEL_DECODER = 0x20;
   private const int CHANNEL_LOOP = 0x10;
   private const int CHANNEL_ECHO = 0x04;
   private const int CHANNEL_PHASE = 0x03;

   private const int TRACK_EXISTS = 0x80;
   private const int TRACK_START = 0x40;
   private const int TRACK_CHANGES = 0x0F;
   private const int VOLUME_SET = 0x01;
   private const int VOLUME_CHANGED = 0x03;
   private const int PITCH_SET = 0x04;
   private const int PITCH_CHANGED = 0x0C;

   private const int CLIP_PLAYERS = 2;
   private const int TONE_CHANNELS = 4;
   private const int CALLS_MAX = 3;
   private const int NO_SOUND = 0xFFFF;
   private const int TEMPO_START = 150;
   private const int BYTE_MASK = 0xFF;
   private const int BYTE_BITS = 8;
   private const int REVERB_MASK = 0x7F;

   private sealed class Track
   {
      public PlayedVoice voice = PlayedVoice.NONE;
      public readonly int[] stack = new int[CALLS_MAX];
      public int offset;
      public int flags;
      public int wait;
      public int depth;
      public int repeat;
      public int hold;
      public uint start_offset;
      public int running;
      public int program;
      public int gate;
      public int key;
      public int velocity;
      public int key_offset;
      public int pitch_offset;
      public int transpose;
      public int tune;
      public int bend;
      public int bend_range;
      public int volume;
      public int volume_scale;
      public int pan;
      public int right;
      public int left;
      public int mod;
      public int mod_depth;
      public int mod_type;
      public int lfo_speed;
      public int lfo_phase;
      public int lfo_delay;
      public int lfo_delay_left;
      public int priority;
      public int echo_volume;
      public int echo_length;
      public int channel = NONE;

      /// <summary>Resets everything but the place in the song and the calls.</summary>
      public void reset()
      {
         voice = PlayedVoice.NONE;
         flags = wait = depth = repeat = hold = running = program = gate = key = velocity = 0;
         start_offset = 0;
         key_offset = pitch_offset = transpose = tune = bend = bend_range = 0;
         volume = volume_scale = pan = right = left = 0;
         mod = mod_depth = mod_type = lfo_speed = lfo_phase = lfo_delay = lfo_delay_left = 0;
         priority = echo_volume = echo_length = 0;
         channel = NONE;
      }
   }

   private sealed class Channel
   {
      public PlayedVoice voice = PlayedVoice.NONE;
      public int status;
      public int track;
      public int previous = NONE;
      public int next = NONE;
      public int key;
      public int played_key;
      public int velocity;
      public int priority;
      public int gate;
      public int drum_pan;
      public int right;
      public int left;
      public int attack;
      public int decay;
      public int sustain;
      public int release;
      public int echo_volume;
      public int echo_length;
      public int envelope;
      public uint frequency;

      // Samples only.
      public int position;
      public uint count;
      public uint fraction;
      public int envelope_right;
      public int envelope_left;

      // Tones only.
      public int goal;
      public int sustain_goal;
      public int counter;
      public int pan;
      public int pan_mask;
      public int control;
      public int changes;
      public int length;
      public int sweep;
      public byte[]? loaded_wave;
   }

   private sealed class Player(int first, int count, bool has_start_check)
   {
      public readonly int first = first;
      public readonly int count = count;
      public readonly bool has_start_check = has_start_check;
      public PlayedSong? song;
      public uint status = PLAYER_PAUSED;
      public uint clock;
      public int sound = NO_SOUND;
      public int priority;
      public int tempo;
      public int tempo_left;
   }

   private readonly SoundBank bank;
   private readonly ToneModel tones = new();
   private readonly Channel[] channels = new Channel[TONES_FIRST + TONE_CHANNELS];
   private readonly Track[] tracks;
   private readonly List<Player> players = [];
   private readonly int[] variables = new int[SongFormat.VARIABLES];
   private readonly int player_count;
   private readonly bool is_mono;
   private bool has_started;

   /// <summary>Makes a core ready to play.</summary>
   /// <param name="bank">What it plays.</param>
   /// <param name="is_mono">Whether both sides get the same, whatever the manifest says.</param>
   /// <param name="is_fine">Whether it mixes four times the samples, in 16 bits.</param>
   public SoundCore(SoundBank bank, bool is_mono, bool is_fine)
   {
      this.bank = bank;
      this.is_mono = is_mono || !bank.is_stereo;
      this.is_fine = is_fine;
      player_count = bank.players.Count;

      for (int i = 0; i < channels.Length; i++)
      {
         channels[i] = new Channel();
      }

      for (int i = 0; i < TONE_CHANNELS; i++)
      {
         channels[TONES_FIRST + i].pan_mask = TONE_PAN_BASE << i;
      }

      int first = 0;

      foreach ((int count, bool has_start_check) in bank.players)
      {
         players.Add(new Player(first, count, has_start_check));
         first += count;
      }

      for (int i = 0; i < CLIP_PLAYERS; i++)
      {
         players.Add(new Player(first, AudioRules.CLIP_TRACKS / CLIP_PLAYERS, false));
         first += AudioRules.CLIP_TRACKS / CLIP_PLAYERS;
      }

      tracks = Enumerable.Range(0, first).Select(_ => new Track()).ToArray();
      frame_samples = SAMPLES_PER_FRAME[bank.rate_index];
      segments = RING_BYTES / frame_samples;
      divider = (CPU_CLOCK / (uint)rate + 1) >> 1;
      history = is_fine ? new short[segments * SIDES * frame_samples * FINE_FACTOR] : [];
      fine_right = is_fine ? new int[frame_samples * FINE_FACTOR] : [];
      fine_left = is_fine ? new int[frame_samples * FINE_FACTOR] : [];
      tones.set_output(!this.is_mono);
   }

   /// <summary>Plays a sound of the song table.</summary>
   public void play(int sound)
   {
      (PlayedSong song, int player) = bank.sounds[sound];
      start(players[player], song, sound);
   }

   /// <summary>The player a sound of the song table plays on.</summary>
   public int player_of(int sound) => bank.sounds[sound].player;

   /// <summary>Plays a clip.</summary>
   /// <returns>The player it plays on.</returns>
   public int play(int clip, ClipOptions options)
   {
      int chosen = player_count;
      uint oldest = 0;

      for (int i = player_count; i < players.Count; i++)
      {
         if (tracks[players[i].first].flags == 0 && !has_channel(i))
         {
            chosen = i;
            break;
         }

         if (oldest < players[i].clock)
         {
            (oldest, chosen) = (players[i].clock, i);
         }
      }

      PlayedVoice voice = bank.clips[clip];
      start(players[chosen], options.song_of(voice), clip);
      return chosen;
   }

   /// <summary>Whether a player has ended; a clip has when its first track has no channel left.</summary>
   public bool has_ended(int player)
   {
      if (player >= player_count)
      {
         return !has_channel(player);
      }

      uint status = players[player].status;
      return (status & PLAYER_TRACKS) == 0 || (status & PLAYER_PAUSED) != 0;
   }

   /// <summary>Whether a player has tracks that have not run their end; a clip only counts while it is heard.</summary>
   public bool has_tracks(int player)
   {
      if (player >= player_count)
      {
         return has_channel(player);
      }

      Player owner = players[player];
      return Enumerable.Range(owner.first, owner.count).Any(i => (tracks[i].flags & TRACK_EXISTS) != 0);
   }

   /// <summary>Runs one frame.</summary>
   /// <param name="output">Gets the frame's samples, left and right in turn.</param>
   public void run_frame(Span<short> output)
   {
      if (has_started)
      {
         // The output starts over at the ring's beginning each time it has played every segment.
         if (--segments_left <= 0)
         {
            segments_left = segments;
            read_position = 0;
         }
      }

      has_started = true;

      foreach (Player player in players)
      {
         run_player(player);
      }

      run_tones();
      mix();
      play_out(output);
   }

   /// <summary>What each player, track and channel does now.</summary>
   public SoundFrame state(int frame)
   {
      return new SoundFrame(
         frame,
         players.Select(p => new PlayerState(p.sound, p.status, p.clock, p.priority)).ToArray(),
         tracks.Select(t => new TrackState(t.key, t.velocity, t.volume, t.program, t.offset,
                                           (t.flags & TRACK_EXISTS) != 0)).ToArray(),
         channels.Select((c, i) => new ChannelState(i, c.status, (int)c.voice.kind, c.track, c.key, c.velocity,
                                                    c.priority, c.envelope))
                 .Where(c => c.index < bank.channels || c.index >= TONES_FIRST).ToArray());
   }

   /// <summary>Each track's player and its number there.</summary>
   public (int player, int track)[] owners()
   {
      return players.SelectMany((player, i) => Enumerable.Range(0, player.count).Select(track => (i, track))).ToArray();
   }

   private bool has_channel(int player)
   {
      int first = players[player].first;
      return tracks[first].channel != NONE && channels[tracks[first].channel].track == first + 1;
   }

   private void start(Player player, PlayedSong song, int sound)
   {
      bool is_waiting = player.song is not null && (tracks[player.first].flags & TRACK_START) != 0;
      bool is_playing = (player.status & PLAYER_TRACKS) != 0 && (player.status & PLAYER_PAUSED) == 0;

      if (player.has_start_check && (is_waiting || is_playing) && player.priority > song.priority)
      {
         return;
      }

      player.status = 0;
      player.song = song;
      player.sound = sound;
      player.priority = song.priority;
      player.clock = 0;
      player.tempo = TEMPO_START;
      player.tempo_left = 0;

      for (int i = 0; i < player.count; i++)
      {
         Track track = tracks[player.first + i];
         silence(track);
         track.flags = 0;

         if (i < song.tracks.Count)
         {
            track.flags = TRACK_EXISTS | TRACK_START;
            track.channel = NONE;
            track.offset = song.tracks[i];
         }
      }

      reverb = song.reverb & REVERB_MASK ?? reverb;
   }

   /// <summary>Takes a channel from its track.</summary>
   private void unlink(Channel channel)
   {
      if (channel.track == 0)
      {
         return;
      }

      if (channel.previous != NONE)
      {
         channels[channel.previous].next = channel.next;
      }
      else
      {
         tracks[channel.track - 1].channel = channel.next;
      }

      if (channel.next != NONE)
      {
         channels[channel.next].previous = channel.previous;
      }

      channel.track = 0;
   }

   /// <summary>Stops a track's channels at once.</summary>
   private void silence(Track track)
   {
      if ((track.flags & TRACK_EXISTS) == 0)
      {
         return;
      }

      for (int i = track.channel; i != NONE; i = channels[i].next)
      {
         Channel channel = channels[i];

         if (channel.status != 0)
         {
            if (channel.voice.is_tone)
            {
               stop_tone(channel.voice.kind);
            }

            channel.status = 0;
         }

         channel.track = 0;
      }

      track.channel = NONE;
   }
}
