/// The project manifest the Project page has open, with what its tabs share.
final class OpenProject
{
   private static let BUILD_FOLDER = "gba_memory/build_folder/"

   let document: Document

   /// The engine the game is built with.
   let engine: String

   /// The toolkit's folder, or nil when it was not found.
   let toolkit: String?
   private let settings: UserSettings

   init(_ document: Document, engine: String, toolkit: String?, settings: UserSettings)
   {
      self.document = document
      self.engine = engine
      self.toolkit = toolkit
      self.settings = settings
   }

   /// The game's folder.
   var folder: String { ProjectManifest.game_folder(document.path) }

   /// The build folders beside the game, those for the GBA first.
   var near_builds: [String] { BuildFolder.near(folder, engine: engine) }

   /// The build folder used last, else the first one beside the game; empty: none.
   var build_folder: String
   {
      get { settings[OpenProject.BUILD_FOLDER + document.path] ?? near_builds.first ?? "" }
      set { settings[OpenProject.BUILD_FOLDER + document.path] = newValue }
   }
}

/// A tab of the Project page.
class ProjectPanel: Panel
{
   let game: OpenProject

   init(_ game: OpenProject)
   {
      self.game = game
      super.init()
   }

   /// The document its Undo works on.
   var document: Document? { game.document }

   /// Called when the tab comes to the front: other tabs and programs may have changed files.
   func appear() {}

   /// The row to choose the build folder with.
   func build_folder_row(_ use: @escaping (String) -> Void) -> Node
   {
      return .row(.text("Build folder", game.build_folder, names: game.near_builds, use).with(
                     tip: "A folder CMake builds in; those for the GBA come first", fills: true),
                  .button("Browse...")
                  { [weak self] in
                     if let self, let folder = host.open_folder("Build folder", start: game.build_folder)
                     {
                        use(folder)
                     }
                  })
   }
}
