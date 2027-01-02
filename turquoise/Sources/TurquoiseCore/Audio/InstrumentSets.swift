/// One place of an instrument set: the voice a program, a keymap or a drum key plays.
public struct SetEntry
{
   /// Its number in the set.
   public let index: Int

   /// The bank that holds the voice, or the set itself.
   public let container: String

   /// The voice's number there, or nil after the last one.
   public let position: Int?

   /// The voice, or nil after the last one.
   public let voice: JsonObject?
}

/// A set's window into a bank.
public struct BankWindow
{
   /// The set.
   public let set: String

   /// Its first voice in the bank.
   public let first: Int
}

/// A bank with the windows sets have into it.
public struct BankWindows
{
   /// The bank.
   public let key: String

   /// Its voices.
   public let length: Int

   /// The windows, by their first voice.
   public let windows: [BankWindow]

   /// The pairs of windows that share voices, with how many.
   public var overlaps: [(one: String, other: String, shared: Int)]
   {
      return windows.enumerated().flatMap { index, window in
         windows[(index + 1)...].map {
            (window.set, $0.set, AudioFormat.SET_VOICES - abs($0.first - window.first))
         }
      }.filter { $0.2 > 0 }
   }
}

/// Instrument sets: 128 voices each, their own or a window into a bank that several sets may share.
public enum InstrumentSets
{
   private static let SET_MARK = "instruments:"

   /// A set's voices.
   /// - Parameters:
   ///   - document: The manifest.
   ///   - set: The set's key.
   ///   - count: How many places.
   public static func window(_ document: Document, _ set: String,
                             count: Int = AudioFormat.SET_VOICES) throws -> [SetEntry]
   {
      let (container, voices, offset) = try source(document, set)

      return (0..<max(count, 0)).map { index in
         let at = offset + index
         let is_there = voices.indices.contains(at)
         return SetEntry(index: index, container: container, position: is_there ? at : nil,
                         voice: is_there ? voices[at].object : nil)
      }
   }

   /// The voice at one place of a set, or nil after the last one.
   public static func voice(_ document: Document, _ set: String, _ index: Int) throws -> JsonObject?
   {
      return try window(document, set, count: index + 1).last?.voice
   }

   /// The sets that a voice of a bank, or of a set, belongs to: a change of it changes them all.
   public static func sets(_ document: Document, with container: String, _ position: Int) -> [String]
   {
      return document.data.objects("instrument_sets").filter { set in
         let first = offset(of: set)
         return (set.text("key") == container && set.has("voices"))
            || (set.text("bank") == container && (first..<first + AudioFormat.SET_VOICES).contains(position))
      }.compactMap { $0.text("key") }
   }

   /// Replaces a voice, or adds one at the place just after the last. Refused when the voice has problems, or the
   /// place is too far.
   public static func set_voice(_ document: Document, _ set: String, _ index: Int, _ voice: JsonObject) throws
   {
      guard 0..<AudioFormat.SET_VOICES ~= index else
      {
         throw DocumentError("voice \(index): a set's window has \(AudioFormat.SET_VOICES) entries")
      }

      try check_voice(document, voice, "\(set) voice \(index)")
      let (container, voices, offset) = try source(document, set)
      let at = offset + index

      if at > voices.count
      {
         throw DocumentError("\(set) voice \(index): past the end of \(container) (\(voices.count) voices); "
                             + "add voices first")
      }

      try document.edit("Voice \(index) of \(set)") {
         let live = try AudioManifest.entry(document, container).array_or_new("voices")

         if at == live.count
         {
            live.append(.object(voice.copy()))
         }
         else
         {
            live[at] = .object(voice.copy())
         }
      }
   }

   /// Changes one field of a voice; null removes it.
   public static func set_field(_ document: Document, _ set: String, _ index: Int, _ field: String,
                                _ value: Json) throws
   {
      guard let changed = try voice(document, set, index)?.copy() else
      {
         throw DocumentError("\(set) voice \(index): no voice there")
      }

      if value.is_null
      {
         changed.remove(field)
      }
      else
      {
         changed[field] = value
      }

      try set_voice(document, set, index, changed)
   }

