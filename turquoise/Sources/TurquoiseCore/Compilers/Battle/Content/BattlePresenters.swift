import Foundation

/// Who shows a party on the battle's screen (the engine's tools/battlec/presenters.py).
public enum BattlePresenters
{
   public static let MAX_PRESENTERS = 2
   public static let MOTIONS = ["none", "slide", "fade", "sequence", "stay"]
   public static let EDGES = ["side", "left", "right", "top", "bottom"]
   public static let EXIT_WHEN = ["send_out", "after_intro"]
   public static let DEFAULT_MOTION_FRAMES = 24

   /// The texts, in the engine's order.
   public static let PRESENTER_TEXTS = ["intro", "defeat", "victory"]
   public static let PRESENTER_TEXT_ARGS: Set = ["party"]

   private static let FLAGS = (exit_after_intro: 1, stays: 2, returns: 4)
   private static let STILL_MOTIONS: Set = ["none", "stay"]
   private static let SPRITE_PREFIX = "sprite:"

   /// The sprites a presenter's sequence may use.
   private static let SEQUENCE_SLOTS = [14, 15]

   private static let SPRITE_SLOT_OPERATIONS: [SequenceFormat.Operation] =
      [.spr_load, .spr_show, .spr_pos, .spr_move, .spr_anim, .spr_obj_window, .spr_affine, .spr_blend]
   private static let SEQUENCE_OPERATIONS: [SequenceFormat.Operation] =
      [.end, .wait, .wait_for, .blend, .blend_ramp, .song, .song_fade, .sfx, .jump, .repeats, .next, .goto] +
      SPRITE_SLOT_OPERATIONS
   private static let STAGE_RESET_VISUALS = 1

   private static let KEYS = Set(["name", "sprite", "at", "enter", "exit", "returns"] + PRESENTER_TEXTS)
   private static let ENTER_KEYS: Set = ["style", "frames", "from", "sequence"]
   private static let EXIT_KEYS: Set = ["style", "frames", "from", "when", "sequence"]

   /// How a presenter comes or goes.
   public struct Motion
   {
      public let style: Int
      public let frames: Int
      public let from: Int
      public let when: Int

      /// The compiled sequence of the sequence style.
      public let sequence: SequenceCompiler?
   }

   /// A presenter.
   public struct Presenter
   {
      public let name: String

      /// The key of its sprite; 0 is none.
      public let sprite: Int
      public let dx: Int
      public let dy: Int
      public let enter: Motion
      public let exit: Motion
      public let flags: Int
      public let texts: [String: [Int]]
   }

   /// What the presenters' checks read.
   struct Context
   {
      /// Where paths start.
      let folder: String

      let page: CodePage
      let texts: BattleTexts
   }

   private static func name(of operation: Int) -> String
   {
      return SequenceFormat.Operation(rawValue: operation).map { $0 == .repeats ? "repeat" : "\($0)" } ?? ""
   }

   private static func option(_ given: JsonObject, _ key: String, _ options: [String], _ where_: String) throws -> Int
   {
      guard let index = given.get(key, missing: .string(options[0])).text.flatMap(options.firstIndex) else
      {
         throw ManifestError("\(where_).\(key): one of \(BattleChecks.listed(options))")
      }

      return index
   }

   private static func motion(_ value: Json, is_exit: Bool, _ context: Context, _ where_: String) throws -> Motion
   {
      let given = try BattleChecks.keys(value.is_null ? .object(JsonObject()) : value, is_exit ? EXIT_KEYS : ENTER_KEYS,
                                        where_)
      let styles = is_exit ? MOTIONS : MOTIONS.filter { $0 != "stay" }
      let style = styles[try option(given, "style", styles, where_)]
      let is_still = STILL_MOTIONS.contains(style)
      let frames = try BattleChecks.integer(given.get("frames", missing: .int(is_still ? 0 : DEFAULT_MOTION_FRAMES)),
                                            is_still ? 0 : 1, is_still ? 0 : BattleChecks.U8_MAX, "\(where_).frames")
      let from = try option(given, "from", EDGES, where_)
      let when = try option(given, "when", EXIT_WHEN, where_)

      guard (style == "sequence") == given.has("sequence") else
      {
         throw ManifestError("\(where_): the sequence style needs a sequence (and only it takes one)")
      }

      let sequence = given.has("sequence") ? try self.sequence(given["sequence"], context, where_) : nil
      return Motion(style: MOTIONS.firstIndex(of: style)!, frames: frames, from: from, when: when, sequence: sequence)
   }

