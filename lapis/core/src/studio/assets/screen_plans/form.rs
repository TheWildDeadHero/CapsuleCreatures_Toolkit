//! What the Screen plans panel shows.

use super::*;

/// What the user reads for a list.
fn section_title(section: Section) -> &'static str {
   match section {
      Section::Layers => "Layers",
      Section::Palettes => "Palettes",
      Section::Windows => "Windows",
      Section::Sheets => "Sprite sheets",
      Section::Sprites => "Sprites",
   }
}

/// An item in one line.
fn item_label(item: Item) -> String {
   let part = |key: &str| plain(&item.value(key));

   match item.section {
      Section::Layers => {
         let assets = ["tiles", "tilemap"].map(|key| item.asset(key).unwrap_or_default());
         let assets: Vec<&str> = assets.into_iter().filter(|key| !key.is_empty()).collect();
         let later = if item.is_on("later") { " (later)" } else { "" };
         let place = format!(
            "BG{}{later}: char {}, screen {}",
            part("bg"),
            part("char_block"),
            part("screen_block")
         );

         if assets.is_empty() {
            place
         } else {
            format!("{place}  {}", assets.join(" "))
         }
      }
      Section::Palettes => {
         let place = if item.text("target") == "obj" {
            format!("OBJ tag {}", part("tag"))
         } else {
            format!("BG bank {}", part("bank"))
         };
         let palette = item.asset("palette").filter(|key| !key.is_empty());
         format!("{} -> {place}", palette.unwrap_or(NO_ASSET))
      }
      Section::Windows => {
         let storage = window_storage(item);
         format!(
            "{}: BG{} {}x{} at {},{}, {} tiles {} B",
            part("name"),
            part("bg"),
            part("w"),
            part("h"),
            part("x"),
            part("y"),
            storage.tiles(),
            storage.bytes()
         )
      }
      Section::Sheets => {
         let tiles = item.asset("tiles").filter(|key| !key.is_empty());
         let what = tiles.map_or_else(|| format!("{} reserved tiles", part("reserve")), str::to_string);
         format!("tag {}: {what}", part("tag"))
      }
      Section::Sprites => format!(
         "{}: sheet {} at {},{}",
         part("name"),
         part("sheet"),
         part("x"),
         part("y")
      ),
   }
}

/// A file as the choice of plans shows it: from the manifest's folder on when it is in it.
fn shown_path(path: &Path, folder: &Path) -> String {
   let path = resolved(path);
   let folder = resolved(folder);
   let shown = path.strip_prefix(&folder).unwrap_or(&path);
   shown.to_string_lossy().replace('\\', "/")
}

fn transitions_table(data: &Json) -> Element {
   let presets: Vec<&str> = PRESETS.iter().map(|(name, _)| *name).collect();
   let tip = format!(
      "A preset ({}) or a fade object, e.g. {{\"mask\": \"bg\", \"delay\": 1, \"from\": 0, \"to\": 16, \"color\": \
       \"#f8f8f8\"}}",
      presets.join(", ")
   );
   let rows = TRANSITIONS.map(|moment| {
      let value = fades::transition(data, moment);
      let text = value
         .as_text()
         .map_or_else(|| format_flat(&value), str::to_string);
      Row::new(moment, [moment.to_string(), text])
   });
   let columns = [("Transition", CellForm::Text), ("Value", CellForm::Edit)];
   Element::table("transitions", "", columns, rows.to_vec()).with_tip(tip)
}

