/// @file
/// See text_box_panel.h.
#include "asset_panels/text_box_panel.h"

#include <algorithm>
#include <map>

#include "asset_panels/color_strip.h"
#include "assets/asset_list.h"
#include "assets/boxes/box_checks.h"
#include "assets/boxes/box_picture.h"
#include "assets/boxes/box_style.h"
#include "assets/boxes/box_styles.h"
#include "assets/text_box_fonts.h"
#include "compilers/assets/text_box_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 26;
constexpr float kFormWidth = 62;
constexpr float kListHeight = 5;
constexpr int kZoom = 2;
constexpr int kStripZoom = 4;
constexpr size_t kSettingsPerRow = 2;
constexpr const char* kSampleText = "The quick brown fox\\njumps over the lazy dog.";

/// What a setting means when the style leaves it out.
const std::map<std::string, std::string> kLeftOut = {{"char_block", "the layer's"}, {"arrow", "none"}};

/// What a window can use of a setting's range.
const std::map<std::string, int> kHighest = {
   {"bg", box_limits::kLayers - 1},
   {"palette_bank", box_limits::kBanks - 1},
   {"first_tile", box_limits::kLastTile},
   {"x", box_limits::kMapCells - 1},
   {"y", box_limits::kMapCells - 1},
   {"width", box_limits::kMapCells},
   {"height", box_limits::kMapCells},
};

std::string found_or(const std::map<std::string, std::string>& texts, const std::string& name,
                     const std::string& missing)
{
   auto found = texts.find(name);
   return found != texts.end() ? found->second : missing;
}

/// A bank's colors without the backdrop, as a style stores them.
std::vector<std::string> stored_colors(const TextPens& pens)
{
   std::vector<std::string> colors;
   std::transform(pens.colors.begin() + 1, pens.colors.end(), std::back_inserter(colors),
                  [](const Rgb& color) { return color.text(); });
   return colors;
}

std::vector<Rgb> colors_of(const TextPens& pens)
{
   return {pens.colors.begin(), pens.colors.end()};
}

/// A text with its line breaks written out.
std::string with_breaks(const std::string& text)
{
   constexpr std::string_view kBreak = "\\n";
   std::string made;

   for (size_t i = 0; i < text.size(); i++)
   {
      bool is_break = std::string_view(text).substr(i).starts_with(kBreak);
      made += is_break ? '\n' : text[i];
      i += is_break ? 1 : 0;
   }

   return made;
}

} // namespace

TextBoxPanel::TextBoxPanel(AssetSession& session) :
   AssetPanel(session), text_(kSampleText), bar_([this] { return picture(); })
{
   adopt(bar_);
}

const json::Object* TextBoxPanel::style() const
{
   const json::Object* found = key_.empty() ? nullptr : asset_list::find(manifest().data(), key_);
   return found != nullptr && found->text_or("kind", "") == text_box_fonts::kKind ? found : nullptr;
}

void TextBoxPanel::stop()
{
   bar_.stop();
}

void TextBoxPanel::documents_changed()
{
   texts_.emplace(session());
   key_ = kept_choice(asset_list::keys(manifest().data(), text_box_fonts::kKind), key_);
   fonts_ = text_box_fonts::known(manifest());
   const std::vector<asset_tables::TableFile>& tables = texts_->tables();

   if (std::ranges::find(tables, table_path_, &asset_tables::TableFile::path) == tables.end())
   {
      table_path_ = tables.empty() ? std::filesystem::path() : tables.front().path;
   }

   bool is_first = !run_;
   type();

   if (is_first)
   {
      show_wait();
   }
}

