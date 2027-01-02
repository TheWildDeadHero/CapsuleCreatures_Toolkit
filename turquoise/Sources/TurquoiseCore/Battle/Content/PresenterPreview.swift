/// Shows how a party's presenters appear, speak and move, as the engine's battle screen does it.
public enum PresenterPreview
{
   /// The side whose presenters show without a wish: the player's foes.
   public static let FOE_SIDE = 1

   /// What `track` plays: an entrance, an exit, or a return, which is the entrance again.
   public static let CUES = ["enter", "exit", "return"]

   /// The styles that do not move and have no frames, edge or sequence.
   public static let STILL_MOTIONS = ["none", "stay"]

   /// The size of the screen the presenters stand on.
   public static let SCREEN = (width: 240, height: 160)

   /// The blend weight of a fully shown sprite; 0 is hidden.
   public static let OPAQUE = 16

   private static let HALF = 2

   /// One frame of a presenter's sprite.
   public struct Frame: Equatable
   {
      public let frame: Int
      public let x: Int
      public let y: Int

      /// How much of it shows, 0 to 16.
      public let weight: Int
   }

   /// How a presenter enters or leaves, in words.
   private static func motion_text(_ motion: JsonObject?, is_exit: Bool) -> String
   {
      let style = motion?.text("style") ?? BattlePresenters.MOTIONS[0]
      let frames = motion?.get("frames", missing: .int(BattlePresenters.DEFAULT_MOTION_FRAMES)).words ??
         "\(BattlePresenters.DEFAULT_MOTION_FRAMES)"

      switch style
      {
         case "none":
            return "at once"

         case "stay":
            return style

         case "sequence":
            return "sequence \(motion?["sequence"].words ?? "None"), \(frames) frames"

         case "slide":
            let first = BattlePresenters.EDGES[0]
            let edge = motion?.get("from", missing: .string(first)).words ?? first
            return "slide \(is_exit ? "to" : "from") \(edge), \(frames) frames"

         default:
            return "\(style), \(frames) frames"
      }
   }

   /// Where a side's presenters stand in a format: its "stands", or the side's first position.
   public static func stand(_ project: BattleProject, format: String? = nil,
                            side: Int = FOE_SIDE) throws -> (x: Int, y: Int)
   {
      guard let first = project.rows("formats").first else
      {
         throw DocumentError("there is no format")
      }

      let chosen = try format.map { try BattleEntries.entry(project, "formats", $0) } ?? first
      let sides = chosen.array("sides")?.arrays ?? []

      guard sides.indices.contains(side) else
      {
         throw DocumentError("format \(chosen["name"].words) has no side \(side)")
      }

      let stands = chosen.array("stands")?.arrays ?? []
      let layout = chosen.array("layout")?.arrays ?? []
      let position = sides[side].integers.first ?? 0
      let place = stands.indices.contains(side) ? stands[side].integers
                                                : layout.indices.contains(position) ? layout[position].integers : []

      guard place.count == BattleChecks.PAIR else
      {
         throw DocumentError("format \(chosen["name"].words) has no place for side \(side)")
      }

      return (place[0], place[1])
   }

   /// A presenter's text as the game shows it, with the party's name and the game's words.
   public static func text(_ project: BattleProject, _ text: String, party: String) throws -> String
   {
      do
      {
         let words = try CodePage.written_out(text, "text", BattleWords.markup(project))
         return words.replacingOccurrences(of: "{party}", with: party)
      }
      catch let error as ManifestError
      {
         throw DocumentError(error.message)
      }
   }

   /// What a party's intro shows, step by step: its presenters enter, each with an intro speaks (or the message of a
   /// challenge shows), and they leave.
   public static func intro(_ project: BattleProject, party: String, format: String? = nil,
                            side: Int = FOE_SIDE) throws -> [String]
   {
      let entry = try BattleEntries.entry(project, "parties", party)
      let (x, y) = try stand(project, format: format, side: side)
      let shown = try entry.texts("presenters").map { try BattleEntries.entry(project, "presenters", $0) }
      var lines = ["\(party) (side \(side), presenters stand at \(x), \(y))"]

      for presenter in shown
      {
         let at = presenter.array("at")?.integers ?? [0, 0]
         let sprite = presenter.text("sprite").flatMap { $0.isEmpty ? nil : $0 } ?? "no sprite: text only"
         lines.append("  \(presenter["name"].words) enters " +
                      "(\(motion_text(presenter.child("enter"), is_exit: false))) at \(x + at[0]), \(y + at[1]) " +
                "[\(sprite)]")
      }

      let spoken = try shown.filter { $0["intro"].is_truthy }.map { presenter in
         "  \(presenter["name"].words): \(try text(project, presenter["intro"].words, party: party))"
      }
      let challenge = project.section("messages")?.text("party_challenge") ?? ""
      lines += try spoken.isEmpty && !challenge.isEmpty ? ["  \(text(project, challenge, party: party))"] : spoken
      var later: [String] = []

      for presenter in shown
      {
         let exit = presenter.child("exit")
         let name = presenter["name"].words
         let how = motion_text(exit, is_exit: true)

         if exit?.text("style") == "stay"
         {
            later.append("  \(name) stays")
         }
         else if exit?.text("when") == "after_intro"
         {
            lines.append("  \(name) leaves after the intro (\(how))")
         }
         else
         {
            later.append("  \(name) leaves before the first send-out (\(how))")
         }
      }

      return lines + later
   }

