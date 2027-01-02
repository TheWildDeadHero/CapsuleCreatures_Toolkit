import Foundation

/// A control code texts can write.
struct TextControl
{
   let name: String
   let code: Int

   /// The width of each argument, in bytes.
   let widths: [Int]

   /// What it does.
   let description: String

   /// The control as a text writes it, with arguments of 0.
   var markup: String
   {
      return widths.isEmpty ? "{\(name)}" : "{\(name):\(widths.map { _ in "0" }.joined(separator: ","))}"
   }
}

/// What the braces in texts can name.
enum TextMarkup
{
   private static let HEADER = "include/capsule/text/encode.h"
   private static let LIST_START = "enum class Control"
   private static let LIST_END = "};"

   /// A control of the engine's list: its comment has its byte, its arguments and what it does.
   private static let CONTROL_LINE = try! NSRegularExpression(
      pattern: #"^\s*\w+,\s*///<\s*([0-9A-Fa-f]{2})\b[^:]*:\s*(.*?)\s*$"#)
   private static let MARKUP = try! NSRegularExpression(pattern: #"\{([^{}]*)\}"#)
   private static let HEX_RADIX = 16

   /// What the two controls that are codes of their own do.
   private static let DESCRIPTIONS = ["prompt": "wait for a button, then go on",
                                      "page": "wait for a button, then a new page"]

   /// What ends an authored line.
   private static let LINE_ENDS = ["\n", "{prompt}", "{page}", "{scroll}"]

   /// An authored text's lines, as the engine measures them.
   static func lines(_ text: String) -> [String]
   {
      return LINE_ENDS.reduce([text]) { parts, end in parts.flatMap { $0.components(separatedBy: end) } }
   }

   /// What each control behind the escape does, from the engine's own list.
   private static func descriptions(_ engine: String) -> [Int: String]
   {
      guard let content = try? Files.read(Files.join(engine, HEADER)) else
      {
         return [:]
      }

      var found: [Int: String] = [:]
      let lines = String(decoding: content, as: UTF8.self).components(separatedBy: "\n")

      for line in lines.drop(while: { !$0.contains(LIST_START) }).dropFirst()
      {
         if line.trimmed.hasPrefix(LIST_END)
         {
            break
         }

         let text = line as NSString

         if let match = CONTROL_LINE.firstMatch(in: line, range: NSRange(location: 0, length: text.length)),
            let code = Int(text.substring(with: match.range(at: 1)), radix: HEX_RADIX)
         {
            let description = text.substring(with: match.range(at: 2))
            found[code] = String(description.reversed().drop { $0 == "." }.reversed())
         }
      }

      return found
   }

   /// The controls: the two with codes of their own, then the ones behind the escape by their bytes.
   static func controls(_ engine: String) -> [TextControl]
   {
      let found = descriptions(engine)
      let own = TextFormat.CONTROLS.sorted { $0.value < $1.value }.map {
         TextControl(name: $0.key, code: $0.value, widths: [], description: DESCRIPTIONS[$0.key] ?? "")
      }

      return own + TextFormat.CONTROL_CODES.sorted { $0.value.code < $1.value.code }.map {
         TextControl(name: $0.key, code: $0.value.code, widths: $0.value.widths,
                     description: found[$0.value.code] ?? "")
      }
   }

   /// The names of the placeholders and terms of a game.
   private static func field_names(_ settings: TextSettings) -> (placeholders: [String], terms: [String])
   {
      let terms = settings.game.field?.terms.keys ?? []
      return (settings.placeholders?.bindings.map(\.name) ?? [], terms.map { "@\($0)" })
   }

   /// The named glyphs of the code page as braces name them.
   private static func glyph_names(_ settings: TextSettings) -> [String]
   {
      return settings.page.named_glyphs.keys.sorted().map { "\(FontCompiler.GLYPH_MARK)\($0)" }
   }

   /// Everything braces may name.
   static func names(_ settings: TextSettings, _ engine: String) -> [String]
   {
      let (placeholders, terms) = field_names(settings)
      return controls(engine).map(\.name) + placeholders + terms + glyph_names(settings)
   }

   /// Finds what to color in a text: controls, placeholders and terms, and braces that name nothing.
   static func colors(_ settings: TextSettings, _ engine: String) -> (String) -> [CodeField.Span]
   {
      let (placeholders, terms) = field_names(settings)
      let fields = Set(placeholders + terms)
      let controls = Set(names(settings, engine)).subtracting(fields)

      return { text in
         let source = text as NSString

         return MARKUP.matches(in: text, range: NSRange(location: 0, length: source.length)).map { match in
            let inner = source.substring(with: match.range(at: 1))

            // A control's name stands before its arguments.
            let names: Set = [inner, inner.components(separatedBy: ":")[0]]
            let kind: CodeField.SpanKind = !names.isDisjoint(with: fields) ? .reference
                                           : !names.isDisjoint(with: controls) ? .keyword : .problem
            return CodeField.Span(match.range.location, match.range.length, kind)
         }
      }
   }

   /// The menu of what can be put into a text.
   static func menu(_ settings: TextSettings, _ engine: String, insert: @escaping (String) -> Void) -> [MenuEntry]
   {
      let controls = controls(engine).map { control in
         let widths = control.widths.map { "\($0) B" }.joined(separator: ", ")
         let label = "\(control.markup)    \(control.description)" + (widths.isEmpty ? "" : "  (\(widths))")
         return MenuEntry(label) { insert(control.markup) }
      }
      let (placeholders, terms) = field_names(settings)
      let named = [("Placeholders", placeholders), ("Terms", terms), ("Named glyphs", glyph_names(settings))]

      return [MenuEntry("Controls", entries: controls)] + named.filter { !$1.isEmpty }.map { title, names in
         MenuEntry(title, entries: names.map { name in MenuEntry("{\(name)}") { insert("{\(name)}") } })
      }
   }
}
