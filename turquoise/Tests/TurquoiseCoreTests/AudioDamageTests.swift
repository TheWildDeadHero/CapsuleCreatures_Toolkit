import XCTest
@testable import TurquoiseCore

/// Opens manifests with a wrong value somewhere: the Audio page shows and plays what it can and never stops.
final class AudioDamageTests: XCTestCase
{
   private static let MANIFESTS = 20
   private static let STEPS = 12
   private static let DAMAGE = 2

   /// Values put into a manifest, new each time.
   private static var wrong_values: [Json]
   {
      return [.null, true, -1, 0, 3, 99999, 1.5, .int(Int.max), .int(Int.min), "", "nothing", "a:b", [], [1],
              .object(JsonObject()), .object(JsonObject([("x", 1)]))]
   }

   /// The same numbers each time.
   private struct Numbers: RandomNumberGenerator
   {
      private static let FACTOR: UInt64 = 6364136223846793005
      private static let STEP: UInt64 = 1442695040888963407
      private static let HIGH_BITS: UInt64 = 32

      var state: UInt64

      mutating func next() -> UInt64
      {
         func half() -> UInt64
         {
            state = state &* Numbers.FACTOR &+ Numbers.STEP
            return state >> Numbers.HIGH_BITS
         }

         return half() << Numbers.HIGH_BITS | half()
      }
   }

   private var numbers = Numbers(state: 1)

   func test_wrong_values_never_stop_the_page() throws
   {
      let start = ProcessInfo.processInfo.environment["AUDIO_SEED"].flatMap(UInt64.init) ?? 1
      let count = ProcessInfo.processInfo.environment["AUDIO_COUNT"].flatMap(Int.init) ?? AudioDamageTests.MANIFESTS

      for seed in start..<start + UInt64(count)
      {
         numbers = Numbers(state: seed)
         let files = try TestSounds()
         defer { try? files.delete() }
         var manifest = Json.object(try JsonText.load(files.path("audio.json")))

         for _ in 0..<AudioDamageTests.DAMAGE
         {
            manifest = damaged(manifest)
         }

         try JsonText.save(files.path("audio.json"), manifest)
         use(files.path("audio.json"))
      }
   }

   /// A copy with one value replaced.
   private func damaged(_ value: Json) -> Json
   {
      let wrong = AudioDamageTests.wrong_values.randomElement(using: &numbers) ?? .null

      switch value
      {
         case .object(let object):
            guard let key = object.keys.randomElement(using: &numbers) else
            {
               return wrong
            }

            object[key] = damaged(object[key])
            return value

         case .array(let list):
            guard let place = (0..<list.count).randomElement(using: &numbers) else
            {
               return wrong
            }

            list[place] = damaged(list[place])
            return value

         default:
            return wrong
      }
   }

   /// Opens it and uses controls at random.
   private func use(_ path: String)
   {
      let page = AudioPage()
      let host = SilentHost()
      page.host = host

      guard (try? page.open(path)) != nil else
      {
         return
      }

      for case let panel as AudioPanel in page.inner_panels
      {
         page.show_panel(panel.id)

         for _ in 0..<AudioDamageTests.STEPS
         {
            guard let node = page.view().all.filter({ $0.is_enabled }).randomElement(using: &numbers) else
            {
               continue
            }

            use(node)
         }
      }
   }

   /// Uses one control as a user can.
   private func use(_ node: Node)
   {
      let wrong = [-1, 0, 1, 7, 300].randomElement(using: &numbers) ?? 0

      switch node.kind
      {
         case .tabs(let tabs):
            tabs.tabs.randomElement(using: &numbers).map { tabs.select($0.id) }

         case .button(let button):
            button.click()

         case .number_field(let field):
            field.commit(min(max(wrong, field.range.lowerBound), field.range.upperBound))

         case .text_field(let field):
            field.commit(String(wrong))

         case .choice(let choice):
            choice.options.indices.randomElement(using: &numbers).map(choice.select)

         case .check(let check):
            check.set(!check.value)

         case .table(let table):
            guard let row = table.rows.indices.randomElement(using: &numbers) else
            {
               return
            }

            table.select(row)
            table.activate(row)

         default:
            break
      }
   }
}
