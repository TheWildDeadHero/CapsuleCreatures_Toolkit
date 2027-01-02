/// A command of a sequence as the engine runs it.
public struct SequenceCommand: Equatable
{
   public let operation: Int
   public var a = 0
   public var b = 0
   public var c = 0

   init(_ operation: SequenceFormat.Operation, _ a: Int = 0, _ b: Int = 0, _ c: Int = 0)
   {
      self.operation = operation.rawValue
      (self.a, self.b, self.c) = (a, b, c)
   }

   fileprivate func has(_ wanted: SequenceFormat.Operation) -> Bool { operation == wanted.rawValue }

   /// Whether it makes its track wait.
   fileprivate var waits: Bool { has(.wait_for) || has(.wait) && b > 0 }
}

/// Keys that lead to another stage.
public struct SequenceCombo: Equatable
{
   public let held: Int
   public let pressed: Int
   public let target: Int
   public let condition: Int

   /// Whether it fires whenever a later one would, so the later one never does.
   func shadows(_ later: SequenceCombo) -> Bool
   {
      guard condition == 0, held & ~later.held == 0 else
      {
         return false
      }

      return pressed == 0 || (later.pressed != 0 && later.pressed & ~pressed == 0)
   }
}

/// A stage: tracks that run together until one of its exits is taken.
public struct SequenceStage: Equatable
{
   public let first_track: Int
   public let track_count: Int
   public let flags: Int
   public let skip: Int
   public let timeout: Int

   /// Where it goes when it is done, skipped, timed out, and when its song ends.
   public let targets: [Int]
   public let first_combo: Int
   public let combo_count: Int
   public let fast_keys: Int
   public let fast_speed: Int
   public let fast_condition: Int
}

/// Compiles a sequence manifest: cutscenes, title screens and location previews (the engine's
/// tools/sequence_compiler.py).
public struct SequenceCompiler
{
   /// What the console's build allows a sequence.
   public struct Limits
   {
      public var tracks = 8
      public var sprites = 16
      public var affine_sprites = 4

      public init() {}
   }

   /// The commands of every track, one track after another.
   public private(set) var commands: [SequenceCommand] = []

   /// Each track's first command.
   public private(set) var tracks: [Int] = []
   public private(set) var stages: [SequenceStage] = []
   public private(set) var combos: [SequenceCombo] = []

   /// The first stage's index.
   public private(set) var start = 0

   /// What looks wrong but still compiles.
   public private(set) var warnings: [String] = []

   private let limits: Limits
   private let page: CodePage?
   private let sources: [JsonObject]
   private let macros: JsonObject
   private let exits: [Json]
   private let conditions: [Json]
   private let lists: [Json]
   private var referenced: Set<Int> = []
   private var expansions = 0

