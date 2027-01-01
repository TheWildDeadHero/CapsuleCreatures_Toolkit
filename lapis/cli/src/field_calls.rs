//! The calls of [`crate::compiler_calls`] that check and edit a field profile.

use studio_core::json::Json;
use studio_core::project::field_profile as profile;
use studio_core::{Outcome, refuse};

/// Runs a call, or tells that it has another name.
pub fn one(name: &str, call: &Json) -> Option<Outcome<Json>> {
   match name {
      "field_check" => Some(Ok(call
         .get("profile")
         .and_then(profile::problem)
         .map_or(Json::Null, Json::from))),
      "field_edits" => Some(edits(call)),
      _ => None,
   }
}

/// Runs edits one after the other; one that is refused gives its message.
fn edits(call: &Json) -> Outcome<Json> {
   let mut data = call.get("profile").cloned().unwrap_or_default();
   let mut given = Vec::new();

   for edit in call.entries("edits") {
      // A refused edit changes nothing, as in a document.
      let mut edited = data.clone();
      let result = match one_edit(&mut edited, edit) {
         Ok(result) => {
            data = edited;
            result
         }
         Err(problem) => problem.message().into(),
      };
      given.push(Json::array([result, data.clone(), shown(&data)]));
   }

   Ok(Json::Array(given))
}

/// What a page shows of a profile.
fn shown(data: &Json) -> Json {
   let rows = |part: Option<&str>| {
      Json::array(
         profile::nodes(data, part)
            .into_iter()
            .map(|node| Json::array([Json::array(node.path), node.label.into(), node.is_group.into()])),
      )
   };
   let texts = |texts: Vec<String>| Json::array(texts);
   let hooks = |names: Vec<Option<String>>| {
      Json::array(names.into_iter().map(|name| name.map_or(Json::Null, Json::from)))
   };
   let order = profile::step_order(data);
   Json::array([
      rows(None),
      Json::array(
         profile::part_names(data)
            .iter()
            .map(|part| rows(Some(part.as_str()))),
      ),
      Json::array(
         order
            .into_iter()
            .map(|(item, hook)| Json::array([Json::from(item), hook.map_or(Json::Null, Json::from)])),
      ),
      texts(profile::no_step_on(data)),
      profile::intent(data).map_or(Json::Null, Json::from),
      profile::warp_hook(data, profile::WARP_STARTING).map_or(Json::Null, Json::from),
      hooks(
         profile::SCRIPT_HOOKS
            .map(|(key, _)| profile::script_hook(data, key))
            .to_vec(),
      ),
      hooks(
         profile::CELL_HOOKS
            .map(|(key, _)| profile::cell_hook(data, key))
            .to_vec(),
      ),
   ])
}

fn one_edit(data: &mut Json, edit: &Json) -> Outcome<Json> {
   let text = |key: &str| edit.text(key);
   let word = |key: &str| edit.text(key).unwrap_or_default();
   let number = |key: &str| edit.integer(key).unwrap_or_default();
   let is_down = number("step") > 0;
   let place = usize::try_from(number("index")).unwrap_or(usize::MAX);
   let texts = |key: &str| -> Vec<String> {
      let texts = edit.entries(key).iter().filter_map(Json::as_text);
      texts.map(str::to_string).collect()
   };
   let at: Vec<usize> = edit
      .entries("at")
      .iter()
      .filter_map(|place| usize::try_from(place.as_integer()?).ok())
      .collect();
   let part = text("part");
   let nothing = |()| Json::Null;
   let path = |path: Vec<usize>| Json::array(path);

   match word("edit") {
      "insert_item" => {
         let item = edit.get("item").cloned().unwrap_or_default();
         profile::insert_item(data, &at, item, part).map(path)
      }
      "add_branch" => profile::add_branch(data, &at, text("condition"), part).map(path),
      "set_condition" => profile::set_condition(data, &at, word("condition"), part).map(nothing),
      "remove" => profile::remove(data, &at, part).map(nothing),
      "move" => profile::move_node(data, &at, is_down, part).map(path),
      "add_part" => profile::add_part(data, word("name")).map(nothing),
      "remove_part" => profile::remove_part(data, word("name")).map(nothing),
      "set_fade_style" => profile::set_fade_style(data, text("style")).map(nothing),
      "set_fade_value" => {
         let value = edit.get("value").cloned().unwrap_or_default();
         profile::set_fade_value(data, word("key"), value).map(nothing)
      }
      "set_warp_choice" => profile::set_warp_choice(data, word("key"), word("value")).map(nothing),
      "set_warp_hooks" => {
         let names = texts("names");
         let names: Vec<&str> = names.iter().map(String::as_str).collect();
         profile::set_warp_list(data, word("key"), &names).map(nothing)
      }
      "set_warp_hook" => profile::set_warp_hook(data, word("key"), text("name")).map(nothing),
      "set_warp_starting" => profile::set_warp_hook(data, profile::WARP_STARTING, text("name")).map(nothing),
      "set_load_frames" => profile::set_load_frames(data, number("frames")).map(nothing),
      "set_load_frame_hook" => profile::set_load_frame_hook(data, number("frame"), text("name")).map(nothing),
      "set_field_runs" => profile::set_field_runs(data, number("on") != 0).map(nothing),
      "set_fade_in" => profile::set_fade_in(data, text("name"), number("step")).map(nothing),
      "add_step_item" => profile::add_step_item(data, word("item"), text("hook")).map(Json::from),
      "remove_step_item" => profile::remove_step_item(data, place).map(nothing),
      "move_step_item" => profile::move_step_item(data, place, is_down).map(Json::from),
      "set_no_step_on" => profile::set_no_step_on(data, &texts("kinds")).map(nothing),
      "set_script_hook" => profile::set_script_hook(data, word("key"), text("name")).map(nothing),
      "set_cell_hook" => profile::set_cell_hook(data, word("key"), text("name")).map(nothing),
      "set_spotters_stop" => profile::set_spotters_stop(data, number("on") != 0).map(nothing),
      "set_intent" => profile::set_intent(data, text("name")).map(nothing),
      other => refuse!("no such edit: {other}"),
   }
}
