import Foundation
@testable import TurquoiseCore

/// A small audio manifest in a folder of its own, with a WAV and a MIDI file to import.
struct TestSounds
{
   private static let SAMPLE_LEVELS = 64
   private static let LEVEL_STEP = 4
   private static let WAV_RATE = 8000

   private static let MANIFEST = """
      {"schema": "capsule.audio/1",
       "mixer": {"rate": 13379, "channels": 5, "master_volume": 12, "dac_bits": 8, "output": "stereo"},
       "players": [{"name": "music", "tracks": 10, "start_check": false},
                   {"name": "sfx", "tracks": 3, "start_check": true}],
       "song_table": [{"song": "song:tune", "player": "music"}, {"song": "song:beep", "player": "sfx"}],
       "samples": [{"key": "sample:saw", "format": "pcm8", "pitch": 13700096, "loop": true, "loop_start": 0,
                    "length": 64, "data": "samples/saw.bin"}],
       "waves": [],
       "keymaps": [{"key": "keymap:halves", "entries": ENTRIES}],
       "voice_banks": [{"key": "bank:main", "voices": [
          {"kind": "sample", "sample": "sample:saw", "key": 60, "attack": 255, "decay": 0, "sustain": 255,
           "release": 0},
          {"kind": "square", "duty": 2, "length": 0, "key": 60, "attack": 0, "decay": 0, "sustain": 15, "release": 0},
          {"kind": "split", "instruments": "instruments:main", "keymap": "keymap:halves"},
          {"kind": "drums", "instruments": "instruments:main"}]}],
       "instrument_sets": [{"key": "instruments:main", "bank": "bank:main", "offset": 0},
                           {"key": "instruments:late", "bank": "bank:main", "offset": 1}],
       "songs": [{"key": "song:tune", "instruments": "instruments:main", "priority": 0, "reverb": null,
                  "asm": "songs/tune.cseq"},
                 {"key": "song:beep", "instruments": "instruments:main", "priority": 5, "reverb": null,
                  "asm": "songs/beep.cseq"}],
       "clips": [{"key": "clip:saw", "voice":
          {"kind": "sample", "sample": "sample:saw", "key": 60, "attack": 255, "decay": 0, "sustain": 255,
           "release": 0}}]}
      """

   private static let TUNE = """
      TRACK
      TEMPO 75
      PROGRAM 0
      VOLUME 100
      NOTE 24 c4 v100
      WAIT 24
      END
      TRACK
      PROGRAM 1
      VOLUME 100
      NOTE 12 c5 v100
      WAIT 12
      END

      """

   private static let BEEP = "TRACK\nPROGRAM 1\nVOLUME 100\nNOTE 6 c5 v100\nWAIT 6\nEND\n"

   /// A MIDI file: one track at 24 ticks a beat, program 0 and one note of a beat.
   private static let MIDI: [UInt8] = Array("MThd".utf8) + [0, 0, 0, 6, 0, 0, 0, 1, 0, 24] + Array("MTrk".utf8)
      + [0, 0, 0, 15, 0, 0xC0, 0, 0, 0x90, 60, 100, 24, 0x80, 60, 0, 0, 0xFF, 0x2F, 0]

   let folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString

   init() throws
   {
      let entries = (0..<AudioFormat.KEYS).map { $0 < AudioFormat.BASE_KEY ? "0" : "1" }.joined(separator: ", ")
      let manifest = TestSounds.MANIFEST.replacingOccurrences(of: "ENTRIES", with: "[\(entries)]")
      let levels = (0..<TestSounds.SAMPLE_LEVELS).map { UInt8($0 * TestSounds.LEVEL_STEP) }
      try write("audio.json", Array(manifest.utf8))
      try write("samples/saw.bin", (levels + [0]).map { $0 ^ 0x80 })
      try write("songs/tune.cseq", Array(TestSounds.TUNE.utf8))
      try write("songs/beep.cseq", Array(TestSounds.BEEP.utf8))
      try write("jingle.mid", TestSounds.MIDI)
      try write("hum.wav", TestSounds.wav(levels))
   }

   func path(_ file: String) -> String { folder + "/" + file }

   func write(_ file: String, _ content: [UInt8]) throws { try Files.write(path(file), content) }

   func delete() throws { try FileManager.default.removeItem(atPath: folder) }

   /// A mono WAV file of eight bits.
   private static func wav(_ levels: [UInt8]) -> [UInt8]
   {
      func bytes(_ value: Int, _ count: Int) -> [UInt8] { (0..<count).map { UInt8(value >> ($0 * 8) & 0xFF) } }

      let format = bytes(1, 2) + bytes(1, 2) + bytes(WAV_RATE, 4) + bytes(WAV_RATE, 4) + bytes(1, 2) + bytes(8, 2)
      return Array("RIFF".utf8) + bytes(36 + levels.count, 4) + Array("WAVEfmt ".utf8) + bytes(format.count, 4) + format
         + Array("data".utf8) + bytes(levels.count, 4) + levels
   }
}