fn field_element(field: &Field, item: Item, manifest: Option<&Document>) -> Element {
   let id = format!("field.{}", field.key);
   let value = plain(&item.value(field.key));
   let element = match &field.kind {
      FieldKind::Number { low, high, .. } => {
         let number = item.number(field.key).clamp(*low, *high);
         Element::number(id, field.key, number, *low, *high)
      }
      FieldKind::Switch { .. } => Element::check(id, field.key, item.is_on(field.key)),
      FieldKind::Name { .. } => Element::line(id, field.key, value),
      FieldKind::Asset(kind) => {
         let current = item.asset(field.key).unwrap_or_default();
         let keys = manifest.map_or_else(Vec::new, |manifest| graphics::keys(&manifest.data(), *kind));
         let is_missing = !current.is_empty() && !keys.iter().any(|key| key == current);
         let missing = is_missing.then(|| (current.to_string(), format!("{current} (missing)")));
         let none = std::iter::once((String::new(), NO_ASSET.to_string()));
         let keys = keys.into_iter().map(|key| (key.clone(), key));
         Element::choice(id, field.key, current, none.chain(keys).chain(missing))
      }
      FieldKind::Target | FieldKind::Word { .. } => {
         let words = field.words().unwrap_or_default();
         let words = words.into_iter().map(|word| (word.clone(), word));
         Element::choice(id, field.key, value, words)
      }
   };
   element.with_tip(field.description)
}

impl ScreenPlansPanel {
   pub(super) fn top_bar(&self) -> Element {
      let folder = self.desk.session.document.folder();
      let path_key = |path: &Path| path.to_string_lossy().into_owned();
      let mut files = self.files.clone();
      let chosen = self.plan.as_ref().map(|plan| resolved(plan.path()));

      if let Some(path) = chosen.as_ref().filter(|path| !files.contains(path)) {
         files.push(path.clone());
      }

      let options = files
         .iter()
         .map(|path| (path_key(path), shown_path(path, folder)));
      let chosen = chosen.as_deref().map(path_key).unwrap_or_default();
      let export_tip = "A header with the plan's tables (layers::Plan, Step, Transition, places and tags)";
      Element::group(
         Kind::Row,
         "plan_bar",
         vec![
            Element::choice("plan", "Plan", chosen, options).growing(),
            Element::button("new", "New plan...", "A plan in the manifest's screens/ folder"),
            Element::button("open", "Open...", "A plan file anywhere"),
            Element::button("export", "Export C++...", export_tip).when(self.plan.is_some()),
         ],
      )
   }

   pub(super) fn tree(&self, data: &Json) -> Element {
      let mut rows = Vec::new();

      for section in Section::ALL {
         rows.push(Row::new(tree_key(section, None), [section_title(section)]).grouping(true));
         let items = items(data, section).enumerate();
         rows
            .extend(items.map(|(i, item)| Row::new(tree_key(section, Some(i)), [item_label(item)]).below(1)));
      }

      Element::rows("tree", tree_key(self.section, self.index), rows).growing()
   }

   pub(super) fn plan_pane(&self) -> Element {
      let Some(plan) = &self.plan else {
         let note = Element::note("no_plan", "Make a plan or open one.");
         return Element::group(Kind::Column, "plan_pane", vec![note]);
      };
      let data = plan.data();
      let mode = data.integer("mode").unwrap_or(0);
      let mode_tip = "0: four text layers; 1: BG0-BG1 text, BG2 affine; 2: BG2-BG3 affine";
      let name = data.get("name").map(plain).unwrap_or_default();
      let (tiles, bytes) = windows_storage(&data);
      let windows = items(&data, Section::Windows).count();
      let storage = format!("Window buffers: {windows} window(s), {tiles} tiles, {bytes} bytes");
      let storage_tip = "Tiles the screen gives its windows (window::attach(): a TileBuffer<W, H> each, in its \
                         arena block)";
      let steps = plans::steps_of(&data).unwrap_or_default().join(", ");
      Element::group(
         Kind::Column,
         "plan_pane",
         vec![
            Element::line("name", "Name", name).with_tip("snake_case: the export's namespace (NAME_screen)"),
            Element::number("mode", "Mode", mode, 0, MODES - 1).with_tip(mode_tip),
            self.tree(&data),
            buttons(
               "item_buttons",
               [
                  ("add", "Add", "An item in the chosen section"),
                  ("remove", "Remove", ""),
                  ("up", "Up", ""),
                  ("down", "Down", ""),
               ],
            ),
            Element::text("storage", storage).with_tip(storage_tip),
            Element::line("steps", "Frame steps", steps)
               .with_tip("The screen's frame order: screen::Step words (tasks, animate, build_oam ...)"),
            transitions_table(&data),
            self.exit_row(&data),
         ],
      )
   }

