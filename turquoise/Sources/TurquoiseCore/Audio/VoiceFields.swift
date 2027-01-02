/// One field of a voice.
public struct VoiceField
{
   /// Its name.
   public let name: String

   /// The highest value of a number, or 0.
   public var high = 0

   /// The kind of key it names, or nil.
   public var kind: String?

   /// Whether it is on or off.
   public var is_flag = false
}

/// The kinds of voices: the fields of each, new ones, and their summary for lists.
public enum VoiceFields
{
   private static let KEY = VoiceField(name: "key", high: AudioFormat.KEY_MAX)
   private static let PAN_SWEEP = VoiceField(name: "pan_sweep", high: AudioFormat.BYTE_MAX)
   private static let DUTY = VoiceField(name: "duty", high: 3)

   private static let TONE = [
      VoiceField(name: "length", high: 63), KEY, VoiceField(name: "even_pitch", is_flag: true),
      VoiceField(name: "attack", high: 7), VoiceField(name: "decay", high: 7), VoiceField(name: "sustain", high: 15),
      VoiceField(name: "release", high: 7)]

   private static let ENVELOPE = ["attack", "decay", "sustain", "release"]

   private static let FIELDS: [String: [VoiceField]] = [
      "none": [],
      "sample": [VoiceField(name: "sample", kind: "sample"), KEY, VoiceField(name: "fixed_rate", is_flag: true),
                 VoiceField(name: "reverse", is_flag: true)]
         + ENVELOPE.map { VoiceField(name: $0, high: AudioFormat.BYTE_MAX) } + [PAN_SWEEP],
      "square_sweep": [DUTY, VoiceField(name: "sweep", high: AudioFormat.BYTE_MAX)] + TONE,
      "square": [DUTY] + TONE + [PAN_SWEEP],
      "wave": [VoiceField(name: "wave", kind: "wave")] + TONE + [PAN_SWEEP],
      "noise": [VoiceField(name: "period", high: 1)] + TONE + [PAN_SWEEP],
      "split": [VoiceField(name: "instruments", kind: "instruments"), VoiceField(name: "keymap", kind: "keymap")],
      "drums": [VoiceField(name: "instruments", kind: "instruments")]]

   /// What a new voice holds. A null is a key still to be chosen.
   private static let START_VALUES: [String: [(String, Json)]] = [
      "none": [],
      "sample": [("sample", nil), ("key", .int(AudioFormat.BASE_KEY)), ("attack", 255), ("decay", 0),
                 ("sustain", 255), ("release", 0)],
      "square_sweep": [("duty", 2), ("sweep", 0)] + START_TONE,
      "square": [("duty", 2)] + START_TONE,
      "wave": [("wave", nil)] + START_TONE,
      "noise": [("period", 0)] + START_TONE,
      "split": [("instruments", nil), ("keymap", nil)],
      "drums": [("instruments", nil)]]

   private static let START_TONE: [(String, Json)] = [
      ("length", 0), ("key", .int(AudioFormat.BASE_KEY)), ("attack", 0), ("decay", 0), ("sustain", 15),
      ("release", 0)]

   /// A kind's fields, in the editor's order.
   public static func of(_ kind: String) -> [VoiceField] { FIELDS[kind] ?? [] }

   /// A new voice. What it refers to is the manifest's first key of that kind; what another voice also has is kept.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - kind: The new voice's kind.
   ///   - like: The voice it replaces, or nil.
   public static func create(_ document: Document, _ kind: String, like: JsonObject? = nil) throws -> JsonObject
   {
      guard let start = START_VALUES[kind] else
      {
         throw DocumentError("voice kind must be one of \(AudioFormat.VOICE_KINDS.joined(separator: ", "))")
      }

      let voice = JsonObject([("kind", .string(kind))] + start)

      for field in of(kind)
      {
         if let wanted = field.kind
         {
            let keys = AudioManifest.keys(document, wanted)
            let old = like?.text(field.name).flatMap { keys.contains($0) ? $0 : nil }
            voice[field.name] = .optional(old ?? keys.min(by: is_before))
         }
         else if !field.is_flag, let number = like?.integer(field.name), 0...field.high ~= number
         {
            voice[field.name] = .int(number)
         }
      }

      return voice
   }

   /// Whether a text comes before another by their characters' codes, as the engine's tools sort.
   static func is_before(_ a: String, _ b: String) -> Bool
   {
      return a.unicodeScalars.lexicographicallyPrecedes(b.unicodeScalars)
   }

   /// A voice in one line.
   /// - Parameter voice: The voice, or nil after a bank's last one.
   public static func summary(_ voice: JsonObject?) -> String
   {
      guard let voice else
      {
         return "(past the bank: none)"
      }

      func shown(_ field: String, _ missing: Json = nil) -> String { voice.get(field, missing: missing).words }

      let kind = shown("kind", "?")
      let envelope = ENVELOPE.map { shown($0, 0) }.joined(separator: "/")
      let at_key = "key \(shown("key", .int(AudioFormat.BASE_KEY))) ADSR \(envelope)"

      switch kind
      {
         case "sample":
            let flags = ["fixed_rate", "reverse"].filter { voice[$0].is_truthy }
            return (["sample \(shown("sample")) \(at_key)"] + flags).joined(separator: " ")

         case "square_sweep":
            return "\(kind) duty \(shown("duty", 0)) sweep \(shown("sweep", 0)) \(at_key)"

         case "square":
            return "\(kind) duty \(shown("duty", 0)) \(at_key)"

         case "wave":
            return "wave \(shown("wave")) \(at_key)"

         case "noise":
            return "noise period \(shown("period", 0)) \(at_key)"

         case "split":
            return "split \(shown("instruments")) by \(shown("keymap"))"

         case "drums":
            return "drums \(shown("instruments"))"

         default:
            return kind
      }
   }
}
