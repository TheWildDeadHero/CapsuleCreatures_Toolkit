import AppKit
import TurquoiseCore

/// A list's actions on a row: in the menu of a right click, and on keys.
@MainActor
enum RowActions
{
   /// The role a key stands for, or nil: Delete removes, and the arrows with Option move an entry.
   static func role(of event: NSEvent) -> ActionRole?
   {
      let is_option = event.modifierFlags.contains(.option)

      switch event.keyCode
      {
         case KeyCodes.DELETE, KeyCodes.FORWARD_DELETE: return .remove
         case KeyCodes.UP where is_option: return .up
         case KeyCodes.DOWN where is_option: return .down
         default: return nil
      }
   }

   /// The menu of a right click on a row, or on the free space, where entries can only be added.
   /// - Parameter run: called with the picked action's label.
   static func menu(_ actions: [ListAction], is_on_row: Bool, run: @escaping (String) -> Void) -> NSMenu?
   {
      let offered = actions.filter { is_on_row || $0.role == .add }

      guard !offered.isEmpty else
      {
         return nil
      }

      let menu = NSMenu(title: "")
      menu.autoenablesItems = false
      offered.map { action in EntryMenuItem.make(MenuEntry(action.label) { run(action.label) }) }.forEach(menu.addItem)
      return menu
   }

   /// How often, and after how many seconds each, to look whether the panel has taken the row that was clicked.
   private static let TRIES = 10
   private static let WAIT = 0.03

   /// Runs an action once the panel has taken the clicked row: its actions are for the row that is chosen, and until
   /// it has shown itself again they are for the one before.
   /// - Parameter actions: the actions of the list as it is shown now, or nil while another row is chosen in it.
   static func run(_ label: String, when actions: @escaping () -> [ListAction]?) { attempt(label, TRIES, actions) }

   private static func attempt(_ label: String, _ tries: Int, _ actions: @escaping () -> [ListAction]?)
   {
      if let action = actions()?.first(where: { $0.label == label })
      {
         action.is_enabled ? action.click() : NSSound.beep()
      }
      else if tries > 0
      {
         DispatchQueue.main.asyncAfter(deadline: .now() + WAIT) { attempt(label, tries - 1, actions) }
      }
   }
}