   /// Adds a set: a window into a bank, or one with voices of its own. Gives its key.
   @discardableResult
   public static func add(_ document: Document, _ name: String, bank: String? = nil, offset: Int = 0) throws -> String
   {
      let fields: [(String, Json)] = bank.map { [("bank", .string($0)), ("offset", .int(offset))] }
         ?? [("voices", [])]
      return try AudioManifest.add(document, "instruments", name, fields)
   }

   /// Adds an empty bank and gives its key.
   @discardableResult
   public static func add_bank(_ document: Document, _ name: String) throws -> String
   {
      return try AudioManifest.add(document, "bank", name, [("voices", [])])
   }

   /// Adds a voice at the end of a bank, or of a set with voices of its own, and gives its number there.
   @discardableResult
   public static func append_voice(_ document: Document, _ container: String, _ voice: JsonObject) throws -> Int
   {
      let entry = try AudioManifest.entry(document, container)
      let is_set = container.hasPrefix(SET_MARK)

      if is_set && !entry.has("voices")
      {
         throw DocumentError("\(container) is a window of \(entry.text("bank") ?? "None"): append to the bank")
      }

      let index = entry.array("voices")?.count ?? 0

      if is_set && index >= AudioFormat.SET_VOICES
      {
         throw DocumentError("\(container) has \(AudioFormat.SET_VOICES) voices already")
      }

      try check_voice(document, voice, "\(container) voice \(index)")
      try document.edit("Add voice to \(container)") {
         entry.array_or_new("voices").append(.object(voice.copy()))
      }
      return index
   }

   /// Where a set starts in its bank. A wrong manifest may hold any number; one kept small can be added to.
   private static func offset(of set: JsonObject) -> Int
   {
      let offset = set.integer("offset") ?? 0
      return min(max(offset, Int(Int32.min)), Int(Int32.max))
   }

   /// Moves a set's window in its bank.
   public static func set_offset(_ document: Document, _ set: String, _ offset: Int) throws
   {
      let entry = try AudioManifest.entry(document, set)

      if !entry.has("bank")
      {
         throw DocumentError("\(set) has its own voices, not a window")
      }

      try AudioManifest.edit(document, "Window of \(set)") { entry["offset"] = .int(offset) }
   }

   /// Every bank with the windows into it.
   public static func banks(_ document: Document) -> [BankWindows]
   {
      let sets = document.data.objects("instrument_sets").filter { $0.text("bank") != nil }

      return document.data.objects("voice_banks").map { bank in
         let windows = sets.filter { $0.text("bank") == bank.text("key") }.map {
            BankWindow(set: $0.text("key") ?? "?", first: offset(of: $0))
         }
         return BankWindows(key: bank.text("key") ?? "?", length: bank.array("voices")?.count ?? 0,
                            windows: windows.sorted {
            $0.first == $1.first ? VoiceFields.is_before($0.set, $1.set) : $0.first < $1.first
         })
      }
   }

   private static func check_voice(_ document: Document, _ voice: JsonObject, _ place: String) throws
   {
      let problems = AudioCheck.voice_problems(.object(voice), at: place, known: AudioManifest.known_keys(document))

      if !problems.isEmpty
      {
         throw DocumentError(problems.joined(separator: "; "))
      }
   }

   /// Where a set's voices are, and which of them is its first.
   private static func source(_ document: Document,
                              _ set: String) throws -> (container: String, voices: [Json], offset: Int)
   {
      let entry = try AudioManifest.entry(document, set)

      if let own = entry.array("voices")
      {
         return (set, own.items, 0)
      }

      let bank = entry.text("bank") ?? ""
      let voices = try AudioManifest.entry(document, bank).array("voices")?.items ?? []
      return (bank, voices, offset(of: entry))
   }
}
