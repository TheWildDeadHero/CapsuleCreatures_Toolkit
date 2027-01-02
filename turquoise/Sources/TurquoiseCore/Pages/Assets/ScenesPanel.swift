/// The scenes of the engine's animation sandbox as the engine itself draws them, frame by frame. The pictures come from
/// a program that is built with the engine's tests.
final class ScenesPanel: AssetPanel
{
   enum Key
   {
      static let SCENES = "engine scenes"
      static let SCREEN = "scene screen"
      static let VIEWER = "scene viewer"
   }

   private static let LEFT_WIDTH = 300.0
   private static let ZOOM = 2

   private var scenes: [EngineScene] = []
   private var viewer: SceneViewer?

   /// What the viewer's own check said.
   private var report: (text: String, is_right: Bool)?

   /// The frame whose picture was asked for; nil: the viewer has none.
   private var shown: (frame: Int, image: PixelImage?)?
   private lazy var bar = FrameBar { [weak self] _ in self?.show_frame() }

   override var inner_panels: [Panel] { [bar] }

   override func appear()
   {
      if scenes.isEmpty
      {
         scenes = SceneList.read(project.engine)
         bar.set_range(1...max(1, (scenes.last?.frames.upperBound ?? 1) - 1), showing: 1)

         let kept = host.remembered(Key.VIEWER).flatMap { Program.is_file($0) ? $0 : nil }
         viewer = (kept ?? SceneViewer.find(project.engine)).flatMap { try? SceneViewer($0) }
      }

      show_frame()
   }

   override func leave()
   {
      bar.stop()
      super.leave()
   }

   // -- the viewer ---------------------------------------------------------------------------------------------------

   private func find()
   {
      if let found = SceneViewer.find(project.engine)
      {
         use(found)
      }
      else
      {
         host.tell("Find the viewer", "No \(SceneViewer.NAME) found: build the engine's tests, or browse for it.")
      }
   }

   private func browse()
   {
      host.open_file(FileQuestion("The engine's \(SceneViewer.NAME)", [])).map(use)
   }

   private func use(_ path: String)
   {
      guard !path.trimmed.isEmpty else
      {
         return refresh()
      }

      (viewer, report, shown) = (nil, nil, nil)

      attempt("Scene viewer")
      {
         let next = try SceneViewer(path.trimmed)
         viewer = next
         host.remember(next.program.path, for: Key.VIEWER)
      }

      show_frame()
   }

   private func check()
   {
      do
      {
         let found = try viewer?.check()
         report = found.map { ($0.report, $0.is_right) }
      }
      catch
      {
         report = (words(for: error), false)
      }

      refresh()
   }

   /// Gets the picture of the frame; the viewer runs only while the tab is in front.
   private func show_frame()
   {
      if let viewer, shown?.frame != bar.frame
      {
         shown = (bar.frame, nil)

         do
         {
            shown = (bar.frame, try viewer.frame(bar.frame))
         }
         catch
         {
            // Told once: playing would tell it for every frame.
            bar.stop()
            host.tell("Scene viewer", words(for: error))
         }
      }

      refresh()
   }

   // -- what it shows ------------------------------------------------------------------------------------------------

   private var scene: EngineScene? { scenes.first { $0.frames.contains(bar.frame) } }

   private var viewer_view: Node
   {
      let entries = scenes.map { ListEntry("\($0.index)", $0.name, detail: "frames \($0.frames.lowerBound) to " +
                                                                           "\($0.frames.upperBound - 1)") }

      return .column(
         Node.text("Viewer", viewer?.program.path ?? "",
                   placeholder: "Not found: find it or browse for it") { [weak self] in
            self?.use($0)
         }.with(key: Key.VIEWER, tip: "The engine's program \(SceneViewer.NAME)"),
         .row(Node.button("Find") { [weak self] in self?.find() }.with(tip: "Looks in the engine's build folders"),
              .button("Browse...") { [weak self] in self?.browse() },
              Node.button("Check") { [weak self] in self?.check() }
                 .with(tip: "Runs two rounds of every scene", enabled: viewer != nil)),
         report.map { .label(($0.is_right ? "Passed: " : "Failed: ") + $0.text, $0.is_right ? .normal : .error) },
         Node(.list(EntryList(entries, selected: scene.map { "\($0.index)" }) { [weak self] id in
            self?.bar.stop()
            self?.scenes.first { "\($0.index)" == id }.map { self?.bar.show($0.frames.lowerBound) }
         })).with(key: Key.SCENES, fills: true))
   }

   override func view() -> Node
   {
      let place = scene.map { ": scene \($0.index) \($0.name), its frame \(bar.frame - $0.frames.lowerBound)" } ?? ""
      let picture = shown?.image.map { image -> Node in
         .scroll(Node(.picture(PixelPicture(image, zoom: ScenesPanel.ZOOM))).with(key: Key.SCREEN))
      }

      let missing = viewer == nil ? "No viewer yet: build the engine's tests (\(SceneViewer.NAME)), then find it."
                                  : "This frame can't be shown."

      return Node.split(is_horizontal: true, viewer_view.with(width: ScenesPanel.LEFT_WIDTH),
                        Node.column((picture ?? .label(missing, .muted)).with(fills: true),
                                    .label("Frame \(bar.frame)\(place)"), Node(.embedded(bar)))).with(fills: true)
   }
}
