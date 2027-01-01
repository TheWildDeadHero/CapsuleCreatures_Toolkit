//! Tells the core's recorder what the user does and when the window answers, while it records (Help > Record
//! performance).

use std::cell::RefCell;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use studio_core::studio::recorder::TICK_MS;

use crate::studio::StudioRef;

/// Millihertz per hertz: how a monitor tells its rate.
const MILLI: i32 = 1000;

/// What runs while the recorder works.
struct Running {
   timer: glib::SourceId,
   events: gtk::EventControllerLegacy,
}

/// Follows the recorder of a window.
pub struct PerformanceWatch {
   studio: StudioRef,
   window: adw::ApplicationWindow,
   running: RefCell<Option<Running>>,
}

/// What the report calls an event of the user.
fn kind_of(event: &gdk::Event) -> Option<&'static str> {
   match event.event_type() {
      gdk::EventType::ButtonPress => Some("mouse press"),
      gdk::EventType::ButtonRelease => Some("mouse release"),
      gdk::EventType::MotionNotify => Some("mouse move"),
      gdk::EventType::Scroll => Some("wheel"),
      gdk::EventType::KeyPress => Some("key"),
      _ => None,
   }
}

/// What the report calls a control: its kind, and its element's name where it has one.
fn name_of(widget: &gtk::Widget) -> String {
   let kind = widget.type_().name();
   let name = widget.widget_name();

   if name.is_empty() || name == kind {
      kind.to_string()
   } else {
      format!("{kind} {name}")
   }
}

impl PerformanceWatch {
   /// A watch for a window.
   pub fn new(studio: &StudioRef, window: &adw::ApplicationWindow) -> Self {
      Self {
         studio: studio.clone(),
         window: window.clone(),
         running: RefCell::default(),
      }
   }

   /// Starts or stops with the recording.
   pub fn follow(&self) {
      let records = self.studio.read(|window| window.recorder().is_recording());
      let is_running = self.running.borrow().is_some();

      if records && !is_running {
         self.running.replace(Some(self.start()));
      } else if !records && let Some(running) = self.running.take() {
         running.timer.remove();
         self.window.remove_controller(&running.events);
      }
   }

   fn start(&self) -> Running {
      let studio = self.studio.clone();
      let timer = glib::timeout_add_local_full(
         Duration::from_millis(TICK_MS),
         glib::Priority::DEFAULT,
         move || {
            studio.read(|window| window.recorder().ticked());
            glib::ControlFlow::Continue
         },
      );
      let events = gtk::EventControllerLegacy::new();
      events.set_propagation_phase(gtk::PropagationPhase::Capture);
      let (studio, window) = (self.studio.clone(), self.window.downgrade());
      events.connect_event(move |_, event| {
         if let (Some(kind), Some(window)) = (kind_of(event), window.upgrade()) {
            let under = event
               .position()
               .and_then(|(x, y)| window.pick(x, y, gtk::PickFlags::DEFAULT));
            let control = if kind == "key" {
               gtk::prelude::GtkWindowExt::focus(&window)
            } else {
               under
            };
            let control = control.as_ref().map_or("window".to_string(), name_of);
            studio.read(|window| window.recorder().did(kind, &control));
         }

         glib::Propagation::Proceed
      });
      self.window.add_controller(events.clone());
      Running { timer, events }
   }

   /// Gives the recorder what its report tells about GTK, the monitors and the window.
   pub fn note_display(&self) {
      let display = WidgetExt::display(&self.window);
      let manager = adw::StyleManager::default();
      let mut lines = vec![
         format!(
            "GTK {}.{}.{}, libadwaita {}.{}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version(),
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
         ),
         format!(
            "display: {} ({}); dark: {}",
            display.name(),
            display.type_().name(),
            manager.is_dark()
         ),
      ];

      if let Some(renderer) = self.window.renderer() {
         lines.push(format!("renderer: {}", renderer.type_().name()));
      }

      for monitor in display.monitors().iter::<gio::glib::Object>().flatten() {
         if let Some(monitor) = monitor.downcast_ref::<gdk::Monitor>() {
            let area = monitor.geometry();
            lines.push(format!(
               "screen {}: {}x{} logical, scale {}, {} Hz",
               monitor.connector().unwrap_or_default(),
               area.width(),
               area.height(),
               monitor.scale(),
               monitor.refresh_rate() / MILLI
            ));
         }
      }

      let (w, h) = (self.window.width(), self.window.height());
      lines.push(format!("window: {w}x{h}, scale {}", self.window.scale_factor()));
      self.studio.read(|window| window.recorder().set_display(lines));
   }
}