   /// Compiles a manifest.
   /// - Parameter page: the game's code page, whose font has to fit where texts go; nil when it is not known.
   public init(_ manifest: Json, page: CodePage?, limits: Limits = Limits()) throws
   {
      guard let fields = Manifests.strip(manifest).object else
      {
         throw ManifestError("expected an object")
      }

      let unknown = fields.keys.filter { !SequenceFormat.TOP_KEYS.contains($0) }

      guard unknown.isEmpty else
      {
         throw ManifestError("unknown top-level keys \(SequenceValue.listed(unknown))")
      }

      guard fields.text("schema") == SequenceFormat.SCHEMA else
      {
         throw ManifestError("schema must be '\(SequenceFormat.SCHEMA)'")
      }

      let names = { (key: String, most: Int) throws -> [Json] in
         let listed = fields.get(key, missing: []).array?.items ?? []
         let is_distinct = listed.enumerated().allSatisfy { i, name in !listed[..<i].contains(name) }

         guard listed.count <= most, is_distinct else
         {
            throw ManifestError("\(key): at most \(most) unique names")
         }

         return listed
      }

      self.limits = limits
      self.page = page
      exits = try names("exits", SequenceFormat.MAX_EXITS)
      conditions = try names("conditions", SequenceFormat.MAX_CONDITIONS)
      lists = try names("lists", SequenceFormat.MAX_LISTS)
      macros = fields.child("macros") ?? JsonObject()

      for (name, value) in macros.entries
      {
         guard let macro = value.object, macro.array("body") != nil,
               macro.keys.allSatisfy(SequenceFormat.MACRO_KEYS.contains) else
         {
            throw ManifestError("macro \(JsonText.repr(name)): needs 'body' (list) and optional 'params'")
         }
      }

      let given = fields.get("stages", missing: []).array
      sources = given?.objects ?? []

      guard let given, (1...SequenceFormat.MAX_STAGES).contains(given.count), sources.count == given.count else
      {
         throw ManifestError("stages: 1..\(SequenceFormat.MAX_STAGES) required")
      }

      for (i, stage) in sources.enumerated() where sources[..<i].contains(where: { $0["name"] == stage["name"] })
      {
         throw ManifestError("stage \(JsonText.repr(stage["name"])) defined twice")
      }

      let first = fields.get("start", missing: sources[0]["name"])

      guard let index = stage_index(first) else
      {
         throw ManifestError("start: unknown stage \(JsonText.repr(first))")
      }

      start = index
      referenced = [index]

      for stage in sources
      {
         try compile_stage(stage)
      }

      for (i, stage) in sources.enumerated() where !referenced.contains(i)
      {
         warnings.append("stage \(JsonText.repr(stage["name"])) is unreachable")
      }

      guard commands.count <= SequenceFormat.MAX_COMMANDS else
      {
         throw ManifestError("too many commands")
      }
   }

   // -- names --------------------------------------------------------------------------------------------------------

   private func stage_index(_ name: Json) -> Int? { sources.firstIndex { $0["name"] == name } }

   private mutating func target(_ value: Json, _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return SequenceFormat.NO_TARGET
      }

      guard let text = value.text, let mark = text.firstIndex(of: ":") else
      {
         throw ManifestError("\(where_): target must be 'stage:<name>' or 'exit:<name>'")
      }

      let (kind, name) = (String(text[..<mark]), Json.string(String(text[text.index(after: mark)...])))

