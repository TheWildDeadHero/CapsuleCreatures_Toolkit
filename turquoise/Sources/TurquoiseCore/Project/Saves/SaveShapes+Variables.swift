/// The variables of a bank, as a save that the editor makes sets them.
extension SaveShapes.Bank
{
   struct Variable
   {
      let name: String

      /// Its place among the bank's bytes, and its size.
      let offset: Int
      let bytes: Int
      let range: ClosedRange<Int>
   }

   /// The bank's variables; none for flags and names.
   var variables: [Variable]
   {
      guard name.hasPrefix(SaveShapes.VARIABLES) else
      {
         return []
      }

      return entries.compactMap { entry in
         guard let fields = entry.array?.items, let name = fields.first?.text else
         {
            return nil
         }

         // The offset, the size and the sign; then the range, when it is not the usual one of the size.
         let numbers = fields.dropFirst().compactMap(\.whole)
         let own = numbers.count > SaveShapes.USUAL_FIELDS ? numbers[SaveShapes.USUAL_FIELDS]...numbers.last! : nil
         return Variable(name: name, offset: numbers[0], bytes: numbers[1],
                         range: own ?? SaveShapes.USUAL_RANGES[numbers[1]] ?? 0...0)
      }
   }
}
