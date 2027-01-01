//! The typing that counts frames per character, and its waits.

use super::*;

impl Window {
   /// A frame of a window that counts frames after every code.
   pub(super) fn counter_frame(&mut self, is_pressed: bool, is_held: bool) {
      if self.lead > 0 {
         self.lead -= 1;
         return;
      }

      let rushes = self.settings.speedup == Speedup::Rest && is_held;
      let by_frame = self.settings.speedup == Speedup::PerFrame;

      for _ in 0..MAX_CODES_PER_FRAME {
         if self.pause != Pause::None {
            self.counter_pause(is_pressed);
            return;
         }

         if self.text.is_none() {
            return;
         }

         if by_frame && is_held && self.is_sped_up {
            self.timer = 0;
         }

         if self.timer != 0 && self.settings.char_delay != 0 && !rushes {
            self.timer -= 1;

            if by_frame && is_pressed {
               self.is_sped_up = true;
               self.timer = 0;
            }

            return;
         }

         let code = self.code(0);

         if code == CODE_END && self.resume.is_some() {
            self.end_or_resume();
            continue;
         }

         if self.is_at_field() {
            self.expand();
            continue;
         }

         self.timer = self.settings.char_delay;

         if code == CODE_END {
            self.end_or_resume();
            return;
         }

         if matches!(code, CODE_CONTROL | CODE_PLACEHOLDER) {
            let drew = code == CODE_CONTROL && self.code(1) != CODE_END && self.control();
            self.skip_escape();

            if self.pause.ends_frame() {
               self.blink = 0;
               return;
            }

            if drew && !rushes {
               return;
            }

            continue;
         }

         self.skip(1);

         match code {
            CODE_NEWLINE => self.new_line(),
            CODE_PROMPT | CODE_PAGE_BREAK => {
               self.pause = if code == CODE_PROMPT {
                  Pause::Prompt
               } else {
                  Pause::Page
               };
               self.blink = 0;
               return;
            }
            _ => {
               self.print_glyph(code);

               if !rushes {
                  return;
               }
            }
         }
      }
   }

   pub(super) fn counter_pause(&mut self, is_pressed: bool) {
      let goes_on = match self.pause {
         Pause::Frames if self.pause_frames != 0 => {
            self.pause_frames -= 1;
            false
         }
         Pause::Button => is_pressed,
         Pause::Prompt | Pause::Page | Pause::Scroll => {
            self.wait_with_arrow(is_pressed);
            false
         }
         Pause::Scrolling => self.scroll_pixels(),
         Pause::Frames | Pause::Sound | Pause::None => true,
      };

      if goes_on {
         self.pause = Pause::None;
      }
   }
}
