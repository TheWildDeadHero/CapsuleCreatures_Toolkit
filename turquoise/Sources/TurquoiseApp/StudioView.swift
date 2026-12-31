import SwiftUI

/// The window's content: the page shown and the status bar.
struct StudioView: View
{
   @ObservedObject var model: StudioModel

   var body: some View
   {
      VStack(spacing: 0)
      {
         MapPage(model: model)
         Divider()

         Text(model.status)
            .lineLimit(1)
            .truncationMode(.middle)
            .help(model.status)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(Spacing.SMALL)
      }
   }
}
