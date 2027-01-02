/// Asks how images become frames of a sprite.
final class ImageImportForm: Panel
{
   /// The key and size of the sprite they are for, when it is new.
   struct NewSprite
   {
      var key: String
      var size: (w: Int, h: Int)
   }

   private(set) var steps = ImageImport()
   private(set) var duration = SpriteEdits.DEFAULT_DURATION
   private(set) var new: NewSprite?
   private let has_duration: Bool

   /// - Parameters:
   ///   - new: the sprite the images are for when it has to be made.
   ///   - has_duration: whether each image becomes a step of the animation.
   init(new: NewSprite? = nil, has_duration: Bool = true)
   {
      self.new = new
      self.has_duration = has_duration
      super.init()
   }

   static func name(_ size: (w: Int, h: Int)) -> String { "\(size.w) x \(size.h)" }

   private func set(_ change: () -> Void)
   {
      change()
      refresh()
   }

   private func pick_color()
   {
      if let color = host.ask_color("Transparent color", start: steps.key)
      {
         set { steps.key = color }
      }
   }

   override func view() -> Node
   {
      let sizes = SpriteEdits.SIZES
      let sprite = new.map { new in
         [Node.text("Sprite key", new.key) { [weak self] key in self?.set { self?.new?.key = key.trimmed } },
          .choice("Size", sizes.map(ImageImportForm.name), ImageImportForm.name(new.size)) { [weak self] name in
             self?.set { self?.new?.size = sizes.first { ImageImportForm.name($0) == name } ?? new.size }
          }]
      } ?? []

      let color = steps.key.manifest_text
      let milliseconds = DisplayClock.milliseconds(duration)
      return .column(sprite + [
         .choice("Other sizes", ImageImport.Fit.allCases.map(\.title), steps.fit.title) { [weak self] title in
            self?.set { self?.steps.fit = ImageImport.Fit.allCases.first { $0.title == title } ?? .center }
         },
         .choice("Transparency", ImageImport.Transparency.allCases.map(\.title), steps.transparency.title)
         { [weak self] title in
            self?.set
            {
               self?.steps.transparency = ImageImport.Transparency.allCases.first { $0.title == title } ?? .alpha
            }
         },
         .button(color) { [weak self] in self?.pick_color() }
            .with(key: "transparent color", tip: "The color made transparent", enabled: steps.transparency == .color)] +
         (has_duration ? [.row(
            .number("Each frame shows for", duration, 1...SpriteEdits.MAX_DURATION) { [weak self] frames in
               self?.set { self?.duration = frames }
            },
            .label("frames = \(milliseconds) ms", .muted))] : []))
   }
}
