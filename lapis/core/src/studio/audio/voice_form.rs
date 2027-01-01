//! The fields of a voice, by its kind.

use super::desk::{choice_of, column};
use crate::audio::AudioManifest;
use crate::audio::voices::{FieldKind, fields_of};
use crate::compilers::audio::checks::whole_of;
use crate::compilers::audio::wav_sample::BASE_KEY;
use crate::json::Json;
use crate::studio::form::{Element, Input};

/// What the fields' ids begin with.
const FIELD: &str = "field.";

const KEY_TIP: &str = "The voice's base key (sampled: the key playing the sample at its rate; drums: the key the drum \
                       plays at)";

/// The fields of a voice.
pub fn voice_fields(audio: &AudioManifest, voice: &Json) -> Element {
   let element = |field: &crate::audio::voices::Field| {
      let (id, label) = (format!("{FIELD}{}", field.name), field.name.replace('_', " "));
      let given = voice.get(field.name);

      match field.kind {
         FieldKind::Number(first, last) => {
            let is_key = field.name == "key";
            let usual = if is_key { BASE_KEY } else { 0 };
            let value = whole_of(given).unwrap_or(usual);
            Element::number(id, label, value, first, last).with_tip(if is_key { KEY_TIP } else { "" })
         }
         FieldKind::Switch => Element::check(id, label, given.is_some_and(Json::is_true)),
         FieldKind::Key(kind) => {
            let value = given.and_then(Json::as_text).unwrap_or_default();
            choice_of(&id, &label, value, audio.keys(kind))
         }
      }
   };
   let kind = voice.text("kind").unwrap_or_default();
   column("fields", fields_of(kind).iter().map(element).collect())
}

/// The field of a voice an input is for, and its new value.
pub fn field_input(voice: &Json, id: &str, input: &Input) -> Option<(&'static str, Json)> {
   let name = id.strip_prefix(FIELD)?;
   let field = fields_of(voice.text("kind")?)
      .iter()
      .find(|field| field.name == name)?;
   let value = match field.kind {
      FieldKind::Number(..) => input.number()?.into(),
      FieldKind::Switch => input.flag().into(),
      FieldKind::Key(_) => input.text()?.into(),
   };
   (voice.get(field.name) != Some(&value)).then_some((field.name, value))
}
