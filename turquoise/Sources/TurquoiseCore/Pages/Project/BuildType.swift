/// What a build makes, and whether the game starts after it. The cases are in the order of the list; the first is the
/// default, and the values are their names in the settings.
public enum BuildType: String, CaseIterable
{
   case build, release, test

   public var title: String
   {
      switch self
      {
         case .build: return "Build"
         case .release: return "Release build"
         case .test: return "Build and test"
      }
   }

   /// What it does.
   public var tip: String
   {
      switch self
      {
         case .build: return "Build the debug preset"
         case .release: return "Build the release preset"
         case .test: return "Build the debug preset and start it"
      }
   }

   /// Whether it makes the debug preset, and not the release preset.
   var is_debug: Bool { self != .release }

   /// Whether it starts the result.
   var is_run: Bool { self == .test }

   /// Whether it can be made for all systems at once.
   var takes_all: Bool { self == .release }
}
