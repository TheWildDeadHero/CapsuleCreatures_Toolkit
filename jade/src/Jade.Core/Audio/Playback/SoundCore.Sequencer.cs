using Jade.Core.Compilers.Audio;
using Jade.Core.Documents;

namespace Jade.Core.Audio.Playback;

/// <content>Players and tracks: the songs' commands, notes and what changes them.</content>
internal sealed partial class SoundCore
{
   private const int COMMANDS_MAX = 1 << 16;
   private const int PRIORITY_MAX = 255;
   private const int SIGNED_OFFSET = 64;
   private const int TWICE = 2;
   private const int WORD_BYTES = 2;
   private const int START_BYTES = 4;

   private const int TRACK_BEND_RANGE = 2;
   private const int TRACK_VOLUME_SCALE = 64;
   private const int TRACK_LFO_SPEED = 22;

   private const int DRUM_HAS_PAN = 0x80;
   private const int DRUM_PAN_MIDDLE = 0xC0;
   private const int SWEEP_OFF = 0x08;
   private const int SWEEP_TIME = 0x70;

   private const int VARIABLE_MASK = SongFormat.VARIABLES - 1;
   private const int OPERATIONS_WITH_VALUE = 3;
   private const int COMPARISONS = 6;

   private const int EXT_ECHO_VOLUME = 0;
   private const int EXT_ECHO_LENGTH = 1;
   private const int EXT_RELEASE = 2;
   private const int EXT_HOLD = 3;
   private const int EXT_START = 4;
   private const int EXT_ATTACK = 5;
   private const int EXT_DECAY = 6;
   private const int EXT_SUSTAIN = 7;
   private const int EXT_LENGTH = 8;
   private const int EXT_SWEEP = 9;

   private const int MOD_PITCH = 0;
   private const int MOD_VOLUME = 1;
   private const int MOD_PAN = 2;
   private const int LFO_QUARTER = 64;
   private const int LFO_HALF = 128;
   private const int LFO_SHIFT = 6;
   private const int MOD_PITCH_STEP = 16;
   private const int PITCH_STEPS = 4;

   private const int VOLUME_SCALE_SHIFT = 5;
   private const int MOD_VOLUME_SHIFT = 7;
   private const int SIDE_SHIFT = 8;
   private const int CHANNEL_VOLUME_SHIFT = 14;
   private const int SIDE_MIDDLE = 128;
   private const int SIDE_MAX = 127;
   private const int LEVEL_MAX = 255;

   private const int KEYS_PER_OCTAVE = 12;
   private const int SAMPLE_KEY_MAX = 178;
   private const int OCTAVES_MAX = 14;
   private const int FRACTION_TOP_SHIFT = 24;
   private const int PRODUCT_SHIFT = 32;
   private const int TONE_KEY_MIN = 36;
   private const int TONE_KEY_MAX = 130;
   private const int TONE_FREQUENCY_BASE = 2048;
   private const int NOISE_KEY_MIN = 21;

   /// <summary>2^31 times the frequency of each key of an octave.</summary>
   private static readonly uint[] octave =
   [
      2147483648, 2275179671, 2410468894, 2553802834, 2705659852, 2866546760, 3037000500, 3217589947, 3408917802,
      3611622603, 3826380858, 4053909305,
   ];

   /// <summary>The tone channels' frequencies of the lowest octave.</summary>
   private static readonly int[] tone_octave =
      [-2004, -1891, -1785, -1685, -1591, -1501, -1417, -1337, -1262, -1192, -1125, -1062];

   /// <summary>The noise channel's register for each key: a shift and a divisor.</summary>
   private static readonly byte[] noise_keys =
   [
      0xD7, 0xD6, 0xD5, 0xD4, 0xC7, 0xC6, 0xC5, 0xC4, 0xB7, 0xB6, 0xB5, 0xB4, 0xA7, 0xA6, 0xA5, 0xA4,
      0x97, 0x96, 0x95, 0x94, 0x87, 0x86, 0x85, 0x84, 0x77, 0x76, 0x75, 0x74, 0x67, 0x66, 0x65, 0x64,
      0x57, 0x56, 0x55, 0x54, 0x47, 0x46, 0x45, 0x44, 0x37, 0x36, 0x35, 0x34, 0x27, 0x26, 0x25, 0x24,
      0x17, 0x16, 0x15, 0x14, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x01, 0x00,
   ];

