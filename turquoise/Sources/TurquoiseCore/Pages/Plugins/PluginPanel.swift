/// A tab of the Plugins page.
class PluginPanel: Panel
{
   let plugins: GamePlugins

   init(_ plugins: GamePlugins)
   {
      self.plugins = plugins
      super.init()
   }

   /// The document its Undo works on.
   var document: Document? { nil }

   /// Called when the tab comes to the front.
   func appear() {}

   /// What stands in place of the tab's content while no plugin runs, or nil.
   var waiting_view: Node?
   {
      switch plugins.state
      {
         case .empty:
            return .column(.label("This game has no plugins", .heading),
                           .label("Add one on the Plugins tab."))

         case .loading:
            return .column(.label("Loading the game's plugins...", .heading))

         case .failed(let words):
            return .column(.label("The game's plugins do not run", .heading), .label(words, .error))

         case .loaded:
            return nil
      }
   }

   /// A text to read, with scroll bars when it is long.
   static func reading(_ key: String, _ text: String) -> Node
   {
      var field = CodeField(text: text, color: { _ in [] }) { _ in }
      field.is_read_only = true
      return Node(.code(field)).with(key: key, fills: true)
   }
}