   /// How a presenter's sprite moves for one cue, frame by frame. Frame 0 is the state right after the cue.
   /// - Parameter size: the sprite's size on the screen.
   public static func track(_ compiled: CompiledBattle, _ presenter: String, format: String? = nil,
                            side: Int = FOE_SIDE, cue: String = CUES[0],
                            size: (width: Int, height: Int) = (0, 0)) throws -> [Frame]
   {
      guard CUES.contains(cue) else
      {
         throw DocumentError("cue: one of \(BattleChecks.listed(CUES))")
      }

      guard let shown = compiled.presenters.first(where: { $0.name == presenter }) else
      {
         throw DocumentError("no presenter \(JsonText.repr(presenter))")
      }

      let number = format.map { compiled.names["formats"].firstIndex(of: $0) } ?? 0

      guard let number else
      {
         throw DocumentError("no format \(JsonText.repr(format ?? ""))")
      }

      let place = compiled.formats[number]

      guard (0..<place.sides).contains(side) else
      {
         throw DocumentError("the format has sides 0 to \(place.sides - 1)")
      }

      let has_sprite = shown.sprite != 0
      let (width, height) = has_sprite ? size : (0, 0)
      let x = place.stand_x[side] + shown.dx - width / HALF
      let y = place.stand_y[side] + shown.dy - height / HALF
      let is_leaving = cue == CUES[1]
      let motion = is_leaving ? shown.exit : shown.enter
      let style = BattlePresenters.MOTIONS[motion.style]
      let end = { Frame(frame: $0, x: x, y: y, weight: is_leaving || !has_sprite ? 0 : OPAQUE) }

      guard has_sprite, !STILL_MOTIONS.contains(style), motion.frames != 0 else
      {
         // At once: shown or gone; one that stays is still there.
         let stays = has_sprite && (!is_leaving || style == "stay")
         return [Frame(frame: 0, x: x, y: y, weight: stays ? OPAQUE : 0)]
      }

      if style == "sequence"
      {
         return [Frame(frame: 0, x: x, y: y, weight: 0), end(1)]
      }

      let frames = 0..<motion.frames

      if style == "fade"
      {
         return frames.map { frame in
            let weight = OPAQUE * frame / motion.frames
            return Frame(frame: frame, x: x, y: y, weight: is_leaving ? OPAQUE - weight : weight)
         } + [end(motion.frames)]
      }

      let edge = BattlePresenters.EDGES[motion.from]
      let near = x + width / HALF < SCREEN.width / HALF ? "left" : "right"
      let outside: (x: Int, y: Int)

      switch edge == "side" ? near : edge
      {
         case "left":
            outside = (-width, y)

         case "right":
            outside = (SCREEN.width, y)

         case "top":
            outside = (x, -height)

         default:
            outside = (x, SCREEN.height)
      }

      let standing: (x: Int, y: Int) = (x, y)
      let from = is_leaving ? standing : outside
      let to = is_leaving ? outside : standing
      let between = { (first: Int, last: Int, frame: Int) in first + (last - first) * frame / motion.frames }

      return frames.map { frame in
         Frame(frame: frame, x: between(from.x, to.x, frame), y: between(from.y, to.y, frame), weight: OPAQUE)
      } + [end(motion.frames)]
   }

   // -- sprites ------------------------------------------------------------------------------------------------------

   /// The sizes of the console's sprites, the smallest first.
   private static let SPRITE_SIZES = [(8, 8), (8, 16), (16, 8), (8, 32), (16, 16), (32, 8), (16, 32), (32, 16),
                                      (32, 32), (32, 64), (64, 32), (64, 64)]

   /// The sprites of the game the battle data belongs to, with the size each is drawn at.
   public static func sprite_sizes(_ project: BattleProject) -> OrderedMap<String, (width: Int, height: Int)>
   {
      var sizes: OrderedMap<String, (width: Int, height: Int)> = OrderedMap()

      guard let manifest = ProjectManifest.find(for: project.battle.path), let data = try? JsonText.load(manifest),
            let path = try? ProjectManifest.files(data, at: manifest)["assets"],
            let assets = try? JsonText.load(path) else
      {
         return sizes
      }

      for asset in assets.objects("assets") where asset.text("kind") == "sprite"
      {
         if let key = asset.text("key"), let width = asset.integer("width"), let height = asset.integer("height")
         {
            sizes[key] = SPRITE_SIZES.first { $0.0 >= width && $0.1 >= height } ?? SPRITE_SIZES[SPRITE_SIZES.count - 1]
         }
      }

      return sizes
   }
}
