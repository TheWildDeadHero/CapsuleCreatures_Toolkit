import SwiftUI
import TurquoiseCore

/// A list with what can be done with its entries in a small bar below it: + and - first, as in other Mac applications,
/// then the arrows, and the rest in a menu.
struct ActionList<Content: View>: View
{
   let actions: [ListAction]
   @ViewBuilder let content: () -> Content

   var body: some View
   {
      if actions.isEmpty
      {
         content()
      }
      else
      {
         VStack(spacing: 0)
         {
            content()
            ActionBar(actions: actions)
         }
      }
   }
}

private struct ActionBar: View
{
   private static let HEIGHT: CGFloat = 24
   private static let BUTTON: CGFloat = 26

   let actions: [ListAction]

   var body: some View
   {
      let added = actions.filter { $0.role == .add }
      let others = actions.filter { $0.role == .duplicate || $0.role == .rename }

      HStack(spacing: 0)
      {
         if added.count == 1
         {
            button(added[0], "plus")
         }
         else if !added.isEmpty
         {
            menu(added, "plus", "Add")
         }

         buttons(.remove, "minus")
         buttons(.up, "chevron.up")
         buttons(.down, "chevron.down")

         if !others.isEmpty
         {
            menu(others, "ellipsis.circle", "More")
         }

         Spacer(minLength: 0)
      }
      .frame(height: ActionBar.HEIGHT)
      .background(Color(nsColor: .controlBackgroundColor))
      .border(Color(nsColor: .separatorColor))
   }

   private func buttons(_ role: ActionRole, _ symbol: String) -> some View
   {
      return ForEach(Array(actions.filter { $0.role == role }.enumerated()), id: \.offset) { button($1, symbol) }
   }

   private func button(_ action: ListAction, _ symbol: String) -> some View
   {
      return Button(action: action.click)
      {
         Image(systemName: symbol).frame(width: ActionBar.BUTTON, height: ActionBar.HEIGHT).contentShape(Rectangle())
      }
      .buttonStyle(.borderless)
      .disabled(!action.is_enabled)
      .help(action.tip ?? action.label)
      .accessibilityLabel(action.label)
   }

   private func menu(_ actions: [ListAction], _ symbol: String, _ title: String) -> some View
   {
      return Menu
      {
         ForEach(Array(actions.enumerated()), id: \.offset) { _, action in
            Button(action.label, action: action.click).disabled(!action.is_enabled)
         }
      }
      label:
      {
         Image(systemName: symbol)
      }
      .menuStyle(.borderlessButton)
      .menuIndicator(.hidden)
      .frame(width: ActionBar.BUTTON)
      .help(title)
      .accessibilityLabel(title)
   }
}
