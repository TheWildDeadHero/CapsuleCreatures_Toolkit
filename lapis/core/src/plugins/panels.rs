//! Native panels of plugins: what the Python side says they show and what it says they changed. The questions and
//! answers are described in the Python editor's `plugins/native_remote.py`.

use super::connectors::loading::sources_of;
use super::python::{self, Failure};
use super::registry::{Panel, Registry, texts};
use crate::documents::DocumentRef;
use crate::error::Outcome;
use crate::json::Json;

/// A file as a change left it.
#[derive(Clone, Debug)]
pub struct ChangedFile {
   /// The file.
   pub path: String,
   /// Its schema.
   pub schema: String,
   /// Its data.
   pub data: Json,
}

/// One undo step of a panel.
#[derive(Clone, Debug)]
pub struct PanelStep {
   /// What Undo calls it.
   pub label: String,
   /// The files it changed.
   pub files: Vec<ChangedFile>,
}

/// What a panel answers.
#[derive(Clone, Debug)]
pub struct PanelAnswer {
   /// Its form, as the Python editor's `plugins/native.py` describes it. The Python side has checked it.
   pub form: Json,
   /// What it changed, in order.
   pub steps: Vec<PanelStep>,
   /// The changes that were refused: what they are called, and why.
   pub problems: Vec<(String, String)>,
   /// Lines for the status bar.
   pub status: Vec<String>,
   /// The files it works on, with their schemas.
   pub opened: Vec<(String, String)>,
}

/// An array of two texts.
fn pair(own: &Json) -> Option<(String, String)> {
   match own.as_array()?.as_slice() {
      [Json::Text(first), Json::Text(second)] => Some((first.clone(), second.clone())),
      _ => None,
   }
}

fn changed_file(own: &Json) -> Option<ChangedFile> {
   match own.as_array()?.as_slice() {
      [Json::Text(path), Json::Text(schema), data] => Some(ChangedFile {
         path: path.clone(),
         schema: schema.clone(),
         data: data.clone(),
      }),
      _ => None,
   }
}

fn step(own: &Json) -> Option<PanelStep> {
   match own.as_array()?.as_slice() {
      [Json::Text(label), Json::Array(files)] => Some(PanelStep {
         label: label.clone(),
         files: files.iter().filter_map(changed_file).collect(),
      }),
      _ => None,
   }
}

impl Registry {
   /// Asks a native panel for its form, after what the user did with it. `view` is a number of its own for each panel
   /// on screen: the Python side keeps what each remembers. Only data of manifests is told, so the documents may hold
   /// others, such as source texts.
   pub fn panel(
      &self,
      panel: &Panel,
      view: u64,
      event: Option<Json>,
      documents: &[DocumentRef],
   ) -> Outcome<PanelAnswer> {
      let manifests = documents
         .iter()
         .filter(|document| document.data().as_object().is_some());
      let question = self.question(&[
         ("part", panel.part.name().into()),
         ("panel", panel.id.as_str().into()),
         ("view", i64::try_from(view).unwrap_or_default().into()),
         ("event", event.unwrap_or(Json::Null)),
         ("sources", sources_of(manifests)),
      ]);
      let answer = python::ask("panel", question).map_err(Failure::problem)?;
      Ok(PanelAnswer {
         form: answer.get("form").cloned().unwrap_or(Json::Null),
         steps: answer.entries("steps").iter().filter_map(step).collect(),
         problems: answer.entries("problems").iter().filter_map(pair).collect(),
         status: texts(&answer, "status"),
         opened: answer.entries("opened").iter().filter_map(pair).collect(),
      })
   }
}
