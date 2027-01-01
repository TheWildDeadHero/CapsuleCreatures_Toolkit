/// A text window as the engine runs it: its pixels and how far its text is, one display frame at a time.
final class TextWindow
{
   /// What the window waits for.
   enum Pause
   {
      case none, prompt, page, scroll, scrolling, button, frames, sound

      /// Whether it waits for a button.
      var is_button: Bool { is_arrow || self == .button }

      /// Whether the arrow shows while it waits.
      var is_arrow: Bool { [.prompt, .page, .scroll].contains(self) }
   }

   /// The text being typed: its codes and the next one's place.
   typealias Reading = (codes: [Int], at: Int)

   private static let BLINK_PHASES = 2
   private static let BYTE_MASK = 0xFF
   private static let ARGUMENT_AT = 2

   let settings: TextWindowSettings
   let rules: TextWindowRules
   let font: CompiledFont

   /// The fonts a text's font control picks, by its number.
   let fonts: [Int: CompiledFont]

   /// The codes shown for each placeholder, by its argument.
   let placeholders: [Int: [Int]]

   /// Its size in pixels.
   let width: Int
   let height: Int

   /// The palette entry of every pixel, rows first.
   private(set) var pixels: [UInt8]

   /// Codes left to read, or nil when the text is done.
   private(set) var reading: Reading?
   private(set) var pause = Pause.none

   /// Display frames to the next glyph, and before the first.
   private(set) var timer = 0
   private(set) var lead = 0

   private var after_placeholder: Reading?
   private var pens = TextPens()
   private var glyphs: CompiledFont
   private var start = Cell(0, 0)
   private var pen = Cell(0, 0)
   private var line = 0
   private var least = 0
   private var frames_left = 0
   private var is_sped_up = false
   private var is_instant = false
   private var scrolled = 0
   private var blink = 0
   private var arrow_step = 0
   private var arrow_wait = 0
   private var is_arrow_shown = false

   init(_ settings: TextWindowSettings, _ font: CompiledFont, fonts: [Int: CompiledFont] = [:],
        placeholders: [Int: [Int]] = [:], _ rules: TextWindowRules)
   {
      (self.settings, self.font, self.fonts) = (settings, font, fonts)
      (self.placeholders, self.rules, glyphs) = (placeholders, rules, font)
      let across = max(0, settings.width)

      // A window too large for its tiles keeps the rows that fit.
      let down = min(max(0, settings.height), rules.max_tiles / max(1, across))
      (width, height) = (across * TextWindowRules.TILE, down * TextWindowRules.TILE)
      pixels = Array(repeating: 0, count: width * height)
      reset_pens()
      clear_all()
   }

   var is_open: Bool { !pixels.isEmpty }

   /// Whether the text still types, scrolls or waits.
   var is_busy: Bool { is_open && (reading != nil || pause != .none) }

   /// Whether the text waits for a button.
   var is_waiting: Bool { is_open && pause.is_button }

   /// Whether codes are read now.
   private var is_reading: Bool { reading != nil && pause == .none }

   private var row_step: Int { font.line_height }

   private func reset_pens()
   {
      pens.ink = settings.ink
      pens.shadow = settings.shadow
      pens.background = settings.background
      start = Cell(settings.left, settings.top)
      least = 0
   }

   // -- pixels -------------------------------------------------------------------------------------------------------

   private func put(_ x: Int, _ y: Int, _ entry: Int)
   {
      if (0..<width).contains(x), (0..<height).contains(y)
      {
         pixels[y * width + x] = UInt8(entry & TextWindow.BYTE_MASK)
      }
   }

   /// Fills a rectangle with a palette entry.
   func fill(_ x: Int, _ y: Int, _ w: Int, _ h: Int, _ entry: Int)
   {
      for row in max(0, y)..<max(0, y, min(height, y + h))
      {
         for column in max(0, x)..<max(0, x, min(width, x + w))
         {
            put(column, row, entry)
         }
      }
   }

   private func draw(_ code: Int, _ font: CompiledFont, _ x: Int, _ y: Int)
   {
      guard let glyph = font.glyphs[code] else
      {
         return
      }

      for row in 0..<font.drawn_rows
      {
         for column in 0..<font.drawn_columns(code)
         {
            let entry = pens.entry(glyph.pixels[row * font.w + column])

            if entry != 0
            {
               put(x + column, y + row, entry)
            }
         }
      }
   }

