/// How the window is laid out and worked with.
public enum StudioLayout: String, CaseIterable
{
   /// As other Mac applications.
   case native

   /// As the Python editor.
   case python

   private static let KEY = "turquoise/view"

   /// The layout the user chose, or nil before the first choice: then the application asks.
   public static func chosen(in settings: UserSettings) -> StudioLayout?
   {
      return settings[KEY].flatMap(StudioLayout.init)
   }

   /// Remembers the choice.
   public static func choose(_ layout: StudioLayout, in settings: UserSettings) { settings[KEY] = layout.rawValue }
}
