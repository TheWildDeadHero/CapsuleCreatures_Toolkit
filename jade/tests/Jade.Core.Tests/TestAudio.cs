using System.Buffers.Binary;
using Jade.Core.Pages;
using Jade.Core.Panels;

namespace Jade.Core.Tests;

/// <summary>A small audio manifest in a folder of its own, open on the Audio page.</summary>
internal sealed class TestAudio : IDisposable
{
   private const int WAV_HEADER = 44;

   private const string MANIFEST = """
      {"schema": "capsule.audio/1",
       "mixer": {"rate": 13379, "channels": 2, "master_volume": 15, "dac_bits": 8, "output": "stereo"},
       "players": [{"name": "music", "tracks": 4, "start_check": false}, {"name": "sfx", "tracks": 2, "start_check": true}],
       "song_table": [{"song": "song:TUNE", "player": "music"}, {"song": "song:HIT", "player": "sfx", "name": "sound:HIT"}],
       "samples": [{"key": "sample:TONE", "format": "pcm8", "pitch": 8192000, "loop": false, "loop_start": 0,
                    "length": 32, "data": "tone.bin"}],
       "waves": [], "keymaps": [{"key": "keymap:HALF", "entries": [ENTRIES]}],
       "voice_banks": [{"key": "bank:ALL", "voices": [
          {"kind": "sample", "sample": "sample:TONE", "key": 60, "attack": 255, "decay": 0, "sustain": 255, "release": 0},
          {"kind": "square", "duty": 2, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15, "release": 0},
          {"kind": "split", "instruments": "instruments:MAIN", "keymap": "keymap:HALF"},
          {"kind": "drums", "instruments": "instruments:MAIN"}]}],
       "instrument_sets": [{"key": "instruments:MAIN", "bank": "bank:ALL", "offset": 0},
                           {"key": "instruments:LATE", "bank": "bank:ALL", "offset": 1}],
       "songs": [
          {"key": "song:TUNE", "instruments": "instruments:MAIN", "priority": 0, "reverb": null, "asm": "tune.cseq"},
          {"key": "song:HIT", "instruments": "instruments:MAIN", "priority": 5, "reverb": 3, "asm": "hit.cseq"}],
       "clips": [{"key": "clip:CRY", "voice": {"kind": "sample", "sample": "sample:TONE", "key": 60, "attack": 255,
                                               "decay": 0, "sustain": 255, "release": 0}}]}
      """;

   private const string TUNE = """
      TRACK
      PROGRAM 0
      VOLUME 100
      TEMPO 75
      NOTE 24 60 v100
      WAIT 24
      NOTE 24 64 v100
      WAIT 24
      END
      TRACK
      PROGRAM 1
      VOLUME 100
      @again:
      NOTE 12 48 v90
      WAIT 24
      JUMP @again
      """;

   private readonly string folder = Directory.CreateTempSubdirectory("jade-audio-").FullName;

   public TestAudio()
   {
      Directory.CreateDirectory(path("reference"));
      File.WriteAllText(path("reference/project.json"),
                        """{"schema": "capsule.project/1", "name": "Test game", "audio": "audio.json"}""");
      string entries = string.Join(',', Enumerable.Range(0, 128).Select(key => key < 60 ? 0 : 1));
      File.WriteAllText(path("audio.json"), MANIFEST.Replace("ENTRIES", entries));
      File.WriteAllText(path("tune.cseq"), TUNE + "\n");
      File.WriteAllText(path("hit.cseq"), "TRACK\nPROGRAM 0\nVOLUME 127\nNOTE 12 72 v127\nWAIT 12\nEND\n");
      File.WriteAllBytes(path("tone.bin"), [.. Enumerable.Range(0, 32).Select(i => (byte)(i < 16 ? 100 : 156))]);
      studio = new Studio(new UserSettings(path("settings.json"))) { host = host };
      studio.status += text => status = text;
   }

   /// <summary>What the status bar says.</summary>
   public string status { get; private set; } = "";

   public Studio studio { get; }

   public AudioPage page => (AudioPage)studio.page_of("audio");

   public SilentHost host { get; } = new();

   /// <summary>Opens the game and shows a panel of the page.</summary>
   public async Task<PagePanel> open(string panel)
   {
      await studio.open(path("reference/project.json"));
      studio.show_page("audio");
      page.view();
      page.show_panel(panel);
      return page.panel;
   }

   public string path(string file) => Path.GetFullPath(Path.Combine(folder, file));

   /// <summary>A sound file of 8-bit samples.</summary>
   public string wav(string file, int samples)
   {
      byte[] raw = new byte[WAV_HEADER + samples];
      "RIFF"u8.CopyTo(raw);
      BinaryPrimitives.WriteInt32LittleEndian(raw.AsSpan(4), raw.Length - 8);
      "WAVEfmt "u8.CopyTo(raw.AsSpan(8));
      raw[16] = 16;
      raw[20] = raw[22] = raw[32] = 1;
      BinaryPrimitives.WriteInt32LittleEndian(raw.AsSpan(24), 8000);
      BinaryPrimitives.WriteInt32LittleEndian(raw.AsSpan(28), 8000);
      raw[34] = 8;
      "data"u8.CopyTo(raw.AsSpan(36));
      BinaryPrimitives.WriteInt32LittleEndian(raw.AsSpan(40), samples);
      raw.AsSpan(WAV_HEADER).Fill(200);
      File.WriteAllBytes(path(file), raw);
      return path(file);
   }

   public void Dispose() => Directory.Delete(folder, true);
}
