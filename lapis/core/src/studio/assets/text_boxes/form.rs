//! The form of the text boxes panel.

use super::*;

impl TextBoxesPanel {
   pub(super) fn list_pane(&self) -> Element {
      let session = &self.desk.session;
      let data = session.document.data();
      let mut elements = vec![
         Element::heading("styles_heading", "Styles (text_box assets)"),
         asset_list("styles", self.key.as_deref(), &boxes::keys(&data), session),
         buttons(
            "style_buttons",
            [
               ("new", "Add...", ""),
               ("copy", "Copy...", ""),
               ("rename", "Rename...", ""),
               ("remove", "Remove", ""),
            ],
         ),
      ];
      let old = boxes::legacy_styles(&data).len();

      if old > 0 {
         elements.push(Element::button(
            "migrate",
            format!("Make {old} editor-data styles assets"),
            "Older studios kept styles as the manifest's editor data; the engine now reads text_box assets",
         ));
      }

      Element::group(Kind::Column, "list_pane", elements)
   }

   pub(super) fn fonts_section(&self, style: &Json) -> Element {
      let mut numbered = control_fonts(style);
      numbered.sort();
      let rows = numbered
         .into_iter()
         .map(|(number, font)| Row::new(number.to_string(), [number.to_string(), font]));
      let columns = ["Control", "Font"].map(|title| (title, Default::default()));
      let last = MAX_CONTROL_FONTS as i64 - 1;
      let row = vec![
         Element::number("control_number", "", self.control_number, 0, last),
         choice_of("control_font", "", &self.control_font, self.fonts.iter().cloned()).growing(),
         Element::button("control_set", "Set", ""),
         Element::button("control_remove", "Remove", ""),
      ];
      Element::section(
         "control_fonts",
         "Font control fonts (the text's {font:n} draws in font n)",
         true,
         vec![
            Element::table("controls", &self.control_chosen, columns, rows.collect()),
            Element::group(Kind::Row, "control_row", row),
         ],
      )
   }

   pub(super) fn fields_section(&self, group: FieldGroup, style: &Json, limits: &Limits) -> Element {
      let title = match group {
         FieldGroup::Window => "Window (window::Config)",
         FieldGroup::Frame => "Frame (window::Frame)",
      };
      let fields = box_fields::fields();
      let elements: Vec<Element> = fields
         .iter()
         .filter(|field| field.group == group)
         .map(|field| {
            let value = box_fields::value(style, group, field.name);
            setting(field, limits)
               .element(&value, self.style.is_some())
               .growing()
         })
         .collect();
      let rows = elements.chunks(FIELDS_PER_ROW).enumerate();
      let rows = rows
         .map(|(row, fields)| Element::group(Kind::Row, format!("{}_{row}", group.key()), fields.to_vec()));
      Element::section(format!("{}_section", group.key()), title, true, rows.collect())
   }

   pub(super) fn colors(&self, style: &Json) -> Vec<Element> {
      let is_there = self.style.is_some();
      let mut bank = color_rows("bank", &box_fields::pens(style), |_| is_there);
      bank.push(
         Element::check(
            "stored",
            "Stored in the style (palette: the game loads these colours)",
            box_fields::stored_palette(style).is_some(),
         )
         .when(is_there),
      );
      let is_own = box_fields::frame_palette(style).is_some();
      let mut frame = color_rows("frame_bank", &box_fields::frame_pens(style), |entry| {
         is_own && entry > 0
      });
      frame.push(Element::check("frame_own", "Own colours (frame palette)", is_own).when(is_there));
      let entries = self.frame_entries();
      let last = BANK_COLORS as i64 - 1;
      let old_image = box_fields::preview_data(style)
         .and_then(|preview| preview.get("frame_image"))
         .filter(|image| image.is_true());
      let hint = match old_image {
         Some(image) => format!("(preview picture {})", plain(image)),
         None => "generated from the two entries".to_string(),
      };
      let image_tip = "frame.image: a 24x24 palette PNG of the nine frame parts in reading order, relative to the \
                       manifest (the game loads it into the frame's tiles)";
      let art = vec![
         Element::number("line.0", "Frame art lines (outer, inner)", entries[0], 0, last).when(is_there),
         Element::number("line.1", "", entries[1], 0, last).when(is_there),
         Element::line(
            "frame_image",
            "Frame image",
            box_fields::frame_image(style).unwrap_or_default(),
         )
         .with_tip(image_tip)
         .with_hint(hint)
         .when(is_there)
         .growing(),
      ];
      vec![
         Element::section(
            "bank_section",
            "Bank colours (palette bank entries; entry 0 is the backdrop)",
            true,
            bank,
         ),
         Element::group(Kind::Row, "frame_art", art),
         Element::section(
            "frame_bank_section",
            "Frame bank colours (frame palette; off: the window's)",
            true,
            frame,
         ),
      ]
   }

