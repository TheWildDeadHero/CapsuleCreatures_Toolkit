import Foundation
import TurquoiseCore

/// The audio converters and the edits of audio manifests, for the comparisons with the engine's tools and the Python
/// editor (compare_audio.py, compare_audio_manifest.py).
enum AudioCalls
{
   /// What the names of these calls start with.
   static let MARK = "audio."

   static func answer(_ request: JsonObject, _ call: String) throws -> Json
   {
      switch call
      {
         case "dpcm":
            let data = DpcmCode.encode(request.array("levels")?.integers ?? [],
                                       lookahead: request.integer("lookahead") ?? 0,
                                       is_padded: request["pad"].flag == true)
            let levels = try DpcmCode.decode(data, count: request.integer("read") ?? 0)
            return ["data": text(data), "levels": .integers(levels)]

         case "wav":
            return try wav(request)

         case "assemble":
            return song(try SongCode.assemble(request.text("text") ?? ""))

         case "decode":
            let code = SongBytes(bytes(request, "data"), tracks: request.array("tracks")?.integers ?? [])
            return [.string(SongCode.disassemble(code)), .strings(SongCode.problems(code, at: "here"))]

         case "walk":
            return run(try SongWalker.walk(bytes(request, "data"), start: request.integer("start") ?? 0,
                                           tick_limit: request.integer("limit") ?? 0))

         case "midi":
            return try midi(request)

         case "check":
            return .strings(AudioCheck.run(try document(request)).problems)

         case "edit":
            let document = try document(request)
            let result = try AudioManifestCalls.edit(document, request)
            return [result, .object(document.data), .optional(document.undo_label),
                    .strings(AudioManifest.unsaved_files(document))]

         case "look":
            return try AudioManifestCalls.look(document(request), request)

         case "song_view":
            return try AudioManifestCalls.song_view(request)

         case "save":
            return try AudioManifestCalls.save(request)

         case "listen":
            return try ListeningCalls.listen(request)

         case "listen_pair":
            return try ListeningCalls.pair(request)

         default:
            throw DocumentError("unknown call audio.\(call)")
      }
   }

   /// The manifest of a request.
   static func document(_ request: JsonObject) throws -> Document
   {
      return try Document(data: request.child("manifest") ?? JsonObject(), path: request.text("path") ?? "",
                          schema: AudioFormat.SCHEMA)
   }

   /// Bytes of a request, which are base64 text there.
   static func bytes(_ request: JsonObject, _ name: String) -> [UInt8]
   {
      return [UInt8](Data(base64Encoded: request.text(name) ?? "") ?? Data())
   }

   static func text(_ bytes: [UInt8]) -> Json { .string(Data(bytes).base64EncodedString()) }

   static func list(_ values: [Json]) -> Json { .array(JsonArray(values)) }

   private static func wav(_ request: JsonObject) throws -> Json
   {
      var choices = WavChoices(is_compressed: request["dpcm"].flag == true)
      choices.lookahead = request.integer("lookahead") ?? 1
      choices.is_padded = request["pad"].flag == true
      choices.loop_start = request.integer("loop_start")
      choices.loop_end = request.integer("loop_end")
      choices.key = request.integer("key")
      choices.rate = request.integer("rate")

      if case .double(let tune) = request["tune"]
      {
         choices.tune = tune
      }

      let sample = try WavFile(bytes(request, "file")).convert(choices)
      return [.string(sample.format), .int(sample.pitch), .bool(sample.loop), .int(sample.loop_start),
              .int(sample.length), text(sample.data), .int(sample.samples)]
   }

   private static func midi(_ request: JsonObject) throws -> Json
   {
      let options = try MidiOptions(entry: request.child("entry") ?? JsonObject())
      let made = try MidiSong(bytes(request, "file"), options)
      let runs = try SongWalker.walk(made.code)
      return [.string(made.name), .string(made.instruments), .int(made.priority), .optional(made.reverb),
              song(made.code), list(made.sources.map { [.int($0.track), .int($0.channel)] }), list(runs.map(run)),
              .optional(SongWalker.frames_to_end(runs)), .string(try made.listing())]
   }

   private static func song(_ code: SongBytes) -> Json { [text(code.data), .integers(code.tracks)] }

   private static func run(_ run: TrackRun) -> Json
   {
      let steps = run.steps.map { [.int($0.tick), .int($0.at), .int($0.command), .integers($0.arguments)] as Json }
      return [list(steps), .optional(run.end_tick), .optional(run.loop_tick), .optional(run.loop_to), .int(run.depth)]
   }
}