   /// Clears some pixels of the line at the pen, a glyph high.
   private func clear(_ width: Int)
   {
      if pens.background != 0
      {
         fill(pen.x, pen.y, width, glyphs.drawn_rows, pens.background)
      }

      pen.x += width
   }

   /// Draws a glyph at the pen, which moves on.
   private func type(_ code: Int)
   {
      draw(code, glyphs, pen.x, pen.y)
      let glyph_width = glyphs.width(code)

      if least == 0
      {
         pen.x += glyphs.advance(code)
         return
      }

      pen.x += glyph_width

      if least > glyph_width
      {
         clear(least - glyph_width)
      }
   }

   private func clear_all()
   {
      fill(0, 0, width, height, pens.background)
      (pen, line, is_arrow_shown) = (start, 0, false)
   }

   // -- the arrow ----------------------------------------------------------------------------------------------------

   private func show_glyph(_ shows: Bool)
   {
      guard let arrow = settings.arrow, shows != is_arrow_shown else
      {
         return
      }

      let advance = font.advance(arrow)
      let x = width - advance - settings.left
      fill(x, pen.y, advance, font.h, pens.background)

      if shows
      {
         draw(arrow, font, x, pen.y)
      }

      is_arrow_shown = shows
   }

   /// One display frame of the arrow's picture: its next step is drawn when its time has come.
   private func step_picture(_ arrow: CompiledArrow)
   {
      guard arrow_wait == 0 else
      {
         arrow_wait -= 1
         return
      }

      fill(pen.x, pen.y, arrow.image.w, arrow.height, pens.background)
      let first = arrow.steps[arrow_step % arrow.steps.count]

      for row in 0..<max(0, min(arrow.height, arrow.image.h - first))
      {
         for column in 0..<arrow.image.w
         {
            let entry = arrow.image.indices[(first + row) * arrow.image.w + column]

            if entry != 0
            {
               put(pen.x + column, pen.y + row, Int(entry))
            }
         }
      }

      is_arrow_shown = true
      arrow_wait = arrow.delay
      arrow_step = (arrow_step + 1) % arrow.steps.count
   }

   /// Takes the arrow away when a wait ends.
   private func hide_arrow()
   {
      guard let arrow = settings.arrow_image else
      {
         show_glyph(false)
         return
      }

      if is_arrow_shown
      {
         fill(pen.x, pen.y, arrow.image.w, arrow.height, pens.background)
      }

      (is_arrow_shown, arrow_step, arrow_wait) = (false, 0, 0)
   }

   private func wait_with_arrow(_ pressed: Bool)
   {
      if let arrow = settings.arrow_image
      {
         step_picture(arrow)
      }
      else
      {
         blink = (blink + 1) & TextWindow.BYTE_MASK
         show_glyph(blink / rules.blink_frames % TextWindow.BLINK_PHASES == 0)
      }

      guard pressed else
      {
         return
      }

      hide_arrow()
      blink = 0

      switch pause
      {
         case .page:
            clear_all()
            pause = .none

         case .scroll:
            (pause, scrolled) = (.scrolling, 0)
            pen.x = start.x

         default:
            pause = .none
      }
   }

   // -- reading the text ---------------------------------------------------------------------------------------------

   /// Clears the window and starts typing a text.
   func print(_ codes: [Int])
   {
      guard is_open else
      {
         return
      }

      reset_pens()
      clear_all()
      (reading, after_placeholder, pause) = ((codes, 0), nil, .none)
      (timer, lead, is_sped_up, glyphs) = (0, settings.lead_frames, false, font)
      (arrow_step, arrow_wait) = (0, 0)
      is_instant = settings.typing == .interval && settings.frames_per_char == 0

      if is_instant
      {
         type(all: true)
      }
   }

   /// A code of the text being read, counted from the next one.
   private func code(_ ahead: Int = 0) -> Int
   {
      guard let reading, reading.at + ahead < reading.codes.count else
      {
         return TextFormat.END
      }

      return reading.codes[reading.at + ahead]
   }

   private func skip(_ count: Int) { reading?.at += count }

