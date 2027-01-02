/// What the table of the record's roles shows.
enum RoleCells
{
   enum Column: String, TableColumn
   {
      case id, name, kind, width_bits = "width", count, count_rule, default_value = "default", stored, bits, offset,
           transfer

      var title: String
      {
         switch self
         {
            case .id: return "ID"
            case .name: return "Role"
            case .width_bits: return "Width"
            case .count_rule: return "Count from"
            case .offset: return "Bit offset"
            case .transfer: return "Transfer keys"
            default: return rawValue.capitalized
         }
      }

      var input: DataTable.Input
      {
         switch self
         {
            case .name, .width_bits, .count, .default_value: return .text
            case .stored: return .check
            default: return .fixed
         }
      }
   }

   /// What the cells of a role that is not in the record say of its bits.
   private static let UNSTORED = "computed on read"
   private static let UNSTORED_TIP = "Computed on read from its generation entry: no record bits"
   private static let STORED_TIP = "Stored in the record; untick to compute it on read from its derived or constant " +
                                   "generation entry (no record bits, not in the hash or the transfer)"

   private static func count_source(_ rule: RecordEdits.CountRule?) -> String
   {
      switch rule
      {
         case .one: return "1"
         case .stat: return "stats"
         case .move: return "move slots"
         case .chosen, .custom: return "chosen"
         case nil: return "?"
      }
   }

   /// The first bit of a role in the compiled record, or nil.
   private static func offset(_ row: RecordEdits.Row, _ layout: RecordLayout?) -> Int?
   {
      guard let layout, row.stored else
      {
         return nil
      }

      switch row.kind
      {
         case .custom:
            return layout.custom.first { $0.name == row.name }?.offset

         case .engine:
            return row.id.map { layout.offsets[$0] }

         case .unknown:
            return nil
      }
   }

   private static let ID_DIGITS = 2

   private static func shown(_ number: Int?) -> String { number.map(String.init) ?? "" }

   static func cell(_ row: RecordEdits.Row, _ column: Column, _ layout: RecordLayout?) -> DataTable.Cell
   {
      let is_custom = row.kind == .custom
      let is_engine = row.kind == .engine
      let style: TextStyle = is_engine ? .muted : .normal
      let unstored_tip = row.stored ? nil : UNSTORED_TIP

      switch column
      {
         case .id:
            return .init(row.id.map { "0x" + $0.hexadecimal(digits: ID_DIGITS) } ?? "?", style)

         case .name:
            return .init(row.name ?? "", style, enabled: is_custom,
                         tip: row.required ? "Every battle needs this role" : unstored_tip)

         case .kind:
            return .init(row.kind.rawValue, style)

         case .width_bits:
            return .init(shown(row.width), enabled: row.width_editable,
                         tip: row.width_editable ? "1-\(shown(row.width_max)) bits"
                                                 : is_engine ? "Fixed by the engine" : nil)

         case .count:
            return .init(shown(row.count), enabled: row.count_editable,
                         tip: row.count_editable ? "1-\(shown(row.count_max)) elements" : nil)

         case .count_rule:
            return .init(count_source(row.count_rule))

         case .default_value:
            return .init(shown(row.default), enabled: is_custom)

         case .stored:
            return .init(ticked: row.stored, enabled: is_custom, tip: is_custom ? STORED_TIP : nil)

         case .bits:
            return .init(row.stored ? shown(row.bits) : UNSTORED, enabled: false, tip: unstored_tip)

         case .offset:
            return .init(row.stored ? shown(offset(row, layout)) : UNSTORED, enabled: false, tip: unstored_tip)

         case .transfer:
            let keys = row.transfer_values.map(RecordEdits.hash_text)
            return .init(RecordEdits.transfer_text(row), enabled: false,
                         tip: keys.isEmpty ? nil : "Transfer keys: \(BattleChecks.listed(keys))")
      }
   }
}
