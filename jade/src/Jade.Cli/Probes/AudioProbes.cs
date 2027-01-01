using Jade.Core.Compilers.Audio;
using Jade.Core.Compilers.Audio.Midi;
using Jade.Core.Json;

namespace Jade.Cli.Probes;

/// <summary>The audio compiler and its parts (the engine's tools/audio_compiler.py and tools/audio).</summary>
internal static class AudioProbes
{
   /// <summary>Adds them.</summary>
   public static void add(ProbeTable table)
   {
      table.add("audio.assemble", request =>
      {
         AssembledSong song = SongAssembler.assemble(request.text("text")!);
         return new JsonObject { ["data"] = Convert.ToHexStringLower(song.data),
                                ["tracks"] = EditRun.numbers(song.tracks) };
      });
      table.add("audio.decode", decode);
      table.add("audio.dpcm", request =>
      {
         List<int> levels = [.. request.array("levels")!.Select(v => (int)(long)v!)];
         byte[] made = Dpcm.encode(levels, (int)request.integer("lookahead", 0), request.get("pad") is true);
         return new JsonObject
         {
            ["data"] = Convert.ToHexStringLower(made), ["levels"] = EditRun.numbers(Dpcm.decode(made, levels.Count)),
         };
      });
      table.add("audio.sample", request =>
      {
         ConvertedSample sample = SampleConverter.convert_entry(request.child("entry")!, request.text("folder")!);
         return new JsonObject
         {
            ["entry"] = sample.entry("sample:X", "x.bin"), ["data"] = Convert.ToHexStringLower(sample.data),
            ["header"] = Convert.ToHexStringLower(sample.header()), ["samples"] = (long)sample.samples,
         };
      });
      table.add("audio.midi", convert_midi);
      table.add("audio.check", request =>
      {
         AudioManifest made = AudioManifest.check(request.get("manifest"), request.text("folder")!);
         return new JsonObject
         {
            ["problems"] = new JsonArray(made.problems), ["notes"] = new JsonArray(made.notes),
         };
      });
      table.add("audio.compile", request =>
      {
         string path = request.text("path")!;
         AudioManifest made = AudioManifest.load(path);
         JsonObject usage = [];

         foreach ((string category, OrderedDictionary<string, int> counts) in AudioSource.usage(made))
         {
            JsonObject names = [];
            usage[category] = names;

            foreach ((string name, int count) in counts)
            {
               names[name] = (long)count;
            }
         }

         return new JsonObject
         {
            ["files"] = new JsonArray(AudioSource.write(made, Path.GetFileName(path), (int)request.integer("parts", 0),
                                                        (int)request.integer("part_bytes", 0))),
            ["usage"] = usage,
         };
      });
   }

   private static JsonObject decode(JsonObject request)
   {
      byte[] data = Convert.FromHexString(request.text("data")!);
      AssembledSong song = new(data, [.. request.array("tracks")!.Select(v => (int)(long)v!)]);
      return new JsonObject
      {
         ["commands"] = new JsonArray(SongDecoder.decode(data).Select(c => new JsonArray
         {
            (long)c.at, (long)c.size, c.text, (long?)c.target, c.error,
         })),
         ["text"] = SongDecoder.disassemble(data, song.tracks),
         ["problems"] = new JsonArray(SongDecoder.check(song, "song")),
      };
   }

   private static JsonObject convert_midi(JsonObject request)
   {
      MidiOptions options = MidiOptions.of(request.child("options")!);
      MidiSong made = MidiSong.convert(Convert.FromHexString(request.text("data")!), options);
      List<SongWalk> walks = [.. made.song.tracks.Select(t => SongWalk.follow(made.song.data, t))];
      return new JsonObject
      {
         ["entry"] = made.entry("x.seq"), ["data"] = Convert.ToHexStringLower(made.song.data),
         ["sources"] = new JsonArray(made.sources.Select(s => new JsonArray { (long)s.track, (long)s.channel })),
         ["walks"] = new JsonArray(walks.Select(walk)), ["frames"] = (long?)SongWalk.frames_to_end(walks),
         ["options"] = made.options.text(),
      };
   }

   /// <summary>What a track plays.</summary>
   public static JsonObject walk(SongWalk walk)
   {
      return new JsonObject
      {
         ["steps"] = new JsonArray(walk.steps.Select(s => new JsonArray
         {
            s.tick, (long)s.at, (long)s.command, new JsonArray(s.arguments.Select(a => (object?)a)),
         })),
         ["end"] = walk.end_tick, ["loop"] = walk.loop_tick, ["loop_to"] = (long?)walk.loop_to,
      };
   }
}