bool TextBoxPanel::change(const std::string& label, const std::function<void()>& edits) const
{
   return !key_.empty() && edit(label, edits);
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node TextBoxPanel::view()
{
   const json::Object* shown = style();
   Node settings = shown != nullptr ? form(*shown) : nodes::label("No style: Add one.");
   return nodes::split(true, {list_view().with({.width = kListWidth}),
                              nodes::scroll(std::move(settings)).with({.width = kFormWidth}),
                              preview().with({.fills = true})}).with({.fills = true});
}

Node TextBoxPanel::list_view()
{
   std::vector<ListEntry> entries;
   std::ranges::transform(asset_list::keys(manifest().data(), text_box_fonts::kKind), std::back_inserter(entries),
                          [this](const std::string& key) { return entry_of(key); });
   size_t old = box_styles::old_styles(manifest().data()).size();
   bool has_style = style() != nullptr;
   std::optional<Node> move;

   if (old > 0)
   {
      move = nodes::button(message("Make ", old, " editor-data styles assets"), [this] { move_old(); })
                .with({.key = "move old", .tip = "Older editors kept styles as the manifest's editor data; the engine "
                                                 "now reads text_box assets"});
   }

   return nodes::column({
      nodes::label("Styles (text_box assets)"),
      nodes::list(std::move(entries), key_, [this](const std::string& key)
      {
         key_ = key;
         control_row_ = -1;
         type_again();
      }).with({.key = kStyles, .fills = true}),
      nodes::row({nodes::button("Add...", [this] { ask_new(false); }),
                  nodes::button("Copy...", [this] { ask_new(true); }).with({.enabled = has_style})}),
      nodes::row({nodes::button("Rename...", [this] { ask_rename(); }).with({.enabled = has_style}),
                  nodes::button("Remove", [this]
                  {
                     edit("Remove text box", [this] { box_styles::remove(manifest(), key_); });
                  }).with({.enabled = has_style})}),
      move,
   });
}

Node TextBoxPanel::form(const json::Object& shown)
{
   std::vector<std::string> fonts = {""};
   fonts.insert(fonts.end(), fonts_.begin(), fonts_.end());

   return nodes::column({
      nodes::choice("Font", fonts, shown.text_or("font", ""), [this](const std::string& name)
      {
         change("Font", [&] { box_styles::set_font(manifest(), key_, name); });
      }),
      control_fonts(shown),
      settings(shown, box_settings::kWindow, "Window (window::Config)"),
      settings(shown, box_settings::kFrame, "Frame (window::Frame)"),
      window_colors(shown),
      frame_lines(shown),
      frame_colors(shown),
      arrow_view(shown),
      checks(shown),
      table_view(),
   }).with({.key = message("form ", key_)});
}

Node TextBoxPanel::control_fonts(const json::Object& shown)
{
   std::map<int, std::string> fonts = text_box_fonts::control_fonts(shown);
   std::vector<int> numbers;
   std::vector<std::vector<std::string>> rows;

   for (const auto& [number, font] : fonts)
   {
      numbers.push_back(number);
      rows.push_back({std::to_string(number), font});
   }

   bool has_row = control_row_ >= 0 && control_row_ < static_cast<int>(numbers.size());
   Node table = nodes::table({"Control", "Font"}, rows);
   auto& held = std::get<TableNode>(table.kind);
   held.selected = has_row ? control_row_ : -1;
   held.select = [this](int row)
   {
      control_row_ = row;
      refresh();
   };
   std::string picked = kept_choice(fonts_, control_font_);
   auto set = [this](int number, const std::string& font)
   {
      change("Font control", [&] { box_styles::set_control_font(manifest(), key_, number, font); });
   };

   return nodes::group("Font control fonts (the text's {font:n} draws in font n)", nodes::column({
      table.with({.key = kControlFonts, .height = kListHeight}),
      nodes::row({
         nodes::number("Font control", control_number_, 0, text_boxes::kMaxFonts - 1, [this](int64_t number)
         {
            control_number_ = static_cast<int>(number);
            refresh();
         }),
         nodes::choice("", fonts_, picked, [this](const std::string& font)
         {
            control_font_ = font;
            refresh();
         }).with({.key = "control font", .fills = true}),
         nodes::button("Set", [this, set, picked] { set(control_number_, picked); })
            .with({.key = "set control font", .enabled = !picked.empty()}),
         nodes::button("Remove", [this, set, numbers] { set(numbers.at(static_cast<size_t>(control_row_)), ""); })
            .with({.key = "remove control font", .enabled = has_row}),
      }),
   }));
}

Node TextBoxPanel::settings(const json::Object& shown, const std::string& group, const std::string& title) const
{
   std::map<std::string, std::string> remarks = box_settings::remarks(session().engine(), group);
   std::vector<Node> fields;

   for (const BoxSetting& setting : box_settings::all())
   {
      if (setting.group == group)
      {
         fields.push_back(field(shown, setting, found_or(remarks, setting.name, "")));
      }
   }

   return nodes::group(title, nodes::rows(fields, kSettingsPerRow));
}

Node TextBoxPanel::field(const json::Object& shown, const BoxSetting& setting, const std::string& remark) const
{
   std::string id = message(setting.group, " ", setting.name);
   std::string tip = message(setting.group, ".", setting.name, remark.empty() ? "" : ": ", remark);
   json::Value value = box_style::value(shown, setting.group, setting.name);
   auto set = [this, id, group = setting.group, name = setting.name, value](const json::Value& given)
   {
      if (given != value)
      {
         change(id, [&] { box_styles::set_value(manifest(), key_, group, name, given); });
      }
   };

   if (!setting.words.empty())
   {
      return nodes::choice(setting.name, setting.words, value.text() != nullptr ? *value.text() : "",
                           [set](const std::string& word) { set(word); })
         .with({.key = id, .tip = tip, .fills = true});
   }

   auto limit = kHighest.find(setting.name);
   int highest = limit != kHighest.end() ? std::min(setting.highest, limit->second) : setting.highest;

   if (setting.missing.is_null())
   {
      return number_or_none(setting.name, value.whole(), setting.lowest, highest, tip,
                            found_or(kLeftOut, setting.name, "left out"), [set](std::optional<int64_t> number)
      {
         set(number ? json::Value(*number) : json::Value());
      }).with({.key = id, .fills = true});
   }

   return nodes::number(setting.name, value.whole().value_or(0), setting.lowest, highest,
                        [set](int64_t number) { set(number); })
      .with({.key = id, .tip = message(tip, " (", setting.lowest, " to ", setting.highest, ")"), .fills = true});
}

// -- colors -----------------------------------------------------------------------------------------------------------

Node TextBoxPanel::window_colors(const json::Object& shown) const
{
   TextPens pens = box_style::pens(shown);
   bool is_stored = box_style::palette(shown).has_value();

   return nodes::group("Bank colors (palette bank entries; entry 0 is the backdrop)", nodes::column({
      color_strip(colors_of(pens), [this, pens, is_stored](size_t entry)
      {
         ask_color(message("Color ", entry), pens.colors.at(entry), [this, pens, is_stored, entry](Rgb color)
         {
            TextPens changed = pens;
            changed.colors.at(entry) = color;

            if (entry > 0 && is_stored)
            {
               change("Bank color", [&] { box_styles::set_palette(manifest(), key_, stored_colors(changed)); });
               return;
            }

            std::vector<std::string> all = {changed.colors.front().text()};
            std::ranges::copy(stored_colors(changed), std::back_inserter(all));
            change("Preview color", [&] { box_styles::set_preview_colors(manifest(), key_, all); });
         });
      }).with({.key = kColors, .tip = "Entries 0 to 15: click one to change it"}),
      nodes::check("Stored in the style (palette: the game loads these colors)", is_stored, [this, pens](bool is_on)
      {
         change("Palette", [&]
         {
            box_styles::set_palette(manifest(), key_, is_on ? box_styles::Colors(stored_colors(pens)) : std::nullopt);
         });
      }).with({.key = "stored"}),
   }));
}

Node TextBoxPanel::frame_colors(const json::Object& shown) const
{
   TextPens pens = box_style::frame_pens(shown);
   TextPens window = box_style::pens(shown);
   bool is_own = box_style::frame_palette(shown).has_value();

   return nodes::group("Frame bank colors (frame palette; off: the window's)", nodes::column({
      color_strip(colors_of(pens), [this, pens](size_t entry)
      {
         // Entry 0 is clear in a frame.
         if (entry == 0)
         {
            return;
         }

         ask_color(message("Frame color ", entry), pens.colors.at(entry), [this, pens, entry](Rgb color)
         {
            TextPens changed = pens;
            changed.colors.at(entry) = color;
            change("Frame color", [&] { box_styles::set_frame_palette(manifest(), key_, stored_colors(changed)); });
         });
      }).with({.key = kFrameColors, .tip = "Entries 0 to 15: click one to change it", .enabled = is_own}),
      nodes::check("Own colors (frame palette)", is_own, [this, window](bool is_on)
      {
         change("Frame palette", [&]
         {
            box_styles::set_frame_palette(manifest(), key_,
                                          is_on ? box_styles::Colors(stored_colors(window)) : std::nullopt);
         });
      }).with({.key = "frame own"}),
   }));
}

// -- the frame's and the arrow's pictures -----------------------------------------------------------------------------

Node TextBoxPanel::frame_lines(const json::Object& shown) const
{
   auto [outer, inner] = box_style::frame_entries(shown);
   std::string image = box_style::frame_image(shown);
   std::string old = box_style::preview_image(shown);
   auto set = [this, before = PairOf<int>{outer, inner}](int first, int second)
   {
      if (PairOf<int>{first, second} != before)
      {
         change("Frame art", [&] { box_styles::set_frame_entries(manifest(), key_, {first, second}); });
      }
   };
   auto entry = [](const std::string& label, int value, const std::function<void(int)>& commit)
   {
      return nodes::number(label, value, 0, static_cast<int64_t>(TextPens::kColors) - 1,
                           [commit](int64_t number) { commit(static_cast<int>(number)); });
   };

   return nodes::group("Frame art", nodes::column({
      nodes::row({entry("Outer line", outer, [set, inner = inner](int number) { set(number, inner); }),
                  entry("Inner line", inner, [set, outer = outer](int number) { set(outer, number); })}),
      nodes::text("Frame image", image, [this, image](const std::string& given)
      {
         if (std::string path = trimmed(given); path != image)
         {
            change("Frame image", [&]
            {
               box_styles::set_frame_image(manifest(), key_, path.empty() ? std::nullopt : std::optional(path));
            });
         }
      }).with({.tip = message("frame.image: a 24x24 palette PNG of the nine frame parts in reading order, relative to "
                              "the manifest (the game loads it into the frame's tiles); empty: ",
                              old.empty() ? "generated from the two entries" : message("the preview picture ", old))}),
   }));
}

Node TextBoxPanel::arrow_view(const json::Object& shown) const
{
   const json::Object* arrow = box_style::arrow_image(shown);
   std::optional<PixelImage> strip = box_picture::arrow_strip(shown, session().folder());
   bool has_arrow = arrow != nullptr;
   std::vector<std::string> steps;

   if (const json::Array* given = has_arrow ? arrow->array("steps") : nullptr)
   {
      std::ranges::transform(*given, std::back_inserter(steps),
                             [](const json::Value& step) { return json::words(step); });
   }

   // The style may have changed before a control is used, so what each needs is looked up then.
   auto now = [this] { return style() != nullptr ? box_style::arrow_image(*style()) : nullptr; };

   return nodes::group("Arrow image (the prompt arrow steps through an image's rows)", nodes::column({
      nodes::row({
         nodes::text("Image", has_arrow && !arrow->get("image").is_null() ? json::words(arrow->get("image")) : "",
                     [this, now](const std::string& path) { set_arrow(now(), "image", trimmed(path)); })
            .with({.key = "arrow image",
                   .tip = "An 8-pixel-wide palette PNG relative to the manifest; its indices are the bank's entries, 0 "
                          "shows the window's background; empty: the arrow glyph blinks", .fills = true}),
         nodes::button("None", [this, now] { set_arrow(now(), "image", ""); })
            .with({.tip = "No arrow image (the glyph blinks)", .enabled = has_arrow}),
      }),
      nodes::row({
         number_or_none("Height", has_arrow ? arrow->get("height").whole() : std::nullopt, 0, text_boxes::kMaxArrowRows,
                        "", "the image's", [this, now](std::optional<int64_t> height)
         {
            set_arrow(now(), "height", height.value_or(0));
         }).with({.key = "arrow height", .enabled = has_arrow, .fills = true}),
         nodes::number("Delay", has_arrow ? arrow->integer("delay", 0) : 0, 0, text_boxes::kMaxArrowRows,
                       [this, now](int64_t delay) { set_arrow(now(), "delay", delay); })
            .with({.key = "arrow delay", .tip = "Frames between two steps (the first step shows at once)",
                   .enabled = has_arrow}),
      }),
      nodes::text("Steps", join(steps, ", "), [this, now](const std::string& text) { set_arrow_steps(now(), text); })
         .with({.key = "arrow steps",
                .tip = "The image row each step shows first, comma-separated (such as 0, 1, 2, 1)",
                .enabled = has_arrow}),
      strip ? std::optional(nodes::picture(*std::move(strip), kStripZoom).with({.key = "arrow strip"})) : std::nullopt,
   }));
}

void TextBoxPanel::set_arrow_steps(const json::Object* arrow, const std::string& text) const
{
   json::Array steps;
   std::string spaced = text;
   std::ranges::replace(spaced, ',', ' ');

   for (const std::string& word : split(spaced, ' '))
   {
      if (word.empty())
      {
         continue;
      }

      constexpr int kDecimal = 10;
      std::optional<int64_t> step = whole_number(word, kDecimal);

      if (!step)
      {
         refresh();
         say("arrow steps are numbers (image rows), such as 0, 1, 2, 1");
         return;
      }

      steps.add(*step);
   }

   set_arrow(arrow, "steps", steps.empty() ? json::Array{0} : steps);
}

void TextBoxPanel::set_arrow(const json::Object* arrow, const std::string& name, const json::Value& value) const
{
   std::optional<json::Object> changed;

   if (name != "image" || !value.is(""))
   {
      json::Object given = arrow != nullptr ? *arrow : json::Object();
      given.set(name, value);
      changed = json::Object{{"image", given.get("image")},
                             {"steps", given.get("steps", json::Array{0})},
                             {"delay", given.get("delay", 0)}};

      // Without a height the picture is shown whole.
      if (given.integer("height", 0) != 0)
      {
         changed->set("height", given.get("height"));
      }
   }

   bool is_same = changed ? arrow != nullptr && *changed == *arrow : arrow == nullptr;

   if (!is_same)
   {
      change("Arrow image", [&] { box_styles::set_arrow(manifest(), key_, changed ? &*changed : nullptr); });
   }
}

// -- checks and tables ------------------------------------------------------------------------------------------------

Node TextBoxPanel::checks(const json::Object& shown) const
{
   std::vector<std::string> problems = box_checks::check(shown, session().folder(), font_.get(), fonts_);
   bool is_error = std::ranges::any_of(problems, [](const std::string& problem)
   {
      return problem.starts_with(box_checks::kError);
   });
   WindowStorage storage = {box_style::window(shown, "width"), box_style::window(shown, "height")};
   std::string text = problems.empty() ? "The engine draws this box as shown." : join(problems, "\n");
   return nodes::label(message(text, "\nWindow storage: ", storage.text()), style_of(is_error)).with({.key = kChecks});
}

Node TextBoxPanel::table_view()
{
   const std::vector<asset_tables::TableFile>& tables = texts_->tables();
   std::vector<std::string> names;
   std::ranges::transform(tables, std::back_inserter(names), StyleTexts::name_of);
   auto chosen = std::ranges::find(tables, table_path_, &asset_tables::TableFile::path);
   bool has_table = chosen != tables.end();

   return nodes::row({
      nodes::choice_at("Table", std::move(names), has_table ? static_cast<int>(chosen - tables.begin()) : -1,
                       [this](int place)
      {
         table_path_ = texts_->tables().at(static_cast<size_t>(place)).path;
         type_again();
      }).with({.fills = true}),
      nodes::button("Apply to table", [this] { apply_to_table(); })
         .with({.tip = "The table's box gets this style's width (less the left margin) and lines",
                .enabled = has_table}),
   });
}

// -- the preview ------------------------------------------------------------------------------------------------------

Node TextBoxPanel::preview()
{
   std::vector<std::string> offered = {kSampleText};
   std::ranges::copy(texts_->keys(table_path_), std::back_inserter(offered));
   size_t waits = run_ ? run_->wait_frames().size() : 1;
   size_t wait = std::min(wait_, waits - 1);

   return nodes::column({
      nodes::text_or_pick("Text", text_, offered, [this](const std::string& text)
      {
         text_ = text;
         type_again();
      }),
      nodes::row({
         nodes::choice("Keys", {TypingOptions::kKeys.begin(), TypingOptions::kKeys.end()}, keys_,
                       [this](const std::string& keys)
         {
            keys_ = keys;
            type_again();
         }).with({.tip = "none: no key (the text stops at its first wait); advance: a press at each wait; hold: Accept "
                         "held (a press while it types, then held: the speed-up)"}),
         nodes::number("Wait", static_cast<int64_t>(wait), 0, static_cast<int64_t>(waits) - 1, [this](int64_t number)
         {
            wait_ = static_cast<size_t>(number);
            bar_.go_to(run_ ? run_->wait_frames().at(wait_) : 0);
            refresh();
         }),
         nodes::label(message("of ", waits)).with({.key = "waits"}),
      }),
      nodes::embedded(bar_).with({.fills = true}),
   });
}

Node TextBoxPanel::picture()
{
   const json::Object* shown = style();

   if (shown == nullptr)
   {
      return nodes::label("").with({.key = kSummary});
   }

   std::string summary = !problem_.empty() ? problem_
                         : run_            ? run_->text()
                                           : "No text to type (a font and a text are needed).";
   std::optional<box_picture::WindowPixels> pixels;

   if (run_)
   {
      pixels.emplace(run_->width, run_->height, run_->frame_at(bar_.frame()));
   }

   return nodes::column({
      nodes::label(summary, style_of(!problem_.empty())).with({.key = kSummary}),
      nodes::scroll(nodes::picture(box_picture::draw(*shown, session().folder(), pixels), kZoom)
                       .with({.key = kPicture})).with({.fills = true}),
   }).with({.fills = true});
}

void TextBoxPanel::show_wait()
{
   if (run_)
   {
      // What the game shows while it waits is what matters.
      std::vector<int> waits = run_->wait_frames();
      bar_.set_range(bar_.first(), bar_.last(), waits.at(std::min(wait_, waits.size() - 1)));
   }
}

void TextBoxPanel::type_again()
{
   type();
   show_wait();
   refresh();
}

void TextBoxPanel::type()
{
   run_.reset();
   font_.reset();
   problem_.clear();
   const json::Object* shown = style();

   if (shown != nullptr)
   {
      StyleTexts::Font own = texts_->font(shown->text_or("font", ""));
      font_ = own.font;
      problem_ = own.problem;
   }

   if (font_ != nullptr)
   {
      try
      {
         auto is_first = [this](const asset_tables::TableFile& table) { return table.path == table_path_; };
         std::string text = texts_->find(text_, is_first).value_or(with_breaks(text_));
         CodePage::Codes codes = session().writing().encode(text, "preview");
         TypingOptions options = {.keys = keys_, .placeholders = session().writing().stand_ins()};

         for (const auto& [number, name] : text_box_fonts::control_fonts(*shown))
         {
            if (std::shared_ptr<const CompiledFont> other = texts_->font(name).font)
            {
               options.fonts[number] = other;
            }
         }

         if (!codes.empty())
         {
            run_ = TypingRun::of(box_style::settings(*shown, session().folder()), *font_, codes, options);
         }
      }
      catch (const StudioError& e)
      {
         problem_ = e.what();
      }
   }

   int frames = run_ ? static_cast<int>(run_->frames.size()) : 1;
   bar_.set_range(0, std::max(0, frames - 1));
}

// -- edits of the list ------------------------------------------------------------------------------------------------

void TextBoxPanel::ask_new(bool is_copy)
{
   std::string like = is_copy ? key_ : "";
   ask_name(is_copy ? "Copy text box style" : "New text box style", "Key",
            is_copy ? like + "_COPY" : "text_box:MESSAGE", [this, like](const std::string& name)
   {
      std::optional<std::string> font = like.empty() && !fonts_.empty() ? std::optional(fonts_.front()) : std::nullopt;
      edit("Add text box", [&]
      {
         key_ = box_styles::add(manifest(), name, font, like.empty() ? std::nullopt : std::optional(like));
      });
   });
}

void TextBoxPanel::ask_rename()
{
   ask_name("Rename text box style", "Key", key_, [this, old = key_](const std::string& name)
   {
      edit("Rename text box", [&]
      {
         box_styles::rename(manifest(), old, name);
         key_ = box_styles::full_key(name);
      });
   });
}

void TextBoxPanel::move_old()
{
   std::vector<box_styles::Moved> moved;

   if (!edit("Text box assets", [&] { moved = box_styles::move_old_styles(manifest()); }) || moved.empty())
   {
      return;
   }

   std::vector<std::string> dropped;

   for (const box_styles::Moved& one : moved)
   {
      if (!one.dropped.empty())
      {
         dropped.push_back(message(one.name, ": ", join(one.dropped, ", ")));
      }
   }

   key_ = moved.front().key;
   type_again();
   say(message(moved.size(), " styles are text_box assets",
               dropped.empty() ? "" : message(" (left out: ", join(dropped, "; "), ")")));
}

void TextBoxPanel::apply_to_table()
{
   const json::Object* shown = style();
   attempt("Apply to table", [&]
   {
      std::shared_ptr<Document> table = session().table(table_path_);

      if (shown != nullptr)
      {
         edit_in(*table, "Box from style", [&] { box_styles::fit_table(*table, *shown); });
      }
   });
}

} // namespace jasper