   /// Codes of the escape at the next code; one that is cut short ends with the text.
   private var escape_length: Int
   {
      let whole = TextCodes.length([code(), code(1)], at: 0)
      return (1..<whole).first { code($0) == TextFormat.END } ?? whole
   }

   /// Goes into the text of a field placeholder, if there is one next.
   private func expands_field() -> Bool
   {
      let argument = code(1)

      guard code() == TextFormat.PLACEHOLDER, argument != TextFormat.END, argument >= TextFormat.FIRST_FIELD_ARGUMENT,
            after_placeholder == nil, let reading else
      {
         return false
      }

      after_placeholder = (reading.codes, reading.at + TextCodes.PLACEHOLDER_LENGTH)
      self.reading = (placeholders[argument] ?? [], 0)
      return true
   }

   /// At an end: back to the text behind a placeholder, or done.
   @discardableResult
   private func goes_back() -> Bool
   {
      reading = after_placeholder
      after_placeholder = nil
      return reading != nil
   }

   /// Acts on the escape at the next code and goes past it.
   /// - Returns: whether it cleared pixels, which counts as a glyph.
   private func escape() -> Bool
   {
      let length = escape_length
      let is_control = code() == TextFormat.CONTROL && code(1) != TextFormat.END
      let drew = is_control && control()
      skip(length)
      return drew
   }

   private func control() -> Bool
   {
      let number = code(1)
      let value = code(TextWindow.ARGUMENT_AT)
      let name = TextFormat.CONTROL_CODES.first { $0.value.code == number }?.key

      switch name
      {
         case "color": pens.ink = value
         case "highlight": pens.background = value
         case "shadow": pens.shadow = value

         case "colors":
            (pens.ink, pens.background) = (value, code(TextWindow.ARGUMENT_AT + 1))
            pens.shadow = code(TextWindow.ARGUMENT_AT + 1 + 1)

         case "pause":
            if !is_instant
            {
               (frames_left, pause, timer) = (value, .frames, 0)
            }

         case "wait_button": pause = .button
         case "scroll": pause = .scroll
         case "wait_se": pause = .sound
         case "shift_right", "skip_to": pen.x = start.x + value
         case "shift_down": pen.y = start.y + value

         case "fill":
            fill(0, 0, width, height, pens.background)
            (pen, line) = (start, 0)

         case "clear", "clear_to":
            let gap = name == "clear" ? value : start.x + value - pen.x

            if gap > 0
            {
               clear(gap)
               return true
            }

         case "min_spacing": least = value
         case "font": glyphs = fonts[value] ?? glyphs
         case "reset_font": glyphs = font
         default: break
      }

      return false
   }

   private func new_line()
   {
      pen.x = start.x

      if line + 1 < settings.lines
      {
         line += 1
         pen.y += row_step
         return
      }

      (pause, scrolled) = (.scrolling, 0)
   }

   /// One display frame's part of a scroll.
   /// - Returns: whether it was done before.
   private func scroll() -> Bool
   {
      let rest = row_step - scrolled

      guard rest > 0 else
      {
         return true
      }

      let step = settings.scroll_speed == 0 ? rest : min(rest, settings.scroll_speed)
      let kept = min(pixels.count, step * width)
      pixels.removeFirst(kept)
      pixels += Array(repeating: UInt8(pens.background & TextWindow.BYTE_MASK), count: kept)
      scrolled += step
      return false
   }

   /// Reads codes until a glyph is drawn, or up to a pause.
   private func type(all: Bool)
   {
      while is_reading
      {
         let next = code()

         if next == TextFormat.END
         {
            guard goes_back() else
            {
               return
            }

            continue
         }

         if expands_field()
         {
            continue
         }

         if [TextFormat.CONTROL, TextFormat.PLACEHOLDER].contains(next)
         {
            if escape(), !all
            {
               return
            }

            continue
         }

         skip(1)

         switch next
         {
            case TextFormat.NEWLINE:
               new_line()

            case TextFormat.PROMPT:
               pause = .prompt

            case TextFormat.PAGE_BREAK:
               pause = .page

            default:
               type(next)

               if !all
               {
                  return
               }
         }
      }
   }

   // -- display frames -----------------------------------------------------------------------------------------------