   private static int signed(int value) => unchecked((sbyte)value);

   /// <summary>Runs a player's ticks of one frame, then passes its tracks' changes on to their channels.</summary>
   private void run_player(Player player)
   {
      if ((player.status & PLAYER_PAUSED) != 0)
      {
         return;
      }

      int left = player.tempo_left + player.tempo;

      while (left >= TEMPO_START)
      {
         uint running = 0;

         for (int i = 0; i < player.count; i++)
         {
            Track track = tracks[player.first + i];

            if ((track.flags & TRACK_EXISTS) != 0)
            {
               running |= 1u << i;
               run_track(player, track, player.first + i + 1);
            }
         }

         player.clock++;

         if (running == 0)
         {
            player.tempo_left = left;
            player.status = PLAYER_PAUSED;
            return;
         }

         player.status = running;
         left -= TEMPO_START;
      }

      player.tempo_left = left;

      for (int i = 0; i < player.count; i++)
      {
         Track track = tracks[player.first + i];

         if ((track.flags & TRACK_EXISTS) != 0 && (track.flags & TRACK_CHANGES) != 0)
         {
            change_channels(track);
         }
      }
   }

   /// <summary>One tick of a track.</summary>
   private void run_track(Player player, Track track, int rank)
   {
      for (int i = track.channel, next; i != NONE; i = next)
      {
         Channel channel = channels[i];
         next = channel.next;

         if ((channel.status & CHANNEL_ON) == 0)
         {
            unlink(channel);
         }
         else if (channel.gate > 0 && --channel.gate == 0)
         {
            channel.status |= CHANNEL_STOP;
         }
      }

      if ((track.flags & TRACK_START) != 0)
      {
         track.reset();
         track.flags = TRACK_EXISTS;
         track.bend_range = TRACK_BEND_RANGE;
         track.volume_scale = TRACK_VOLUME_SCALE;
         track.lfo_speed = TRACK_LFO_SPEED;
         track.voice = new PlayedVoice { kind = VoiceKind.SquareSweep };
      }

      byte[] data = player.song!.data;

      for (int commands = 0; track.wait == 0; commands++)
      {
         if (commands == COMMANDS_MAX)
         {
            throw new DocumentError($"track {rank - player.first - 1} goes in a circle without a wait");
         }

         int command = peek(data, track);

         if (command < SongFormat.COMMAND_FIRST)
         {
            command = track.running;
         }
         else
         {
            track.offset++;

            if (command < SongFormat.WAIT_FIRST || command >= SongFormat.PROGRAM)
            {
               track.running = command;
            }
         }

         if (command < SongFormat.COMMAND_FIRST)
         {
            end(track);
         }
         else if (SongFormat.is_note(command))
         {
            play_note(player, track, rank, SongFormat.LENGTHS[command - SongFormat.NOTE_FIRST]);
         }
         else if (SongFormat.is_wait(command))
         {
            track.wait = SongFormat.LENGTHS[command - SongFormat.WAIT_FIRST];
         }
         else
         {
            run_command(player, track, data, command);
         }

         if (track.flags == 0)
         {
            return;
         }
      }

      track.wait--;
      run_lfo(track);
   }

   private void run_lfo(Track track)
   {
      if (track.lfo_speed == 0 || track.mod_depth == 0)
      {
         return;
      }

      if (track.lfo_delay_left > 0)
      {
         track.lfo_delay_left--;
         return;
      }

      track.lfo_phase = (track.lfo_phase + track.lfo_speed) & BYTE_MASK;
      int wave = signed(track.lfo_phase - LFO_QUARTER) < 0 ? signed(track.lfo_phase) : LFO_HALF - track.lfo_phase;
      int mod = signed((track.mod_depth * wave) >> LFO_SHIFT);

      if (mod != track.mod)
      {
         track.mod = mod;
         track.flags |= track.mod_type == MOD_PITCH ? PITCH_CHANGED : VOLUME_CHANGED;
      }
   }

   /// <summary>The next byte. A song that runs past its last byte ends there.</summary>
   private static int peek(byte[] data, Track track)
   {
      return track.offset < data.Length ? data[track.offset] : SongFormat.END;
   }

