import Foundation

/// What a run of the bench wrote: a record for each transcript line, draw, step of effect code and so on.
public struct BenchRun
{
   private static let KIND_KEY = "t"
   private static let LINE = "line"
   private static let DRAW = "rng"
   private static let STEP = "vm"
   private static let ERROR = "error"
   private static let BENCH = "bench"
   private static let TRAPPED = "trapped"

   /// The kinds of records, in the order the event list offers them.
   public static let RECORD_KINDS = [LINE, DRAW, STEP, "event", "request", TRAPPED, "note", "stop", ERROR, BENCH]

   /// How the program ended; 0 when it ran the scenario.
   public let status: Int

   /// The generator it was built with.
   public let generator: String
   public let records: [JsonObject]
   private let errors_text: String

   /// Reads what the bench wrote, one JSON record for each line.
   init(_ output: String, status: Int = 0, errors: String = "",
        generator: String = BenchLanguage.DEFAULT_RNG) throws
   {
      self.status = status
      self.generator = generator
      errors_text = errors

      records = try BenchText.lines(output).enumerated().filter { !$0.element.trimmed.isEmpty }.map { index, line in
         let value: Json

         do
         {
            value = try JsonText.parse(line)
         }
         catch
         {
            throw DocumentError("bench output line \(index + 1): \(words(for: error))")
         }

         guard let record = value.object, record.has(BenchRun.KIND_KEY) else
         {
            throw DocumentError("bench output line \(index + 1): not a record")
         }

         return record
      }
   }

   /// The records of one kind.
   public func records(of kind: String) -> [JsonObject]
   {
      return records.filter { $0.text(BenchRun.KIND_KEY) == kind }
   }

   /// The transcript, as expected ones are saved.
   public var transcript: String
   {
      return records(of: BenchRun.LINE).map { $0["text"].words + "\n" }.joined()
   }

   private var told_errors: [String]
   {
      return records(of: BenchRun.ERROR).map { record in
         (record["where"].is_truthy ? "\(record["where"].words): " : "") + record["message"].words
      }
   }

   /// The bench's errors; what it wrote besides when it failed without any.
   public var errors: [String]
   {
      let (told, text) = (told_errors, errors_text.trimmed)
      return status != 0 && told.isEmpty && !text.isEmpty ? [text] : told
   }

   /// Whether the bench ran the scenario to its end.
   public var is_ok: Bool { status == 0 && told_errors.isEmpty }

   /// What differs from an expected transcript, or why there is none to compare.
   /// - Parameters:
   ///   - scenario: the scenario's file, for the message.
   ///   - name: the expected transcript's file name.
   func differences(_ expected: String, scenario: String, _ name: String) -> [String]
   {
      guard is_ok else
      {
         let told = told_errors.isEmpty ? errors_text.trimmed : told_errors.joined(separator: "; ")
         return ["\(scenario): the bench failed (\(status)): \(told)"]
      }

      return BenchScenario.differences(expected, transcript, name)
   }

   // -- the event list -----------------------------------------------------------------------------------------------

   /// Where a record of effect code points.
   public struct Position: Equatable
   {
      /// The owner as the logic names it ("move:Spark"), and the hook.
      public let owner: String
      public let hook: String

      /// The place in the compiled code, and in the source when the record tells it.
      public let pc: Int
      public let file: String
      public let line: Int
      public let column: Int
      public let template: String
   }

   /// Where a step or a draw of effect code points, or nil for another record.
   public static func position(_ record: JsonObject) -> Position?
   {
      guard record.has("owner"), let pc = record.integer("pc") else
      {
         return nil
      }

      let owner = record["owner"].words.split(separator: " ", maxSplits: 1, omittingEmptySubsequences: false)
      let has_name = owner.count > 1 && !owner[1].isEmpty

      func text(_ key: String) -> String { record.has(key) ? record[key].words : "" }

      return Position(owner: has_name ? "\(owner[0]):\(owner[1])" : "", hook: text("hook"), pc: pc, file: text("file"),
                      line: record.integer("line") ?? 0, column: record.integer("column") ?? 0,
                      template: text("template"))
   }

   /// Every step's position.
   public var positions: [Position] { records(of: BenchRun.STEP).compactMap(BenchRun.position) }

   private static func place(_ record: JsonObject) -> String
   {
      guard let position = position(record) else
      {
         return ""
      }

      let source = !position.file.isEmpty ? " (\(position.file):\(position.line):\(position.column))"
                                          : record["generated"].is_truthy ? " (generated)" : ""
      return "\(record["owner"].words) \(position.hook) pc \(position.pc)\(source)"
   }

   /// A record as one line of text.
   public static func text(_ record: JsonObject) -> String
   {
      func word(_ key: String, _ missing: String = "None") -> String
      {
         return record.has(key) ? record[key].words : missing
      }

      let place = place(record)

      switch record.text(KIND_KEY)
      {
         case LINE:
            return word("text", "")

         case DRAW:
            return "draw #\(word("n")): \(word("value")) [\(word("phase", ""))]" + (place.isEmpty ? "" : " by \(place)")

         case STEP:
            return word("op", "?") + (record.has("value") ? " = \(word("value"))" : "") +
                   (record.has("sub") ? " in \(word("sub"))" : "") + ": \(place)"

         case "event":
            return "\(word("kind")) battler \(word("battler")) target \(word("target")) extra \(word("extra")) " +
                   "a \(word("a")) b \(word("b"))"

         case "request":
            return "request \(word("kind")) of battler \(word("battler")): answer \(word("answer")) " +
                   "(\(record["scripted"].is_truthy ? "scripted" : "default"))"

         case TRAPPED:
            return "trapped: battler \(word("battler")) on turn \(word("turn")) (try_switch hooks keep it from " +
                   "switching out or running)"

         case "note":
            return "note: \(word("message"))"

         case "stop":
            return "stop: \(word("reason")) after \(word("steps")) steps, turn \(word("turn")), outcome " +
                   "\(word("outcome")), \(word("draws")) draws"

         case ERROR:
            return "error: " + (record["where"].is_truthy ? "\(word("where")): " : "") + word("message")

         case BENCH:
            return "bench of \(word("manifest")), generator \(word("rng")): \(word("scenario"))"

         default:
            return JsonText.format_flat(.object(record))
      }
   }

   /// A row of the event list.
   public struct Event
   {
      /// The record's place in the run, and its kind.
      public let index: Int
      public let kind: String
      public let turn: Int
      public let text: String

      /// For a transcript line: the draws made since the line before.
      public let draws: Int
      public let record: JsonObject
   }

   /// The event list, of all records but the first, which tells what ran, or of some kinds.
   public func events(_ kinds: Set<String>? = nil) -> [Event]
   {
      let shown = kinds ?? Set(BenchRun.RECORD_KINDS).subtracting([BenchRun.BENCH])
      var (events, draws, turn): ([Event], Int, Int) = ([], 0, 0)

      for (index, record) in records.enumerated()
      {
         let kind = record[BenchRun.KIND_KEY].words
         turn = record.integer("turn") ?? turn
         draws += kind == BenchRun.DRAW ? 1 : 0
         let marked = kind == BenchRun.LINE ? draws : 0
         draws = kind == BenchRun.LINE ? 0 : draws

         if shown.contains(kind)
         {
            events.append(Event(index: index, kind: kind, turn: turn, text: BenchRun.text(record), draws: marked,
                                record: record))
         }
      }

      return events
   }
}
