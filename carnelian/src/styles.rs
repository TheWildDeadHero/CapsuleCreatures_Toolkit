//! The application's own styles, and classes for colors that come from a game.

use std::cell::RefCell;
use std::collections::HashSet;

use gtk::gdk;
use studio_core::studio::Paint;

/// What GNOME's styles have no class for.
const STYLES: &str = "
   .cell { padding: 0 3px; border-radius: 4px; }
   .cell dropdown > button { min-height: 22px; padding: 0 6px; background: none; box-shadow: none; }
   .cell editablelabel { min-height: 22px; }
   .cell-table > listview > row > cell { padding: 1px 3px; }
   .swatch { min-width: 14px; min-height: 14px; border-radius: 3px; border: 1px solid alpha(currentColor, 0.35); }
   .dense-list > row { min-height: 24px; padding: 2px 8px; margin: 0 2px; }
   .pane { padding: 12px; }
   .by-default text, .by-default dropdown label, dropdown.by-default label, row.by-default box.title .subtitle,
   row.by-default label.subtitle, .by-default textview, row.by-default listview.inline label, check.by-default, checkbutton.by-default label {
      color: alpha(currentColor, 0.55);
   }
   .hint { padding: 6px; }
   .drop-above { box-shadow: inset 0 2px @accent_bg_color; }
   .drop-below { box-shadow: inset 0 -2px @accent_bg_color; }
   .view-card { padding: 0; border-radius: 12px; }
   button.card.view-card:checked { background: @card_bg_color; box-shadow: inset 0 0 0 3px @accent_bg_color; }
   .page-tools { padding: 3px 12px 6px 12px; }
   .page-foot { padding: 6px 12px; border-top: 1px solid alpha(currentColor, 0.1); }
   .pane-title { margin: 9px 12px 0 12px; }
   .pane-handle { background: none; border-left: 1px solid alpha(currentColor, 0.12); }
   .problem { padding: 9px 12px; color: @error_color; background-color: alpha(@error_bg_color, 0.12); }
   .list-actions { padding: 3px; border-top: 1px solid alpha(currentColor, 0.1); }
   .list-frame { border-radius: 9px; }
   .list-frame .dense-list .cell button { min-height: 20px; min-width: 20px; padding: 0; }
   .controls { margin: 6px 0; }
   .navigation-sidebar > row.part { min-height: 30px; }
   .navigation-sidebar > row.group-heading { min-height: 24px; margin-top: 6px; }
";

/// The class of a control whose value is only there by default.
pub const BY_DEFAULT: &str = "by-default";

/// Lightness from which dark text is read better, of 255 000 (the weights below add up to 1000).
const LIGHT_FROM: u32 = 140_000;

/// How bright red, green and blue are to the eye.
const WEIGHTS: [u32; 3] = [299, 587, 114];

thread_local! {
   /// The colors that have a class.
   static KNOWN: RefCell<HashSet<u32>> = RefCell::default();
}

fn add(styles: &str) {
   if let Some(display) = gdk::Display::default() {
      let provider = gtk::CssProvider::new();
      provider.load_from_string(styles);
      gtk::style_context_add_provider_for_display(
         &display,
         &provider,
         gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
      );
   }
}

/// Adds the application's styles. Call it once at the start.
pub fn load() {
   add(STYLES);
}

/// The class that puts a color behind a widget, with text that can be read on it.
pub fn shade(paint: Paint) -> String {
   const OPAQUE: f64 = 255.0;
   let [a, r, g, b] = paint.0.to_be_bytes();
   let class = format!("shade-{:08x}", paint.0);

   if KNOWN.with_borrow_mut(|known| known.insert(paint.0)) {
      let light: u32 = [r, g, b]
         .iter()
         .zip(WEIGHTS)
         .map(|(channel, weight)| u32::from(*channel) * weight)
         .sum();
      let text = if light >= LIGHT_FROM { "#1e1e24" } else { "#f4f4f4" };
      let opacity = f64::from(a) / OPAQUE;
      add(&format!(
         ".{class} {{ background-color: rgba({r}, {g}, {b}, {opacity:.3}); color: {text}; }}"
      ));
   }

   class
}