      switch kind
      {
         case "stage":
            guard let index = stage_index(name) else
            {
               throw ManifestError("\(where_): unknown stage \(JsonText.repr(name))")
            }

            referenced.insert(index)
            return index

         case "exit":
            guard let index = exits.firstIndex(of: name) else
            {
               throw ManifestError("\(where_): unknown exit \(JsonText.repr(name)) (declare it in 'exits')")
            }

            return SequenceFormat.EXIT_FLAG | index

         default:
            throw ManifestError("\(where_): bad target kind \(JsonText.repr(kind))")
      }
   }

   private static func number(of name: Json, in table: [Json], _ kind: String, _ where_: String) throws -> Int
   {
      guard let index = table.firstIndex(of: name) else
      {
         throw ManifestError("\(where_): unknown \(kind) \(JsonText.repr(name)) (declare it in '\(kind)s')")
      }

      return index + 1
   }

   private func condition(_ name: Json, _ where_: String) throws -> Int
   {
      return try SequenceCompiler.number(of: name, in: conditions, "condition", where_)
   }

   // -- macros -------------------------------------------------------------------------------------------------------

   /// Replaces "$name" texts with a macro call's values.
   private static func filled(_ value: Json, _ values: JsonObject) throws -> Json
   {
      switch value
      {
         case .string(let text) where text.hasPrefix("$") && text != SequenceFormat.ITEM:
            let name = String(text.dropFirst())

            guard values.has(name) else
            {
               throw ManifestError("macro parameter \(text) not supplied")
            }

            return values[name]

         case .object(let fields):
            return .object(JsonObject(try fields.entries.map { ($0, try filled($1, values)) }))

         case .array(let listed):
            return .array(JsonArray(try listed.items.map { try filled($0, values) }))

         default:
            return value
      }
   }

   /// A track with its macros written out. Labels inside a macro belong to that one use of it.
   private mutating func expanded(_ track: [Json], _ where_: String, depth: Int = 0) throws -> [Json]
   {
      guard depth <= SequenceFormat.MAX_MACRO_DEPTH else
      {
         throw ManifestError("\(where_): macros nested more than \(SequenceFormat.MAX_MACRO_DEPTH) deep (recursive?)")
      }

      var commands: [Json] = []

      for (n, value) in track.enumerated()
      {
         guard let call = value.object, call.text("op") == "use" else
         {
            commands.append(value)
            continue
         }

         let place = "\(where_) cmd \(n)"

         guard let name = call.text("macro"), let macro = macros.child(name), let body = macro.array("body") else
         {
            throw ManifestError("\(place): unknown macro \(JsonText.repr(call["macro"]))")
         }

         let values = call.shallow_copy()
         values.remove("op")
         values.remove("macro")
         let parameters = macro.array("params") ?? JsonArray()

         // Names only: a parameter that is a number fits no call.
         let are_names = parameters.texts.count == parameters.count

         guard are_names, Set(values.keys) == Set(parameters.texts) else
         {
            let known = are_names ? SequenceValue.listed(Set(parameters.texts)) : JsonText.repr(.array(parameters))
            throw ManifestError("\(place): macro \(JsonText.repr(name)) takes \(known), " +
                                "got \(SequenceValue.listed(values.keys))")
         }

         expansions += 1
         let tag = "#\(expansions)"
         let labels = body.objects.filter { $0.text("op") == "label" }.map { $0["name"] }
         let filled = try body.items.map { try SequenceCompiler.filled($0, values) }

         for command in filled.compactMap(\.object)
         {
            switch command.text("op")
            {
               case "label":
                  command["name"] = .string(SequenceValue.shown(command["name"]) + tag)

               case "jump", "if":
                  if labels.contains(command["to"])
                  {
                     command["to"] = .string(SequenceValue.shown(command["to"]) + tag)
                  }

               default:
                  break
            }
         }

         commands += try expanded(filled, "\(where_) > macro \(name)", depth: depth + 1)
      }

      return commands
   }

   // -- tracks -------------------------------------------------------------------------------------------------------

   private mutating func compile_track(_ value: Json, _ where_: String) throws -> [SequenceCommand]
   {
      guard let given = value.array else
      {
         throw ManifestError("\(where_): expected a list of commands")
      }

      var labels: [(name: Json, at: Int)] = []
      var jumps: [(at: Int, label: Json, place: String)] = []
      var loops: [(at: Int, name: String)] = []
      var output: [SequenceCommand] = []

      for (n, value) in try expanded(given.items, where_).enumerated()
      {
         let place = "\(where_) cmd \(n)"

         guard let command = value.object, command.has("op") else
         {
            throw ManifestError("\(place): command must be an object with 'op'")
         }

         guard let name = command.text("op"), let keys = SequenceFormat.COMMAND_KEYS[name] else
         {
            throw ManifestError("\(place): unknown op \(JsonText.repr(command["op"]))")
         }

         let unknown = command.keys.filter { $0 != "op" && !keys.contains($0) }

         guard unknown.isEmpty else
         {
            throw ManifestError("\(place): unknown keys \(SequenceValue.listed(unknown)) for \(name)")
         }

         switch name
         {
            case "label":
               guard !labels.contains(where: { $0.name == command["name"] }) else
               {
                  throw ManifestError("\(place): label \(JsonText.repr(command["name"])) defined twice")
               }

               labels.append((command["name"], output.count))
               continue

            case "repeat", "for_each":
               guard loops.count < SequenceFormat.MAX_LOOP_DEPTH else
               {
                  throw ManifestError("\(place): loops nested deeper than \(SequenceFormat.MAX_LOOP_DEPTH)")
               }

               loops.append((output.count, name))

            case "next":
               guard let loop = loops.popLast() else
               {
                  throw ManifestError("\(place): next without repeat/for_each")
               }

               guard output[(loop.at + 1)...].contains(where: \.waits) else
               {
                  throw ManifestError("\(place): \(loop.name) body has no wait (would run in zero time)")
               }

               // The loop's start knows where to go on after it.
               output[loop.at].c = output.count + 1
               output.append(SequenceCommand(.next))
               continue

            case "jump", "if":
               jumps.append((output.count, command["to"], place))

            default:
               break
         }

         guard command.text("asset") != SequenceFormat.ITEM || loops.contains(where: { $0.name == "for_each" }) else
         {
            throw ManifestError("\(place): $item used outside for_each")
         }

         output += try encoded(name, command, place)
      }

      if let loop = loops.last
      {
         throw ManifestError("\(where_): \(loop.name) without next")
      }

      if output.last.map({ $0.has(.end) || $0.has(.jump) || $0.has(.goto) }) != true
      {
         output.append(SequenceCommand(.end))
      }

      for (at, label, place) in jumps
      {
         guard let target = labels.first(where: { $0.name == label })?.at else
         {
            throw ManifestError("\(place): unknown label \(JsonText.repr(label))")
         }

         output[at].b = target

         // A jump back needs a wait on its way, or the track would never pause.
         guard target > at || output[target..<at].contains(where: \.waits) else
         {
            throw ManifestError("\(place): loop back to \(JsonText.repr(label)) has no wait (would spin forever)")
         }
      }

      return output
   }

   private func sprite_slot(_ value: Json, _ where_: String, is_affine: Bool = false) throws -> Int
   {
      let slot = try SequenceValue.unsigned(value, SequenceFormat.BYTE_BITS, where_, "slot")
      let limit = is_affine ? limits.affine_sprites : limits.sprites

      guard slot < limit else
      {
         throw ManifestError("\(where_): sprite slot \(slot) >= \(limit)" +
                             (is_affine ? " (affine ramps use the first slots)" : ""))
      }

      return slot
   }

   /// Four bytes in one number, the first lowest.
   private static func rectangle(_ command: JsonObject, _ keys: [String], _ where_: String) throws -> Int
   {
      return try keys.enumerated().reduce(0) { packed, key in
         packed | (try SequenceValue.unsigned(command[key.element], SequenceFormat.BYTE_BITS, where_, key.element)) <<
                  (SequenceFormat.BYTE_BITS * key.offset)
      }
   }

   /// A choice's place in a list.
   private static func place(of value: Json, in list: [String], _ message: String) throws -> Int
   {
      guard let index = value.text.flatMap(list.firstIndex) else
      {
         throw ManifestError(message)
      }

      return index
   }

   /// A manifest's command as the engine's.
   private mutating func encoded(_ name: String, _ command: JsonObject, _ where_: String) throws -> [SequenceCommand]
   {
      let word = { (key: String, missing: Json) throws -> Int in
         try SequenceValue.unsigned(command.get(key, missing: missing), SequenceFormat.WORD_BITS, where_, key)
      }
      let byte = { (key: String, missing: Json) throws -> Int in
         try SequenceValue.unsigned(command.get(key, missing: missing), SequenceFormat.BYTE_BITS, where_, key)
      }
      let signed = { key in try SequenceValue.signed(command.get(key, missing: 0), where_) }
      let fixed = { key in try SequenceValue.fixed(command.get(key, missing: 0), where_) }
      let asset = { try SequenceValue.asset(command["asset"], where_) }
      let background = { try SequenceValue.unsigned(command["bg"], SequenceFormat.BG_BITS, where_, "bg") }
      let is_on = { key in command.get(key, missing: true).is_truthy }

      switch name
      {
         case "end":
            return [SequenceCommand(.end)]

         case "wait":
            return [SequenceCommand(.wait, 0, try word("frames", .null))]

         case "wait_for":
            return [try wait_for(command, where_)]

         case "fade":
            let (direction, color) = (command.text("dir"), command.get("color", missing: "black").text)

            guard let direction, ["in", "out"].contains(direction), let color, ["black", "white"].contains(color) else
            {
               throw ManifestError("\(where_): fade needs dir in|out and color black|white")
            }

            let flags = (direction == "in" ? SequenceFormat.FADE_IN : 0) |
                        (color == "white" ? SequenceFormat.FADE_WHITE : 0)
            return [SequenceCommand(.fade, flags, try word("frames", 0))]

         case "video_mode":
            guard command["mode"].text == nil, let mode = try? SequenceValue.number(command["mode"], where_),
                  let mode = Int(exactly: mode), SequenceFormat.VIDEO_MODES.contains(mode) else
            {
               throw ManifestError("\(where_): video mode must be 0, 1 or 2 (C-01d)")
            }

            return [SequenceCommand(.video_mode, mode)]

         case "bg_load":
            return [SequenceCommand(.bg_load, try background(), 0, try asset())]

         case "bg_show", "bg_hide":
            return [SequenceCommand(.bg_show, try background(), name == "bg_show" ? 1 : 0)]

         case "bg_pos":
            return [SequenceCommand(.bg_pos, try background(), try signed("x"), try signed("y"))]

         case "bg_scroll":
            return [SequenceCommand(.bg_scroll, try background(), try fixed("vx"), try fixed("vy"))]

         case "blend":
            let modes = SequenceFormat.BLEND_MODES
            let mode = try SequenceCompiler.place(of: command["mode"], in: modes,
                                                  "\(where_): blend mode must be one of \(JsonText.repr(.strings(modes)))")
            let weights = try SequenceCompiler.weights(command, missing: 0, where_)
            let layers = try SequenceValue.layers(command["src_layers"], where_) |
                         (try SequenceValue.layers(command["tgt_layers"], where_)) << SequenceFormat.BYTE_BITS
            return [SequenceCommand(.blend, mode, weights, layers)]

         case "blend_ramp":
            return [SequenceCommand(.blend_ramp, 0, try SequenceCompiler.weights(command, missing: .null, where_),
                                    try word("frames", .null))]

         case let name where name.hasPrefix("spr_"):
            return [try sprite(name, command, where_)]

         case "emitter", "pal_anim", "scanline":
            let operation: SequenceFormat.Operation = name == "emitter" ? .emitter
                                                                        : name == "pal_anim" ? .pal_anim : .scanline

            guard !is_on("on") || command.has("asset") else
            {
               throw ManifestError("\(where_): \(name) start needs an asset")
            }

            let first = try name == "scanline" ? background() : byte("slot", .null)
            return [SequenceCommand(operation, first, is_on("on") ? 1 : 0, is_on("on") ? try asset() : 0)]

         case "pal_fade":
            let amount = try SequenceValue.unsigned(command["amount"], SequenceFormat.WEIGHT_BITS, where_, "amount")

            guard amount <= SequenceFormat.MAX_WEIGHT else
            {
               throw ManifestError("\(where_): amount is 0..\(SequenceFormat.MAX_WEIGHT) (0 = original colors)")
            }

            let color = try SequenceValue.color(command.get("color", missing: "#000000"), where_)
            return [SequenceCommand(.pal_fade_color, 0, color),
                    SequenceCommand(.pal_fade, amount, try word("frames", 0),
                                    try SequenceValue.palettes(command["palettes"], where_))]

         case "window", "window_move":
            let window = try SequenceValue.unsigned(command["win"], 1, where_, "win")
            let value = try name == "window" ? word("flags", 0) : word("frames", .null)
            let area = try SequenceCompiler.rectangle(command, ["x0", "y0", "x1", "y1"], where_)
            return [SequenceCommand(name == "window" ? .window : .window_move, window, value, area)]

         case "text_box":
            guard is_on("open") else
            {
               return [SequenceCommand(.text_box)]
            }

            return [SequenceCommand(.text_box, 1, 0,
                                    try SequenceCompiler.rectangle(command, ["x", "y", "w", "h"], where_))]

         case "text_style":
            return [SequenceCommand(.text_style, try byte("style", .null))]

         case "text":
            let style = try text_style(command, where_)
            let position = try byte("x", 0) | (try byte("y", 0)) << SequenceFormat.BYTE_BITS
            return [SequenceCommand(.text, style, position, try asset())]

         case "text_clear":
            let targets = SequenceFormat.TEXT_TARGETS
            let target = try SequenceCompiler.place(of: command.get("target", missing: "box"), in: targets,
                                                    "\(where_): text target must be one of " +
                                                    JsonText.repr(.strings(targets)))
            return [SequenceCommand(.text_clear, target,
                                    try byte("row", 0) | (try byte("rows", 0)) << SequenceFormat.BYTE_BITS)]

         case "map_show":
            return [SequenceCommand(.map_show, 0, 0, try asset())]

         case "map_hide":
            return [SequenceCommand(.map_show)]

         case "map_camera":
            return [SequenceCommand(.map_camera, 0, try signed("x"), try signed("y"))]

         case "map_scroll":
            return [SequenceCommand(.map_scroll, 0, try fixed("vx"), try fixed("vy"))]

         case "song":
            return [SequenceCommand(.song, 0, try word("fade_in", 0), try asset())]

         case "song_stop":
            return [SequenceCommand(.song)]

         case "song_fade":
            return [SequenceCommand(.song_fade, 0, try word("frames", .null))]

         case "sfx":
            return [SequenceCommand(.sfx, 0, 0, try asset())]

         case "jump":
            return [SequenceCommand(.jump)]

         case "if":
            return [SequenceCommand(.branch, try condition(command["cond"], where_), 0,
                                    command["not"].is_truthy ? 1 : 0)]

         case "repeat":
            return [SequenceCommand(.repeats, 0, try word("count", .null))]

         case "for_each":
            return [SequenceCommand(.for_each,
                                    try SequenceCompiler.number(of: command["list"], in: lists, "list", where_),
                                    try word("max", 0))]

         case "goto":
            return [SequenceCommand(.goto, try target(command["to"], where_))]

         default:
            throw ManifestError("\(where_): unhandled op \(name)")
      }
   }

   private func wait_for(_ command: JsonObject, _ where_: String) throws -> SequenceCommand
   {
      let waits = SequenceFormat.WAITS
      let what = try SequenceCompiler.place(of: command["what"], in: waits,
                                            "\(where_): wait_for 'what' must be one of \(JsonText.repr(.strings(waits)))")
      var value = 0

      switch waits[what]
      {
         case "sprite":
            value = try sprite_slot(command["slot"], where_)

         case "input":
            value = try SequenceValue.keys(command["keys"], where_)

            guard value != 0 else
            {
               throw ManifestError("\(where_): wait_for input needs keys")
            }

         case "song_frame":
            value = try SequenceValue.unsigned(command["frame"], SequenceFormat.WORD_BITS, where_, "frame")

         case "cond":
            value = try condition(command["cond"], where_)

         default:
            break
      }

      return SequenceCommand(.wait_for, what, value)
   }

   /// The two weights of a blend in one number.
   private static func weights(_ command: JsonObject, missing: Json, _ where_: String) throws -> Int
   {
      let weights = try ["src", "tgt"].map {
         try SequenceValue.unsigned(command.get($0, missing: missing), SequenceFormat.WEIGHT_BITS, where_, $0)
      }

      guard weights.allSatisfy({ $0 <= SequenceFormat.MAX_WEIGHT }) else
      {
         throw ManifestError("\(where_): blend weights are 0..\(SequenceFormat.MAX_WEIGHT)")
      }

      return weights[0] | weights[1] << SequenceFormat.BYTE_BITS
   }

   private func sprite(_ name: String, _ command: JsonObject, _ where_: String) throws -> SequenceCommand
   {
      let slot = try sprite_slot(command["slot"], where_, is_affine: name == "spr_affine")

      let frames = {
         (try SequenceValue.unsigned(command.get("frames", missing: 0), SequenceFormat.WORD_BITS, where_, "frames")) <<
         SequenceFormat.WORD_BITS
      }
      let is_on = command.get("on", missing: true).is_truthy ? 1 : 0

      switch name
      {
         case "spr_load":
            return SequenceCommand(.spr_load, slot, 0, try SequenceValue.asset(command["asset"], where_))

         case "spr_show", "spr_hide":
            return SequenceCommand(.spr_show, slot, name == "spr_show" ? 1 : 0)

         case "spr_pos":
            return SequenceCommand(.spr_pos, slot, try SequenceValue.signed(command.get("x", missing: 0), where_),
                                   try SequenceValue.signed(command.get("y", missing: 0), where_))

         case "spr_move":
            let vx = try SequenceValue.fixed(command.get("vx", missing: 0), where_)
            return SequenceCommand(.spr_move, slot, vx,
                                   try SequenceValue.fixed(command.get("vy", missing: 0), where_) | (try frames()))

         case "spr_anim":
            return SequenceCommand(.spr_anim, slot, try SequenceValue.unsigned(command["anim"], SequenceFormat.WORD_BITS,
                                                                               where_, "anim"))

         case "spr_affine":
            let highest = Double(SequenceFormat.WORD_MASK)
            let scale = (try SequenceValue.number(command.get("scale", missing: 1), where_) * SequenceFormat.ONE)
                        .rounded(.toNearestOrEven)

            guard (0...highest).contains(scale) else
            {
               throw ManifestError("\(where_): scale out of range")
            }

            let turns = try SequenceValue.number(command.get("angle", missing: 0), where_) / SequenceFormat.TURN_DEGREES
            let angle = (turns * SequenceFormat.TURN_UNITS).rounded(.toNearestOrEven)

            guard (0...highest).contains(angle) else
            {
               throw ManifestError("\(where_): angle must be 0 <= degrees < 360")
            }

            return SequenceCommand(.spr_affine, slot, Int(scale), Int(angle) | (try frames()))

         case "spr_obj_window":
            return SequenceCommand(.spr_obj_window, slot, is_on)

         default:
            return SequenceCommand(.spr_blend, slot, is_on)
      }
   }

   private func text_style(_ command: JsonObject, _ where_: String) throws -> Int
   {
      let (targets, alignments) = (SequenceFormat.TEXT_TARGETS, SequenceFormat.ALIGNMENTS)

      guard let target = command.get("target", missing: "box").text.flatMap(targets.firstIndex),
            let alignment = command.get("align", missing: "left").text.flatMap(alignments.firstIndex) else
      {
         throw ManifestError("\(where_): text target must be \(JsonText.repr(.strings(targets))), align " +
                             JsonText.repr(.strings(alignments)))
      }

      if targets[target] == SequenceFormat.SMALL_TEXT_TARGET, let page,
         page.font_span.count > TextFormat.SMALL_FONT_GLYPHS
      {
         throw ManifestError("\(where_): text on bg3 needs a font of at most \(TextFormat.SMALL_FONT_GLYPHS) glyphs; " +
                             "code page \(JsonText.repr(page.id)) has \(page.font_span.count) (use bg0-bg2 or the box)")
      }

      return target | alignment << SequenceFormat.ALIGN_SHIFT |
             (command["typed"].is_truthy ? 1 : 0) << SequenceFormat.TYPED_SHIFT
   }

   // -- stages -------------------------------------------------------------------------------------------------------

   private static func check(_ fields: JsonObject, _ keys: Set<String>, _ message: String) throws
   {
      let unknown = fields.keys.filter { !keys.contains($0) }

      guard unknown.isEmpty else
      {
         throw ManifestError("\(message) \(SequenceValue.listed(unknown))")
      }
   }

   private static func object(_ value: Json, _ where_: String) throws -> JsonObject
   {
      guard let found = value.object else
      {
         throw ManifestError("\(where_): expected an object")
      }

      return found
   }

   private mutating func compile_stage(_ stage: JsonObject) throws
   {
      let where_ = "stage \(JsonText.repr(stage["name"]))"
      try SequenceCompiler.check(stage, SequenceFormat.STAGE_KEYS, "\(where_): unknown keys")
      let on = try SequenceCompiler.object(stage.get("on", missing: .object(JsonObject())), "\(where_) on")
      try SequenceCompiler.check(on, SequenceFormat.ON_KEYS, "\(where_): unknown 'on' keys")
      var flags = 0

      for value in stage.array("flags")?.items ?? []
      {
         guard let flag = value.text.flatMap({ SequenceFormat.STAGE_FLAGS[$0] }) else
         {
            throw ManifestError("\(where_): unknown flag \(JsonText.repr(value))")
         }

         flags |= flag
      }

      let given = stage.array("tracks")?.items ?? []

      guard (1...limits.tracks).contains(given.count) else
      {
         throw ManifestError("\(where_): 1..\(limits.tracks) tracks required")
      }

      let first_track = tracks.count

      for (i, track) in given.enumerated()
      {
         tracks.append(commands.count)
         commands += try compile_track(track, "\(where_) track \(i)")
      }

      let skip = try SequenceValue.keys(stage["skip"], where_)
      let timeout = try SequenceValue.unsigned(stage.get("timeout", missing: 0), SequenceFormat.WORD_BITS, where_,
                                               "timeout")
      let exits_with_song = flags & SequenceFormat.EXIT_ON_SONG_END != 0

      guard skip == 0 || on.has("skip") else
      {
         throw ManifestError("\(where_): 'skip' keys set but no on.skip target")
      }

      guard timeout == 0 || on.has("timeout") else
      {
         throw ManifestError("\(where_): 'timeout' set but no on.timeout target")
      }

      guard !exits_with_song || on.has("song_end") else
      {
         throw ManifestError("\(where_): exit_on_song_end needs an on.song_end target")
      }

      if on.has("song_end") && !exits_with_song
      {
         warnings.append("\(where_): on.song_end ignored without the exit_on_song_end flag")
      }

      let fast = try fast_forward(stage["fast_forward"], where_)
      let own_combos = try (stage.array("combos")?.items ?? []).enumerated().map { i, value in
         try combo(value, "\(where_) combo \(i)")
      }

      for (j, later) in own_combos.enumerated()
      {
         if let i = own_combos[..<j].firstIndex(where: { $0.shadows(later) })
         {
            throw ManifestError("\(where_): combo \(j) can never fire (shadowed by combo \(i); list more specific " +
                                "combos first)")
         }
      }

      guard combos.count + own_combos.count <= SequenceFormat.MAX_COMBOS else
      {
         throw ManifestError("more than \(SequenceFormat.MAX_COMBOS) combos in total")
      }

      let first_combo = combos.count
      combos += own_combos
      let targets = try ["done", "skip", "timeout", "song_end"].map { try target(on[$0], where_) }

      if own_combos.isEmpty && targets.allSatisfy({ $0 == SequenceFormat.NO_TARGET })
      {
         warnings.append("\(where_): stage has no exit (relies on goto commands)")
      }

      stages.append(SequenceStage(first_track: first_track, track_count: given.count, flags: flags, skip: skip,
                                  timeout: timeout, targets: targets, first_combo: first_combo,
                                  combo_count: own_combos.count, fast_keys: fast.keys, fast_speed: fast.speed,
                                  fast_condition: fast.condition))
   }

   private func fast_forward(_ value: Json, _ where_: String) throws -> (keys: Int, speed: Int, condition: Int)
   {
      guard !value.is_null else
      {
         return (0, 0, 0)
      }

      let fields = try SequenceCompiler.object(value, "\(where_) fast_forward")
      try SequenceCompiler.check(fields, SequenceFormat.FAST_FORWARD_KEYS, "\(where_): unknown fast_forward keys")
      let keys = try SequenceValue.keys(fields["keys"], where_)
      let speed = try SequenceValue.unsigned(fields.get("speed", missing: .int(SequenceFormat.DEFAULT_SPEED)),
                                             SequenceFormat.BYTE_BITS, where_, "speed")

      guard keys != 0, SequenceFormat.SPEEDS.contains(speed) else
      {
         throw ManifestError("\(where_): fast_forward needs keys and a speed of \(SequenceFormat.SPEEDS.lowerBound).." +
                             "\(SequenceFormat.SPEEDS.upperBound)")
      }

      return (keys, speed, fields["cond"].is_null ? 0 : try condition(fields["cond"], where_))
   }

   private mutating func combo(_ value: Json, _ where_: String) throws -> SequenceCombo
   {
      let fields = try SequenceCompiler.object(value, where_)
      try SequenceCompiler.check(fields, SequenceFormat.COMBO_KEYS, "\(where_): unknown keys")
      let (held, pressed) = (try SequenceValue.keys(fields["held"], where_),
                             try SequenceValue.keys(fields["pressed"], where_))

      guard held != 0 || pressed != 0 else
      {
         throw ManifestError("\(where_): combo needs 'held' and/or 'pressed' keys")
      }

      let needs = fields["cond"].is_null ? 0 : try condition(fields["cond"], where_)
      return SequenceCombo(held: held, pressed: pressed, target: try target(fields["to"], where_), condition: needs)
   }
}