   fn exit_row(&self, data: &Json) -> Element {
      let exit = exit_of(data);
      let own = data.get("name");
      let next = self.files.iter().filter_map(|path| {
         let plan = json::load(path).ok()?;
         let name = plan.text("name")?;
         (own.and_then(Json::as_text) != Some(name)).then(|| name.to_string())
      });
      let call_tip = "close(): the out fade, then it leaves; close_now(): it faded itself and leaves at the end of \
                      the frame; replace() / replace_now(): the same, then the next screen";
      let calls = EXIT_CALLS.map(|call| (call, format!("{call}()")));
      Element::group(
         Kind::Row,
         "exit_row",
         vec![
            Element::choice("exit_call", "Exit", &exit.call, calls).with_tip(call_tip),
            Element::line("exit_next", "next", &exit.next)
               .suggesting(next)
               .with_tip("The next screen's plan name (replace / replace_now)")
               .when(exit.is_replaced())
               .growing(),
         ],
      )
   }

   pub(super) fn item_pane(&self) -> Element {
      let title = section_title(self.section);
      let data = self.plan.as_ref().map(|plan| plan.data());
      let item = data
         .as_ref()
         .and_then(|data| items(data, self.section).nth(self.index?));
      let Some((item, index)) = item.zip(self.index) else {
         let text = format!("{title}: choose an item, or Add one");
         return Element::group(
            Kind::Column,
            "item_pane",
            vec![Element::heading("item_title", text)],
         );
      };
      let manifest = self.manifest();
      let mut elements = vec![Element::heading("item_title", format!("{title} {index}"))];
      let fields = self.section.fields().iter();
      elements.extend(fields.map(|field| field_element(field, item, manifest.as_deref())));
      Element::group(Kind::Scroll, "item_pane", elements)
   }

   pub(super) fn preview_pane(&self) -> Element {
      let moments = TRANSITIONS.map(|moment| (moment, moment));
      let moments = std::iter::once(("", NO_FADE)).chain(moments);
      let options = vec![
         Element::check("later", "later templates (layers::init())", self.with_later),
         Element::check("guides", "guides", self.has_guides).with_tip("Window outlines and sprite boxes"),
      ];
      let problems = self.report.problems.iter().enumerate().map(|(i, problem)| {
         let tone = match problem.split(|c: char| !c.is_alphabetic()).next() {
            Some("error") => Tone::Problem,
            Some("warning") => Tone::Warning,
            _ => Tone::Plain,
         };
         Row::new(i.to_string(), [problem.as_str()]).toned(tone)
      });
      let mut elements = vec![
         Element::group(Kind::Row, "view_options", options),
         Element::choice("fade", "Transition", self.fade.unwrap_or_default(), moments),
      ];

      if self.calls > 0 {
         elements.push(self.bar.form(CALLS));
      }

      elements.extend([
         Element::text("call_text", &self.call_text),
         picture("preview"),
         Element::section(
            "problems_section",
            "Problems",
            true,
            vec![Element::rows("problems", "", problems.collect())],
         ),
         Element::section(
            "memory_section",
            "Video memory",
            false,
            vec![Element::text("memory", &self.report.memory)],
         ),
         Element::section(
            "exit_section",
            "Exit timing",
            false,
            vec![Element::text("exit_frames", &self.report.exit)],
         ),
      ]);
      Element::group(Kind::Scroll, "preview_pane", elements)
   }
}
