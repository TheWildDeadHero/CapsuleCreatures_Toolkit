//! Plays the core's sounds with GStreamer.

use std::cell::RefCell;

use gstreamer as gst;
use gstreamer::bus::BusWatchGuard;
use gstreamer::prelude::*;
use gstreamer_app::AppSrc;
use gtk::glib;
use studio_core::studio::{Sound, SoundChange};

/// The name of the element that takes the samples.
const SOURCE: &str = "samples";

/// What plays, and what listens to its messages.
struct Playing {
   pipeline: gst::Element,
   _watch: Option<BusWatchGuard>,
}

/// Plays one sound at a time on the desktop's output.
#[derive(Default)]
pub struct Player {
   playing: RefCell<Option<Playing>>,
}

impl Drop for Player {
   fn drop(&mut self) {
      self.stop();
   }
}

impl Player {
   /// Plays a sound instead of what plays now, or stops. `failed` takes the reason when nothing can be heard.
   pub fn change(&self, change: &SoundChange, failed: impl Fn(String) + 'static) {
      self.stop();

      if let SoundChange::Play(sound) = change {
         match start(sound) {
            Ok(pipeline) => {
               let watch = pipeline.bus().and_then(|bus| listen(&bus, failed).ok());
               self.playing.replace(Some(Playing {
                  pipeline,
                  _watch: watch,
               }));
            }
            Err(problem) => failed(problem.to_string()),
         }
      }
   }

   fn stop(&self) {
      if let Some(playing) = self.playing.take() {
         let _ = playing.pipeline.set_state(gst::State::Null);
      }
   }
}

/// Tells the first problem of a pipeline that keeps its sound from being heard.
fn listen(bus: &gst::Bus, failed: impl Fn(String) + 'static) -> Result<BusWatchGuard, glib::BoolError> {
   bus.add_watch_local(move |_, message| match message.view() {
      gst::MessageView::Error(error) => {
         failed(error.error().to_string());
         glib::ControlFlow::Break
      }
      // Without an output the samples go nowhere, which is told as a warning.
      gst::MessageView::Warning(warning) if warning.error().is::<gst::ResourceError>() => {
         failed(warning.error().to_string());
         glib::ControlFlow::Break
      }
      _ => glib::ControlFlow::Continue,
   })
}

/// The error a pipeline that did not start left, in words for the user.
fn reason(pipeline: &gst::Element) -> Option<String> {
   let message = pipeline.bus()?.pop_filtered(&[gst::MessageType::Error])?;
   match message.view() {
      gst::MessageView::Error(error) => Some(error.error().to_string()),
      _ => None,
   }
}

fn start(sound: &Sound) -> Result<gst::Element, Box<dyn std::error::Error>> {
   gst::init()?;
   let line = format!("appsrc name={SOURCE} format=time ! audioconvert ! audioresample ! autoaudiosink");
   let pipeline = gst::parse::launch(&line)?;
   let source = pipeline
      .downcast_ref::<gst::Bin>()
      .and_then(|bin| bin.by_name(SOURCE))
      .and_then(|source| source.downcast::<AppSrc>().ok())
      .ok_or("the player has no source")?;
   let format = gst::Caps::builder("audio/x-raw")
      .field("format", "S16LE")
      .field("layout", "interleaved")
      .field("rate", i32::try_from(sound.rate)?)
      .field("channels", i32::try_from(sound.channels)?)
      .build();
   source.set_caps(Some(&format));
   let bytes: Vec<u8> = sound
      .samples
      .iter()
      .flat_map(|sample| sample.to_le_bytes())
      .collect();
   source.push_buffer(gst::Buffer::from_slice(bytes))?;
   source.end_of_stream()?;

   if let Err(problem) = pipeline.set_state(gst::State::Playing) {
      let text = reason(&pipeline).unwrap_or_else(|| problem.to_string());
      let _ = pipeline.set_state(gst::State::Null);
      return Err(text.into());
   }

   Ok(pipeline)
}
