using Jade.Core.Json;

namespace Jade.Core.Compilers.Audio.Midi;

/// <summary>A song made from a MIDI file.</summary>
/// <param name="name">Its name.</param>
/// <param name="options">How it was made.</param>
/// <param name="song">Its bytes.</param>
/// <param name="sources">The MIDI track and channel of each track.</param>
public sealed record MidiSong(string name, MidiOptions options, AssembledSong song,
                              IReadOnlyList<(int track, int channel)> sources)
{
   private const int REVERB_MAX = 127;
   private const int LARGEST_SONG = 0x10000;

   /// <summary>Makes a song: a track for each channel of each MIDI track that has notes.</summary>
   /// <param name="data">The MIDI file.</param>
   /// <param name="options">How.</param>
   /// <param name="name">Its name unless the options have one.</param>
   /// <exception cref="ManifestError">The file or an option is wrong.</exception>
   public static MidiSong convert(byte[] data, MidiOptions options, string name = "song")
   {
      if (options.priority < 0 || options.priority > byte.MaxValue || options.volume < 0 ||
          options.volume > byte.MaxValue)
      {
         throw new ManifestError("priority and volume must be 0-255");
      }

      if (options.reverb < 0 || options.reverb > REVERB_MAX)
      {
         throw new ManifestError($"reverb must be 0-{REVERB_MAX}");
      }

      MidiReader reader = new(data, options.factor);
      IReadOnlyList<MidiEvent> sequence = reader.sequence;
      MidiTrackWriter writer = new(options);
      List<MidiTrackCode> codes = [];
      List<(int, int)> sources = [];

      foreach ((int number, long start) in reader.tracks.Index())
      {
         for (int channel = 0; channel < MidiReader.CHANNELS; channel++)
         {
            (List<MidiEvent> track, bool has_notes) = reader.read_track(start, channel);

            if (!has_notes)
            {
               continue;
            }

            (List<MidiEvent> events, long wait) =
               MidiTiming.prepare(track, sequence, reader.division, options, codes.Count == 0);

            if (codes.Count == 0)
            {
               // The first track alone sets the speed.
               sequence = [.. sequence.Where(e => e.kind != MidiKind.tempo)];
            }

            if (options.compress)
            {
               MidiPatterns.find(events);
            }

            codes.Add(writer.write(events, wait));
            sources.Add((number, channel));
         }
      }

      return codes.Count <= SongAssembler.MAX_TRACKS
         ? new MidiSong(options.name is null or "" ? name : options.name, options, join(codes), sources)
         : throw new ManifestError($"{codes.Count} tracks (at most {SongAssembler.MAX_TRACKS})");
   }

   /// <summary>The manifest's entry of it.</summary>
   /// <param name="path">The file with its bytes.</param>
   /// <param name="key">Its key, or null for its name's.</param>
   public JsonObject entry(string path, string? key = null)
   {
      return new JsonObject
      {
         ["key"] = key ?? $"song:{name}", ["instruments"] = options.instruments, ["priority"] = (long)options.priority,
         ["reverb"] = (long?)options.reverb, ["data"] = path,
         ["tracks"] = new JsonArray(song.tracks.Select(t => (object?)(long)t)),
      };
   }

   private static AssembledSong join(List<MidiTrackCode> codes)
   {
      List<byte> data = [];
      List<int> tracks = [];

      foreach (MidiTrackCode code in codes)
      {
         int start = data.Count;
         tracks.Add(start);
         data.AddRange(code.code);

         foreach ((int at, (MidiLabel, long) label) in code.targets)
         {
            if (!code.labels.TryGetValue(label, out int target))
            {
               throw new ManifestError($"track {tracks.Count}: undefined label {MidiTrackCode.shown(label)}");
            }

            target += start;
            data[start + at] = (byte)target;
            data[start + at + 1] = (byte)(target >> 8);
         }
      }

      return data.Count <= LARGEST_SONG
         ? new AssembledSong([.. data], tracks)
         : throw new ManifestError($"{data.Count} bytes of song data (at most {LARGEST_SONG})");
   }
}