   pub(super) fn arrow_section(&self, style: &Json) -> Element {
      let arrow = box_fields::arrow_image(style);
      let number = |name: &str| arrow.and_then(|arrow| arrow.integer(name)).unwrap_or(0);
      let steps: Vec<String> = arrow
         .map_or(&[][..], |arrow| arrow.entries("steps"))
         .iter()
         .map(plain)
         .collect();
      let image = arrow.and_then(|arrow| arrow.text("image")).unwrap_or_default();
      let last = MAX_ARROW_ROWS as i64;
      let has_arrow = arrow.is_some();
      Element::section(
         "arrow_section",
         "Arrow image (window arrow_image: the prompt arrow steps through an image's rows)",
         true,
         vec![
            Element::group(
               Kind::Row,
               "arrow_row",
               vec![
                  Element::line("arrow.image", "Image", image)
                     .with_tip(
                        "An 8-pixel-wide palette PNG relative to the manifest; its indices are the bank's entries, 0 \
                         shows the window's background",
                     )
                     .with_hint("(none: the arrow glyph blinks)")
                     .when(self.style.is_some())
                     .growing(),
                  Element::button("arrow.none", "None", "No arrow image (the glyph blinks)").when(has_arrow),
               ],
            ),
            Element::group(
               Kind::Row,
               "arrow_numbers",
               vec![
                  Element::number("arrow.height", "Height", number("height"), 0, last)
                     .lowest_as("(the image's)")
                     .when(has_arrow),
                  Element::number("arrow.delay", "Delay", number("delay"), 0, last)
                     .with_tip("Frames between two steps (the first step shows at once)")
                     .when(has_arrow),
                  Element::line("arrow.steps", "Steps", steps.join(", "))
                     .with_tip("The image row each step shows first, comma-separated (e.g. 0, 1, 2, 1)")
                     .with_hint("0")
                     .when(has_arrow)
                     .growing(),
               ],
            ),
            picture("arrow"),
         ],
      )
   }

   pub(super) fn style_pane(&self) -> Element {
      let nothing = Json::object([]);
      let style = self.style.as_ref().unwrap_or(&nothing);
      let fonts = std::iter::once(String::new()).chain(self.fonts.iter().cloned());
      let font = style.text("font").unwrap_or_default();
      let mut elements = vec![
         choice_of("font", "Font", font, fonts).when(self.style.is_some()),
         self.fonts_section(style),
      ];

      if let Some(limits) = &self.limits {
         for group in FieldGroup::ALL {
            elements.push(self.fields_section(group, style, limits));
         }
      }

      elements.extend(self.colors(style));
      elements.push(self.arrow_section(style));
      let checks = self.checks.join("\n");
      let is_wrong = self.checks.iter().any(|check| check.starts_with(ERROR_MARK));
      elements.push(state("checks", is_wrong.then_some(&checks), &checks));
      let path_key = |path: &PathBuf| path.to_string_lossy().into_owned();
      let tables = self.desk.session.table_refs();
      let tables = tables.iter().map(|table| {
         let label = if table.language.is_empty() {
            table.label.clone()
         } else {
            format!("{} [{}]", table.label, table.language)
         };
         (path_key(&table.path), label)
      });
      let chosen = self.table.as_ref().map(path_key).unwrap_or_default();
      elements.push(Element::group(
         Kind::Row,
         "table_row",
         vec![
            Element::choice("table", "Table", chosen, tables).growing(),
            Element::button(
               "apply",
               "Apply to table",
               "The table's box gets this style's width (less the left margin) and lines",
            )
            .when(self.style.is_some() && self.table.is_some()),
         ],
      ));
      Element::group(Kind::Scroll, "style_pane", elements)
   }

   pub(super) fn preview_pane(&self) -> Element {
      let session = &self.desk.session;
      let table = self.table.as_ref().and_then(|path| session.table(path).ok());
      let keys = table.map(|table| tables::rows(&table.data())).unwrap_or_default();
      let keys = std::iter::once(SAMPLE_TEXT.to_string()).chain(keys.into_iter().map(|row| row.key));
      let policies = KeyPolicy::WORDS.map(|(word, _)| word);
      let waits = self.waits().len() as i64;
      let summary = match (&self.typed, &self.style) {
         (_, None) => String::new(),
         (Some(typed), _) => typed.run.describe(),
         (None, _) => "No text to type (a font and a text are needed).".to_string(),
      };
      let bar = vec![
         Element::line("text", "Text", &self.text).suggesting(keys).growing(),
         choice_of("key_policy", "Keys", self.keys.word(), policies).with_tip(
            "none: no key (the text stops at its first wait); advance: a press at each wait; hold: Accept held (a \
             press while it types, then held: the speed-up)",
         ),
         Element::number("wait", "Wait", self.wait, 0, waits - 1).in_unit(format!(" of {waits}")),
      ];
      Element::group(
         Kind::Scroll,
         "preview_pane",
         vec![
            Element::group(Kind::Row, "text_row", bar),
            self.bar.form(BAR),
            Element::text("summary", summary),
            picture("preview"),
         ],
      )
   }
}