   private static int take(byte[] data, Track track)
   {
      int value = peek(data, track);
      track.offset++;
      return value;
   }

   private static int take_word(byte[] data, Track track)
   {
      int low = take(data, track);
      return low | (take(data, track) << BYTE_BITS);
   }

   /// <summary>Goes to the address that follows, or past it.</summary>
   private static void jump(byte[] data, Track track, bool is_taken)
   {
      int target = take_word(data, track);
      track.offset = is_taken ? target : track.offset;
   }

   private void run_command(Player player, Track track, byte[] data, int command)
   {
      switch (command)
      {
         case SongFormat.JUMP:
            jump(data, track, true);
            break;

         case SongFormat.CALL when track.depth < CALLS_MAX:
            track.stack[track.depth++] = track.offset + WORD_BYTES;
            jump(data, track, true);
            break;

         case SongFormat.RETURN:
            if (track.depth > 0)
            {
               track.offset = track.stack[--track.depth];
            }

            break;

         case SongFormat.REPEAT:
            int times = take(data, track);

            if (times == 0)
            {
               jump(data, track, true);
               break;
            }

            track.repeat = (track.repeat + 1) & BYTE_MASK;
            bool is_again = track.repeat < times;
            track.repeat = is_again ? track.repeat : 0;
            jump(data, track, is_again);
            break;

         case SongFormat.VARIABLE:
            run_variable(track, data);
            break;

         case SongFormat.PRIORITY:
            track.priority = take(data, track);
            break;

         case SongFormat.TEMPO:
            player.tempo = take(data, track) * TWICE;
            break;

         case SongFormat.TRANSPOSE:
            track.transpose = signed(take(data, track));
            track.flags |= PITCH_CHANGED;
            break;

         case SongFormat.PROGRAM:
            track.program = take(data, track);
            track.voice = player.song!.program(track.program);
            break;

         case SongFormat.VOLUME:
            track.volume = take(data, track);
            track.flags |= VOLUME_CHANGED;
            break;

         case SongFormat.PAN:
            track.pan = signed(take(data, track) - SIGNED_OFFSET);
            track.flags |= VOLUME_CHANGED;
            break;

         case SongFormat.BEND:
            track.bend = signed(take(data, track) - SIGNED_OFFSET);
            track.flags |= PITCH_CHANGED;
            break;

         case SongFormat.BEND_RANGE:
            track.bend_range = take(data, track);
            track.flags |= PITCH_CHANGED;
            break;

         case SongFormat.LFO_SPEED:
            track.lfo_speed = take(data, track);
            clear_mod(track, track.lfo_speed == 0);
            break;

         case SongFormat.LFO_DELAY:
            track.lfo_delay = take(data, track);
            break;

         case SongFormat.MOD_DEPTH:
            track.mod_depth = take(data, track);
            clear_mod(track, track.mod_depth == 0);
            break;

         case SongFormat.MOD_TYPE:
            int type = take(data, track);
            track.flags |= type == track.mod_type ? 0 : VOLUME_CHANGED | PITCH_CHANGED;
            track.mod_type = type;
            break;

         case SongFormat.FINE_TUNE:
            track.tune = signed(take(data, track) - SIGNED_OFFSET);
            track.flags |= PITCH_CHANGED;
            break;

         case SongFormat.EXTENDED:
            run_further(track, data);
            break;

         case SongFormat.NOTE_OFF:
            release_note(track, data);
            break;

         default:
            end(track);
            break;
      }
   }

   /// <summary>A command that reckons with the song's variables, or jumps by them.</summary>
   private void run_variable(Track track, byte[] data)
   {
      int operation = take(data, track);
      int place = take(data, track) & VARIABLE_MASK;
      int value = take(data, track);
      int old = variables[place];
      int other = variables[value & VARIABLE_MASK];

      if (operation < SongFormat.VARIABLE_FIRST_JUMP)
      {
         int right = operation < OPERATIONS_WITH_VALUE ? value : other;
         variables[place] = (operation % OPERATIONS_WITH_VALUE) switch
         {
            0 => right,
            1 => old + right,
            _ => old - right,
         } & BYTE_MASK;
      }
      else if (operation < SongFormat.VARIABLE_OPERATIONS)
      {
         int comparison = operation - SongFormat.VARIABLE_FIRST_JUMP;
         int right = comparison < COMPARISONS ? value : other;
         jump(data, track, (comparison % COMPARISONS) switch
         {
            0 => old == right,
            1 => old != right,
            2 => old > right,
            3 => old >= right,
            4 => old <= right,
            _ => old < right,
         });
      }
   }

