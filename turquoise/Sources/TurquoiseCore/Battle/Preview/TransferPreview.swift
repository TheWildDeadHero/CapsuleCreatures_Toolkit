/// What becomes of a creature that another game sends (Structure > Record: Preview).
public struct TransferPreview
{
   private static let REFUSED_EGG = "the creature is an egg, and this game's records have no role for eggs " +
                                    "(Structure > Eggs can let such eggs arrive hatched)"

   /// The record as it was sent, as it arrived, and with the derived roles it did not have computed again.
   public let sent: JsonObject
   public let plain: JsonObject
   public let record: JsonObject

   /// What happened to values on the way: narrowed, dropped, defaulted, egg.
   public let flags: [String]

   /// The roles that came with the record, and those the import computed.
   public let received: [String]
   public let rederived: [String]

   /// Bytes the record takes on the way.
   public let bytes: Int

   private static func sender(_ project: BattleProject, _ path: String?) throws -> CompiledBattle
   {
      guard let path else
      {
         return try RecordPreview.compiled(project)
      }

      do
      {
         return try CompiledBattle(path, .init(page: BattleProject.code_page(of: path)))
      }
      catch
      {
         throw DocumentError("the sending battle data \(Files.name(of: path)): \(words(for: error))")
      }
   }

   /// Sends a record with typed-in values to a game.
   /// - Parameters:
   ///   - project: the game that receives it.
   ///   - species: the sender's species, or nil for none.
   ///   - values: values by role; roles the sender's records do not hold are left out.
   ///   - path: another game's battle manifest, or nil when the game sends to itself.
   public init(_ project: BattleProject, _ species: String?, _ values: [(String, Json)],
               from path: String? = nil) throws
   {
      let receiver = try RecordPreview.compiled(project)
      let sender = try TransferPreview.sender(project, path)
      let (from, to) = (RecordTable(sender), RecordTable(receiver))
      let given = try RecordPreview.record(sender, species, values)
      sent = JsonObject(given.entries.filter { from.role($0.0) != nil })

      let transfer = RecordTransfer(try RecordBytes(from, sent), from: from, to: to)
      let takes_eggs = (receiver.combine.eggs?.flags ?? receiver.transfer_flags) & BattleEggs.TRANSFER_HATCH_FLAG != 0

      guard takes_eggs || !transfer.notes.contains(.egg) else
      {
         throw DocumentError(TransferPreview.REFUSED_EGG)
      }

      let record = try CreaturePreview(receiver, transfer.record.values).rederived(keeping: transfer.received)
      plain = transfer.record.values
      self.record = record
      flags = RecordTransfer.Note.allCases.filter(transfer.notes.contains).map(\.rawValue)
      received = transfer.received.sorted()
      rederived = receiver.generation.filter {
         $0.kind_name == BattleProgression.DERIVED_KIND && !transfer.received.contains($0.role) && record.has($0.role)
      }.map(\.role)
      bytes = RecordTransfer.size(from)
   }
}
