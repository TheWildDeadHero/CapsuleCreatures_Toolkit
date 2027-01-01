//! The first start: how the Studio should look and work is asked before anything is open.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{cairo, gdk, glib};
use studio_core::studio::View;

/// Widest page, pixels.
const PAGE_WIDTH: i32 = 680;

/// Room between the parts of the page and around it, pixels.
const SPACING: i32 = 24;
const CARD_SPACING: i32 = 12;
const CARD_MARGIN: i32 = 12;

/// Width of a card that still can be read, in letters.
const CARD_LETTERS: i32 = 24;

/// Size of a drawing of a view, pixels.
const DRAWING: (i32, i32) = (260, 160);

/// A view to choose: its name and what it is like.
pub struct Choice {
   /// The view.
   pub view: View,
   /// What the user reads.
   pub name: &'static str,
   /// What it is like, in a sentence.
   pub text: &'static str,
}

/// The views to choose from; the first one is the usual one.
pub const CHOICES: [Choice; 2] = [
   Choice {
      view: View::Native,
      name: "GNOME",
      text: "Looks and works like the other applications on this computer.",
   },
   Choice {
      view: View::Python,
      name: "Python editor",
      text: "The layout of the Python editor, with every page beside the others.",
   },
];

/// The page that asks. `start` takes the chosen view.
pub fn page(start: impl Fn(View) + 'static) -> adw::ToolbarView {
   let chosen = Rc::new(Cell::new(CHOICES[0].view));
   let cards = adw::WrapBox::builder()
      .child_spacing(CARD_SPACING)
      .line_spacing(CARD_SPACING)
      .align(0.5)
      .build();
   let mut first: Option<gtk::ToggleButton> = None;

   for choice in &CHOICES {
      let card = card(choice);
      card.set_group(first.as_ref());
      let picked = chosen.clone();
      let view = choice.view;
      card.connect_toggled(move |card| {
         if card.is_active() {
            picked.set(view);
         }
      });
      cards.append(&card);
      first.get_or_insert(card);
   }

   let title = gtk::Label::builder()
      .label("Welcome to CapsuleCreatures Studio")
      .wrap(true)
      .justify(gtk::Justification::Center)
      .css_classes(["title-1"])
      .build();
   let text = gtk::Label::builder()
      .label("Choose how the Studio looks and works. You can change this later in Preferences.")
      .wrap(true)
      .justify(gtk::Justification::Center)
      .build();
   let button = gtk::Button::builder()
      .label("Start")
      .halign(gtk::Align::Center)
      .css_classes(["pill", "suggested-action"])
      .build();
   button.connect_clicked(move |_| start(chosen.get()));
   // Return on a card starts with the chosen view; Space chooses the card.
   let keys = gtk::EventControllerKey::new();
   keys.set_propagation_phase(gtk::PropagationPhase::Capture);
   let pressed = button.clone();
   keys.connect_key_pressed(move |_, key, _, _| {
      if matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) {
         pressed.emit_clicked();
         return glib::Propagation::Stop;
      }

      glib::Propagation::Proceed
   });
   cards.add_controller(keys);
   let body = gtk::Box::builder()
      .orientation(gtk::Orientation::Vertical)
      .spacing(SPACING)
      .valign(gtk::Align::Center)
      .margin_top(SPACING)
      .margin_bottom(SPACING)
      .margin_start(SPACING)
      .margin_end(SPACING)
      .build();
   body.append(&title);
   body.append(&text);
   body.append(&cards);
   body.append(&button);
   let clamp = adw::Clamp::builder()
      .maximum_size(PAGE_WIDTH)
      .child(&body)
      .build();
   let scroller = gtk::ScrolledWindow::builder()
      .hscrollbar_policy(gtk::PolicyType::Never)
      .child(&clamp)
      .build();
   let page = adw::ToolbarView::new();
   let header = adw::HeaderBar::builder()
      .title_widget(&adw::WindowTitle::new("", ""))
      .build();
   page.add_top_bar(&header);
   page.set_content(Some(&scroller));

   // The keys begin at the card that is chosen already.
   if let Some(card) = first {
      card.set_active(true);
      card.connect_map(|card| {
         card.grab_focus();
      });
   }

   page
}

fn card(choice: &Choice) -> gtk::ToggleButton {
   let drawing = gtk::DrawingArea::builder()
      .content_width(DRAWING.0)
      .content_height(DRAWING.1)
      .build();
   let view = choice.view;
   drawing.set_draw_func(move |area, pen, width, height| {
      // A drawing that fails stays empty.
      let _ = draw(area, pen, view, f64::from(width), f64::from(height));
   });
   let name = gtk::Label::builder()
      .label(choice.name)
      .css_classes(["heading"])
      .build();
   let text = gtk::Label::builder()
      .label(choice.text)
      .wrap(true)
      .max_width_chars(CARD_LETTERS)
      .justify(gtk::Justification::Center)
      .css_classes(["dimmed"])
      .build();
   let body = gtk::Box::builder()
      .orientation(gtk::Orientation::Vertical)
      .spacing(CARD_SPACING)
      .margin_top(CARD_MARGIN)
      .margin_bottom(CARD_MARGIN)
      .margin_start(CARD_MARGIN)
      .margin_end(CARD_MARGIN)
      .build();
   body.append(&drawing);
   body.append(&name);
   body.append(&text);
   gtk::ToggleButton::builder()
      .child(&body)
      .css_classes(["card", "view-card"])
      .build()
}