   /// <summary>A command of the second table.</summary>
   private void run_further(Track track, byte[] data)
   {
      int command = take(data, track);

      switch (command)
      {
         case EXT_ECHO_VOLUME:
            track.echo_volume = take(data, track);
            break;

         case EXT_ECHO_LENGTH:
            track.echo_length = take(data, track);
            break;

         case EXT_ATTACK or EXT_DECAY or EXT_SUSTAIN or EXT_RELEASE:
            int value = take(data, track);
            track.voice = track.voice.kind == VoiceKind.Split ? track.voice : command switch
            {
               EXT_ATTACK => track.voice with { attack = value },
               EXT_DECAY => track.voice with { decay = value },
               EXT_SUSTAIN => track.voice with { sustain = value },
               _ => track.voice with { release = value },
            };
            break;

         case EXT_HOLD:
            // The command runs again on each tick until it has waited long enough.
            int before = track.offset - WORD_BYTES;
            int ticks = take_word(data, track);

            if (track.hold < ticks)
            {
               track.hold++;
               track.offset = before;
               track.wait = 1;
            }
            else
            {
               track.hold = 0;
            }

            break;

         case EXT_START:
            track.start_offset = 0;

            for (int i = 0; i < START_BYTES; i++)
            {
               track.start_offset |= (uint)take(data, track) << (i * BYTE_BITS);
            }

            break;

         case EXT_LENGTH:
            track.voice = track.voice with { length = take(data, track) };
            break;

         case EXT_SWEEP:
            track.voice = track.voice with { pan_sweep = take(data, track) };
            break;

         default:
            end(track);
            break;
      }
   }

   /// <summary>Ends a track: its notes are released and no longer belong to it.</summary>
   private void end(Track track)
   {
      for (int i = track.channel; i != NONE; i = channels[i].next)
      {
         Channel channel = channels[i];

         if ((channel.status & CHANNEL_ON) != 0)
         {
            channel.status |= CHANNEL_STOP;
         }

         unlink(channel);
      }

      track.flags = 0;
   }

   /// <summary>Releases the newest note of a key; without a key, of the last one played.</summary>
   private void release_note(Track track, byte[] data)
   {
      if (peek(data, track) < SongFormat.COMMAND_FIRST)
      {
         track.key = take(data, track);
      }

      for (int i = track.channel; i != NONE; i = channels[i].next)
      {
         Channel channel = channels[i];

         if ((channel.status & (CHANNEL_START | CHANNEL_PHASE)) != 0 && (channel.status & CHANNEL_STOP) == 0 &&
             channel.played_key == track.key)
         {
            channel.status |= CHANNEL_STOP;
            break;
         }
      }
   }

   private static void clear_mod(Track track, bool is_off)
   {
      if (is_off)
      {
         track.mod = 0;
         track.lfo_phase = 0;
         track.flags |= track.mod_type == MOD_PITCH ? PITCH_CHANGED : VOLUME_CHANGED;
      }
   }

