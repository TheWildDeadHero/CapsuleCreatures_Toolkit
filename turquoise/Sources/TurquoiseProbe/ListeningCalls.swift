import CZlib
import TurquoiseCore

/// Sounds as they are heard, for the comparison with the engine's own renderer (compare_listening.py).
enum ListeningCalls
{
   /// Plays a sound, a clip, a note or a song.
   static func listen(_ request: JsonObject) throws -> Json
   {
      let document = try AudioCalls.document(request)
      var options = RenderOptions(seconds: number(request, "seconds"))
      options.is_mono = request["mono"].flag == true
      options.is_fine = request["fine"].flag == true

      switch request.text("op")
      {
         case "sound":
            return shown(try Listening.sound(document, number(request, "number"), options))

         case "clip":
            return shown(try Listening.clip(document, number(request, "number"), clip(request), options))

         case "note":
            return shown(try Listening.note(document, request.child("voice") ?? JsonObject(),
                                            key: number(request, "number"), held: number(request, "held"), options))

         default:
            var sound = PreviewSound(song: request.text("song"), player: request.text("player") ?? "")
            sound.muted = Set(request.array("muted")?.integers ?? [])
            return shown(try Listening.play(document, sound, options))
      }
   }

   /// Plays two sounds, one after the other.
   static func pair(_ request: JsonObject) throws -> Json
   {
      let pair = try Listening.pair(AudioCalls.document(request), number(request, "first"), number(request, "second"),
                                    delay: number(request, "delay"), frames: number(request, "frames"))
      let owned = pair.owned.map { owners in
         AudioCalls.list(owners.map { owner in owner.map { [.int($0.sound), .int($0.track)] } ?? .null })
      }
      return [.strings(pair.lines()), .bool(pair.is_refused), .bool(pair.is_one_player),
              AudioCalls.list(pair.playing.map { [.bool($0.first), .bool($0.second)] }), AudioCalls.list(owned),
              shown(pair.render)]
   }

   private static func number(_ request: JsonObject, _ name: String) -> Int { request.integer(name) ?? 0 }

   private static func clip(_ request: JsonObject) -> ClipOptions
   {
      let fields: [WritableKeyPath<ClipOptions, Int>] = [
         \.volume, \.pan, \.pitch, \.hold, \.release, \.chorus, \.priority, \.offset]
      var clip = ClipOptions()

      for (field, value) in zip(fields, request.array("clip")?.integers ?? [])
      {
         clip[keyPath: field] = value
      }

      return clip
   }

   /// A sound: its ends, a hash of each frame's samples, and what each part did in each frame.
   private static func shown(_ render: SoundRender) -> Json
   {
      let size = render.samples_per_frame * SoundRender.SIDES
      let hashes = render.frames.indices.map { hash(render.samples[$0 * size..<($0 + 1) * size]) }
      return [.int(render.rate), .int(render.end.frame ?? 0), .int(render.end.status_frame ?? 0), .strings(hashes),
              AudioCalls.list(render.frames.map { .integers(numbers($0)) })]
   }

   private static func numbers(_ frame: SoundFrame) -> [Int]
   {
      let players = frame.players.flatMap { [$0.sound, Int($0.status), $0.clock, $0.priority] }
      let tracks = frame.tracks.flatMap {
         [$0.key, $0.velocity, $0.volume, $0.program, $0.offset, $0.is_running ? 1 : 0]
      }
      let channels = frame.channels.filter(\.is_on).flatMap {
         [$0.index, $0.status, $0.track, $0.key, $0.velocity, $0.priority, $0.level]
      }
      return players + tracks + channels
   }

   /// The CRC-32 of the samples' bytes, the lowest byte first.
   private static func hash(_ samples: ArraySlice<Int16>) -> String
   {
      return samples.map(\.littleEndian).withUnsafeBytes { bytes in
         String(crc32(0, bytes.bindMemory(to: UInt8.self).baseAddress, uInt(bytes.count)))
      }
   }
}