/// A part of a drawing: its place and size as shares of the drawing's, and how strong it is.
type Part = (f64, f64, f64, f64, Shade);

/// What a part is drawn with.
#[derive(Clone, Copy)]
enum Shade {
   /// Behind other parts.
   Area,
   /// A line of text or a control.
   Line,
   /// What is chosen.
   Chosen,
}

/// The navigation list, the header, the page's list and its fields.
const NATIVE: [Part; 13] = [
   (0.0, 0.0, 0.27, 1.0, Shade::Area),
   (0.05, 0.07, 0.14, 0.05, Shade::Line),
   (0.03, 0.2, 0.21, 0.1, Shade::Chosen),
   (0.05, 0.36, 0.15, 0.05, Shade::Line),
   (0.05, 0.48, 0.17, 0.05, Shade::Line),
   (0.05, 0.6, 0.12, 0.05, Shade::Line),
   (0.54, 0.07, 0.2, 0.05, Shade::Line),
   (0.35, 0.22, 0.57, 0.3, Shade::Area),
   (0.38, 0.28, 0.2, 0.05, Shade::Line),
   (0.38, 0.42, 0.15, 0.05, Shade::Line),
   (0.35, 0.6, 0.57, 0.3, Shade::Area),
   (0.38, 0.66, 0.17, 0.05, Shade::Line),
   (0.38, 0.8, 0.22, 0.05, Shade::Line),
];

/// The pages on the header, the tabs below it, and three panes beside each other.
const PYTHON: [Part; 14] = [
   (0.03, 0.05, 0.04, 0.06, Shade::Line),
   (0.09, 0.05, 0.04, 0.06, Shade::Line),
   (0.24, 0.05, 0.12, 0.06, Shade::Chosen),
   (0.39, 0.05, 0.12, 0.06, Shade::Line),
   (0.54, 0.05, 0.12, 0.06, Shade::Line),
   (0.69, 0.05, 0.12, 0.06, Shade::Line),
   (0.3, 0.17, 0.4, 0.06, Shade::Area),
   (0.03, 0.29, 0.22, 0.65, Shade::Area),
   (0.28, 0.29, 0.44, 0.65, Shade::Area),
   (0.75, 0.29, 0.22, 0.65, Shade::Area),
   (0.05, 0.35, 0.14, 0.05, Shade::Line),
   (0.05, 0.46, 0.16, 0.05, Shade::Line),
   (0.77, 0.35, 0.16, 0.05, Shade::Line),
   (0.77, 0.46, 0.12, 0.05, Shade::Line),
];

/// How strong the text's color is in an area, a line and the window's frame.
const AREA_STRENGTH: f64 = 0.08;
const LINE_STRENGTH: f64 = 0.35;
const FRAME_STRENGTH: f64 = 0.2;

/// Roundness of the window and of its parts, pixels.
const WINDOW_CORNER: f64 = 8.0;
const PART_CORNER: f64 = 3.0;

/// Half a line's width: lines are sharp in the middle of a pixel.
const HALF: f64 = 0.5;

/// Draws a view as a small window in the colors of the theme.
fn draw(
   area: &gtk::DrawingArea,
   pen: &cairo::Context,
   view: View,
   w: f64,
   h: f64,
) -> Result<(), cairo::Error> {
   let text = area.color();
   let accent = adw::StyleManager::default().accent_color_rgba();
   let parts: &[Part] = match view {
      View::Native => &NATIVE,
      View::Python => &PYTHON,
   };
   let color = |strength: f64| {
      pen.set_source_rgba(
         f64::from(text.red()),
         f64::from(text.green()),
         f64::from(text.blue()),
         strength,
      );
   };
   rounded(pen, (HALF, HALF, w - 1.0, h - 1.0), WINDOW_CORNER);
   pen.clip();

   for &(x, y, width, height, shade) in parts {
      match shade {
         Shade::Area => color(AREA_STRENGTH),
         Shade::Line => color(LINE_STRENGTH),
         Shade::Chosen => pen.set_source_rgb(
            f64::from(accent.red()),
            f64::from(accent.green()),
            f64::from(accent.blue()),
         ),
      }

      rounded(pen, (x * w, y * h, width * w, height * h), PART_CORNER);
      pen.fill()?;
   }

   pen.reset_clip();
   pen.set_line_width(1.0);
   color(FRAME_STRENGTH);
   rounded(pen, (HALF, HALF, w - 1.0, h - 1.0), WINDOW_CORNER);
   pen.stroke()
}

/// A rectangle with round corners: its place and its size.
fn rounded(pen: &cairo::Context, (x, y, w, h): (f64, f64, f64, f64), corner: f64) {
   use std::f64::consts::{FRAC_PI_2, PI};
   pen.new_sub_path();
   pen.arc(x + w - corner, y + corner, corner, -FRAC_PI_2, 0.0);
   pen.arc(x + w - corner, y + h - corner, corner, 0.0, FRAC_PI_2);
   pen.arc(x + corner, y + h - corner, corner, FRAC_PI_2, PI);
   pen.arc(x + corner, y + corner, corner, PI, PI + FRAC_PI_2);
   pen.close_path();
}