   private void play_note(Player player, Track track, int rank, int length)
   {
      byte[] data = player.song!.data;
      track.gate = length;

      // A key, a velocity and further ticks may follow; what is missing stays as it was.
      if (peek(data, track) < SongFormat.COMMAND_FIRST)
      {
         track.key = take(data, track);

         if (peek(data, track) < SongFormat.COMMAND_FIRST)
         {
            track.velocity = take(data, track);

            if (peek(data, track) < SongFormat.COMMAND_FIRST)
            {
               track.gate = (track.gate + take(data, track)) & BYTE_MASK;
            }
         }
      }

      PlayedVoice voice = track.voice;
      int key = track.key;
      int drum_pan = 0;

      if (voice.is_choice)
      {
         bool is_drum = voice.kind == VoiceKind.Drums;
         voice = bank.voice_at(voice.set, is_drum ? key : voice.keymap[key]);

         if (is_drum)
         {
            key = voice.key;
            drum_pan = (voice.pan_sweep & DRUM_HAS_PAN) != 0
               ? signed((voice.pan_sweep - DRUM_PAN_MIDDLE) * TWICE)
               : 0;
         }
      }

      if (voice.is_choice || voice.kind == VoiceKind.None)
      {
         return;
      }

      int priority = Math.Min(player.priority + track.priority, PRIORITY_MAX);
      int chosen = voice.is_tone ? free_tone(voice.kind, priority, rank) : free_channel(priority, rank);

      if (chosen == NONE)
      {
         return;
      }

      Channel channel = channels[chosen];
      unlink(channel);
      channel.previous = NONE;
      channel.next = track.channel;

      if (track.channel != NONE)
      {
         channels[track.channel].previous = chosen;
      }

      track.channel = chosen;
      channel.track = rank;
      track.lfo_delay_left = track.lfo_delay;
      clear_mod(track, track.lfo_delay != 0);
      reckon(track);

      channel.voice = voice;
      channel.gate = track.gate;
      channel.played_key = track.key;
      channel.velocity = track.velocity;
      channel.priority = priority;
      channel.key = key;
      channel.drum_pan = drum_pan;
      channel.attack = voice.attack;
      channel.decay = voice.decay;
      channel.sustain = voice.sustain;
      channel.release = voice.release;
      channel.echo_volume = track.echo_volume;
      channel.echo_length = track.echo_length;
      set_sides(channel, track);
      channel.frequency = frequency_of(channel, track);

      if (voice.is_tone)
      {
         channel.length = voice.length;
         bool is_swept = (voice.pan_sweep & DRUM_HAS_PAN) == 0 && (voice.pan_sweep & SWEEP_TIME) != 0;
         channel.sweep = is_swept ? voice.pan_sweep : SWEEP_OFF;
      }
      else
      {
         channel.count = track.start_offset;
      }

      channel.status = CHANNEL_START;
      track.flags &= ~TRACK_CHANGES;
   }

   /// <summary>The channel of a tone, unless a more important note has it.</summary>
   private int free_tone(VoiceKind kind, int priority, int rank)
   {
      int chosen = TONES_FIRST + (kind - VoiceKind.SquareSweep);
      Channel channel = channels[chosen];
      bool is_taken = (channel.status & CHANNEL_ON) != 0 && (channel.status & CHANNEL_STOP) == 0;
      bool is_ours = channel.priority < priority || (channel.priority == priority && channel.track >= rank);
      return !is_taken || is_ours ? chosen : NONE;
   }

   /// <summary>
   /// A channel for a sample: a silent one, else the least important of those being released, else the least
   /// important that is not above the new note; of equals, the one of the last track.
   /// </summary>
   private int free_channel(int priority, int rank)
   {
      int found = NONE;
      int best_priority = priority;
      int best_track = rank;
      bool has_released = false;

      for (int i = 0; i < bank.channels; i++)
      {
         Channel channel = channels[i];

         if ((channel.status & CHANNEL_ON) == 0)
         {
            return i;
         }

         bool is_released = (channel.status & CHANNEL_STOP) != 0;

         if (is_released && !has_released)
         {
            (has_released, best_priority, best_track, found) = (true, channel.priority, channel.track, i);
            continue;
         }

         bool is_better = channel.priority < best_priority ||
                          (channel.priority == best_priority && channel.track >= best_track);

         if (is_released == has_released && is_better)
         {
            (best_priority, best_track, found) = (channel.priority, channel.track, i);
         }
      }

      return found;
   }