   /// Compiles a presenter's sequence and checks that it only moves its own sprites.
   private static func sequence(_ value: Json, _ context: Context, _ where_: String) throws -> SequenceCompiler
   {
      guard let relative = value.text, !relative.isEmpty else
      {
         throw ManifestError("\(where_).sequence: a path")
      }

      let path = Files.full_path(Files.join(context.folder, relative))
      let name = Files.name(of: path)

      guard Files.exists(path), let content = try? Files.read(path) else
      {
         throw ManifestError("\(where_): cannot read \(path): No such file or directory")
      }

      let manifest: Json

      do
      {
         manifest = try JsonText.parse(String(decoding: content, as: UTF8.self))
      }
      catch
      {
         throw ManifestError("\(where_): \(name): invalid JSON (\(words(for: error)))")
      }

      let made: SequenceCompiler

      do
      {
         made = try SequenceCompiler(manifest, page: context.page)
      }
      catch
      {
         throw ManifestError("\(where_): \(name) does not compile: \(words(for: error))")
      }

      try check(made, "\(where_): \(name)")
      return made
   }

   private static func check(_ sequence: SequenceCompiler, _ where_: String) throws
   {
      for command in sequence.commands
      {
         let shown = name(of: command.operation)

         guard SEQUENCE_OPERATIONS.contains(where: { $0.rawValue == command.operation }) else
         {
            let allowed = SEQUENCE_OPERATIONS.map { name(of: $0.rawValue) }.sorted()
            throw ManifestError("\(where_): \(shown) is not allowed in a presenter sequence (allowed: " +
                                "\(BattleChecks.listed(allowed)))")
         }

         guard !SPRITE_SLOT_OPERATIONS.contains(where: { $0.rawValue == command.operation }) ||
               SEQUENCE_SLOTS.contains(command.a) else
         {
            throw ManifestError("\(where_): sprite slot \(command.a): presenter sequences use slots " +
                                SEQUENCE_SLOTS.map(String.init).joined(separator: " and "))
         }
      }

      guard sequence.stages.allSatisfy({ $0.flags & STAGE_RESET_VISUALS == 0 }) else
      {
         throw ManifestError("\(where_): a presenter sequence may not reset the visuals")
      }
   }

   private static func presenter(_ value: Json, _ context: Context, _ where_: String) throws -> Presenter
   {
      let entry = try BattleChecks.keys(value, KEYS, where_)
      let sprite = entry["sprite"]

      guard sprite.is_null || sprite.text?.hasPrefix(SPRITE_PREFIX) ?? false else
      {
         throw ManifestError("\(where_).sprite: a sprite asset key (\"sprite:NAME\")")
      }

      guard let at = entry.get("at", missing: [0, 0]).array, at.count == BattleChecks.PAIR else
      {
         throw ManifestError("\(where_).at: [dx, dy]")
      }

      let place = try at.items.map {
         try BattleChecks.integer($0, BattleChecks.I8_MIN, BattleChecks.I8_MAX, "\(where_).at")
      }

      let enter = try motion(entry["enter"], is_exit: false, context, "\(where_).enter")
      let exit = try motion(entry["exit"], is_exit: true, context, "\(where_).exit")
      let returns = try BattleChecks.flag(entry, "returns", false, where_)
      let flags = (EXIT_WHEN[exit.when] == "after_intro" ? FLAGS.exit_after_intro : 0) |
                  (MOTIONS[exit.style] == "stay" ? FLAGS.stays : 0) | (returns ? FLAGS.returns : 0)

      let texts = try PRESENTER_TEXTS.filter(entry.has).map {
         ($0, try context.texts.term_text(entry[$0], "\(where_).\($0)", PRESENTER_TEXT_ARGS))
      }

      return Presenter(name: entry.text("name") ?? "",
                       sprite: sprite.is_null ? 0 : try SequenceValue.asset(sprite, "\(where_).sprite"),
                       dx: place[0], dy: place[1], enter: enter, exit: exit, flags: flags,
                       texts: Dictionary(uniqueKeysWithValues: texts))
   }

   /// Reads the presenters.
   static func presenters(_ entries: [Json], _ context: Context, _ where_: String) throws -> [Presenter]
   {
      return try entries.enumerated().map { index, value in
         let name = value.object.map { $0["name"].words } ?? ""
         return try presenter(value, context, "\(where_): presenters[\(index)] (\(name))")
      }
   }
}