   /// Advances the window by one display frame. No sound plays in a preview, so a wait for one ends at once.
   /// - Parameters:
   ///   - pressed: a button went down in this frame.
   ///   - held: a button is down.
   func update(pressed: Bool, held: Bool)
   {
      guard is_open else
      {
         return
      }

      guard settings.typing == .interval else
      {
         count(pressed, held)
         return
      }

      let was_sound = pause == .sound
      wait(pressed)

      guard is_reading, !was_sound else
      {
         return
      }

      if is_instant || held
      {
         type(all: true)
      }
      else if timer > 0
      {
         timer -= 1
      }
      else
      {
         type(all: false)
         timer = max(0, settings.frames_per_char - 1)
      }
   }

   private func wait(_ pressed: Bool)
   {
      switch pause
      {
         case .prompt, .page, .scroll:
            wait_with_arrow(pressed)

         case .button:
            pause = pressed ? .none : pause

         case .scrolling:
            _ = scroll()

            if scrolled >= row_step
            {
               pause = .none
               pen.x = start.x
            }

         case .frames:
            frames_left = max(0, frames_left - 1)
            pause = frames_left == 0 ? .none : pause

         case .sound:
            pause = .none

         case .none:
            break
      }
   }

   /// One display frame of a window that waits after every code.
   private func count(_ pressed: Bool, _ held: Bool)
   {
      guard lead == 0 else
      {
         lead -= 1
         return
      }

      let rushes = settings.speedup == .rest && held

      for _ in 0..<rules.max_reads
      {
         guard pause == .none else
         {
            count_wait(pressed)
            return
         }

         guard reading != nil else
         {
            return
         }

         if settings.speedup == .per_frame, held, is_sped_up
         {
            timer = 0
         }

         if timer != 0, settings.char_delay != 0, !rushes
         {
            timer -= 1

            if settings.speedup == .per_frame, pressed
            {
               (is_sped_up, timer) = (true, 0)
            }

            return
         }

         if read_counted(rushes)
         {
            return
         }
      }
   }

   private func count_wait(_ pressed: Bool)
   {
      switch pause
      {
         case .frames where frames_left != 0:
            frames_left -= 1

         case .scrolling:
            pause = scroll() ? .none : pause

         case .frames, .sound:
            pause = .none

         default:
            wait(pressed)
      }
   }

   /// Reads one code.
   /// - Returns: whether the display frame ends with it.
   private func read_counted(_ rushes: Bool) -> Bool
   {
      let next = code()

      // The text of a placeholder, and its end, cost no time.
      if next == TextFormat.END, after_placeholder != nil
      {
         goes_back()
         return false
      }

      if expands_field()
      {
         return false
      }

      timer = settings.char_delay

      switch next
      {
         case TextFormat.END:
            goes_back()
            return true

         case TextFormat.CONTROL, TextFormat.PLACEHOLDER:
            let drew = escape()

            if [.button, .scroll, .sound].contains(pause)
            {
               blink = 0
               return true
            }

            return drew && !rushes

         case TextFormat.NEWLINE:
            skip(1)
            new_line()
            return false

         case TextFormat.PROMPT, TextFormat.PAGE_BREAK:
            skip(1)
            pause = next == TextFormat.PROMPT ? .prompt : .page
            blink = 0
            return true

         default:
            skip(1)
            type(next)
            return !rushes
      }
   }

   // -- drawing at once ----------------------------------------------------------------------------------------------

   /// Draws a text at a pixel over what is there. Waits are skipped.
   func draw(_ codes: [Int], _ x: Int, _ y: Int)
   {
      guard is_open else
      {
         return
      }

      (pen, start, least, glyphs) = (Cell(x, y), Cell(x, y), 0, font)
      let kept = (reading, after_placeholder, pause)
      (reading, after_placeholder, pause) = ((codes, 0), nil, .none)

      while reading != nil
      {
         let next = code()

         if next == TextFormat.END
         {
            goes_back()
         }
         else if [TextFormat.CONTROL, TextFormat.PLACEHOLDER].contains(next)
         {
            if !expands_field()
            {
               _ = escape()
               pause = .none
            }
         }
         else
         {
            skip(1)

            if next == TextFormat.NEWLINE
            {
               pen = Cell(x, pen.y + row_step)
            }
            else if next != TextFormat.PROMPT, next != TextFormat.PAGE_BREAK
            {
               type(next)
            }
         }
      }

      glyphs = font
      (reading, after_placeholder, pause) = kept
   }
}