   /// <summary>Reckons a track's volumes and pitch from what the commands have set.</summary>
   private static void reckon(Track track)
   {
      if ((track.flags & VOLUME_SET) != 0)
      {
         int volume = (track.volume * track.volume_scale) >> VOLUME_SCALE_SHIFT;
         int pan = track.pan * TWICE;

         if (track.mod_type == MOD_VOLUME)
         {
            volume = (volume * (track.mod + SIDE_MIDDLE)) >> MOD_VOLUME_SHIFT;
         }
         else if (track.mod_type == MOD_PAN)
         {
            pan += track.mod;
         }

         pan = Math.Clamp(pan, -SIDE_MIDDLE, SIDE_MAX);
         track.right = (((pan + SIDE_MIDDLE) * volume) >> SIDE_SHIFT) & BYTE_MASK;
         track.left = (((SIDE_MAX - pan) * volume) >> SIDE_SHIFT) & BYTE_MASK;
      }

      if ((track.flags & PITCH_SET) != 0)
      {
         int pitch = (track.tune + track.bend * track.bend_range) * PITCH_STEPS + (track.transpose << BYTE_BITS);
         pitch += track.mod_type == MOD_PITCH ? track.mod * MOD_PITCH_STEP : 0;
         track.key_offset = signed(pitch >> BYTE_BITS);
         track.pitch_offset = pitch & BYTE_MASK;
      }

      track.flags &= ~(VOLUME_SET | PITCH_SET);
   }

   private static void set_sides(Channel channel, Track track)
   {
      int right = channel.velocity * (SIDE_MIDDLE + channel.drum_pan) * track.right;
      int left = channel.velocity * (SIDE_MAX - channel.drum_pan) * track.left;
      channel.right = Math.Min(right >> CHANNEL_VOLUME_SHIFT, LEVEL_MAX);
      channel.left = Math.Min(left >> CHANNEL_VOLUME_SHIFT, LEVEL_MAX);
   }

   private void change_channels(Track track)
   {
      reckon(track);

      for (int i = track.channel, next; i != NONE; i = next)
      {
         Channel channel = channels[i];
         next = channel.next;

         if ((channel.status & CHANNEL_ON) == 0)
         {
            unlink(channel);
            continue;
         }

         if ((track.flags & VOLUME_CHANGED) != 0)
         {
            set_sides(channel, track);
            channel.changes |= TONE_VOLUME;
         }

         if ((track.flags & PITCH_CHANGED) != 0)
         {
            channel.frequency = frequency_of(channel, track);
            channel.changes |= TONE_PITCH;
         }
      }

      track.flags &= ~TRACK_CHANGES;
   }

   private static uint frequency_of(Channel channel, Track track)
   {
      int key = Math.Max(channel.key + track.key_offset, 0);
      return channel.voice.is_tone
         ? tone_frequency(channel.voice.kind, key, track.pitch_offset)
         : sample_frequency(channel.voice.sample!, key, track.pitch_offset);
   }

   /// <summary>How fast a sample plays at a key.</summary>
   /// <param name="sample">The sample.</param>
   /// <param name="key">The key.</param>
   /// <param name="fine">256ths of the way to the next one.</param>
   private static uint sample_frequency(PlayedSample sample, int key, int fine)
   {
      if (key > SAMPLE_KEY_MAX)
      {
         (key, fine) = (SAMPLE_KEY_MAX, BYTE_MASK);
      }

      ulong low = factor(key);
      ulong high = factor(key + 1);
      ulong between = low + (((high - low) * ((ulong)fine << FRACTION_TOP_SHIFT)) >> PRODUCT_SHIFT);
      return (uint)(((ulong)sample.pitch * between) >> PRODUCT_SHIFT);

      static ulong factor(int key) => octave[key % KEYS_PER_OCTAVE] >> (OCTAVES_MAX - key / KEYS_PER_OCTAVE);
   }

   /// <summary>The register value of a tone at a key.</summary>
   private static uint tone_frequency(VoiceKind kind, int key, int fine)
   {
      if (kind == VoiceKind.Noise)
      {
         return noise_keys[Math.Clamp(key - NOISE_KEY_MIN, 0, noise_keys.Length - 1)];
      }

      (key, fine) = key < TONE_KEY_MIN ? (0, 0)
                  : key - TONE_KEY_MIN > TONE_KEY_MAX ? (TONE_KEY_MAX, BYTE_MASK)
                  : (key - TONE_KEY_MIN, fine);
      int low = tone_octave[key % KEYS_PER_OCTAVE] >> (key / KEYS_PER_OCTAVE);
      int high = tone_octave[(key + 1) % KEYS_PER_OCTAVE] >> ((key + 1) / KEYS_PER_OCTAVE);
      return (uint)(low + ((fine * (high - low)) >> BYTE_BITS) + TONE_FREQUENCY_BASE);
   }
}
