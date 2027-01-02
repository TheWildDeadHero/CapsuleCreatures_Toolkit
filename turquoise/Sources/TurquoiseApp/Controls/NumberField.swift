import SwiftUI

/// A whole number with a text box and arrows. What is typed counts once it is entered, and stays inside the range.
struct NumberField: View
{
   private static let BOX_WIDTH: CGFloat = 56

   let label: String
   let value: Int
   let range: ClosedRange<Int>
   let change: (Int) -> Void

   var body: some View
   {
      LabeledContent(label)
      {
         HStack(spacing: 0)
         {
            TextField(label, value: number, format: .number.grouping(.never))
               .labelsHidden()
               .multilineTextAlignment(.trailing)
               .frame(width: NumberField.BOX_WIDTH)

            Stepper(label, value: number, in: range)
               .labelsHidden()
         }
      }
   }

   private var number: Binding<Int>
   {
      return Binding
      {
         value
      }
      set:
      {
         let wanted = min(max($0, range.lowerBound), range.upperBound)

         if wanted != value
         {
            change(wanted)
         }
      }
   }
}
