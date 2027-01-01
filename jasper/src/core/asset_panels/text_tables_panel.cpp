/// @file
/// See text_tables_panel.h.
#include "asset_panels/text_tables_panel.h"

#include <algorithm>
#include <set>

#include "assets/asset_list.h"
#include "assets/boxes/box_picture.h"
#include "assets/boxes/box_style.h"
#include "assets/boxes/typing_run.h"
#include "assets/tables/box_screens.h"
#include "assets/text_box_fonts.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kBoxFont = "(the box's font)";
constexpr const char* kBareBox = "(the bare box)";
constexpr const char* kEveryLanguage = "(every language)";
constexpr const char* kNewKey = "text:NEW";

constexpr float kListWidth = 32;
constexpr float kPreviewWidth = 64;
constexpr float kNumberWidth = 9;
constexpr int kZoom = 2;

/// The largest box that can be entered.
constexpr int kMostBox = 4095;

std::optional<int64_t> given(int64_t number)
{
   return number > 0 ? std::optional(number) : std::nullopt;
}

} // namespace

TextTablesPanel::TextTablesPanel(AssetSession& session) :
   AssetPanel(session), languages_([this] { refresh(); }, [this](const std::string& key)
   {
      key_ = key;
      filter_.clear();
      wait_ = 0;
      read_table();
      refresh();
   })
{
}

Document* TextTablesPanel::own_document()
{
   return table_.get();
}

size_t TextTablesPanel::place() const
{
   return static_cast<size_t>(std::ranges::find(tables_, path_, &asset_tables::TableFile::path) - tables_.begin());
}

void TextTablesPanel::documents_changed()
{
   problem_.clear();

   try
   {
      tables_ = asset_tables::table_set(manifest());
   }
   catch (const StudioError& e)
   {
      tables_.clear();
      problem_ = e.what();
   }

   if (names_ == nullptr)
   {
      names_ = std::make_shared<const TextNames>(session().writing(), session().engine());
   }

   if (place() == tables_.size())
   {
      path_ = tables_.empty() ? std::filesystem::path() : tables_.front().path;
   }

   read_table();
}

void TextTablesPanel::read_table()
{
   std::shared_ptr<Document> before = std::exchange(table_, nullptr);
   fit_.reset();

   if (path_.empty())
   {
      return;
   }

   try
   {
      std::shared_ptr<Document> table = session().table(path_);

      if (table != before || table->revision() != counted_)
      {
         table_fit_ = TableFit::of(session().writing(), *table);
         counted_ = table->revision();
      }

      languages_.read(session(), tables_, tables_.at(place()));
      table_ = table;
      std::vector<text_tables::Row> rows = shown_rows();

      if (std::ranges::find(rows, key_, &text_tables::Row::key) == rows.end())
      {
         key_ = rows.empty() ? "" : rows.front().key;
      }

      if (!key_.empty())
      {
         fit_ = TextFit::of(session().writing(), *table_, text_tables::row(*table_, key_));
      }
   }
   catch (const StudioError& e)
   {
      table_.reset();
      problem_ = e.what();
   }
}

std::vector<text_tables::Row> TextTablesPanel::shown_rows() const
{
   std::string wanted = lowered(trimmed(filter_));
   std::vector<text_tables::Row> rows = text_tables::rows(*table_);
   std::erase_if(rows, [&](const text_tables::Row& row)
   {
      return lowered(row.key).find(wanted) == std::string::npos && lowered(row.text).find(wanted) == std::string::npos;
   });
   return rows;
}

void TextTablesPanel::edit_table(const std::string& label, const std::function<void()>& change) const
{
   edit_in(*table_, label, change);
}

// -- the texts --------------------------------------------------------------------------------------------------------

Node TextTablesPanel::view()
{
   if (table_ == nullptr)
   {
      std::string why = problem_.empty() ? "List text tables in the manifest (the Manifest tab) to edit them here."
                                         : problem_;
      return nodes::column({table_choice(), nodes::label(why, style_of(!problem_.empty())).with({.key = "verdict"})});
   }

   std::vector<text_tables::Row> rows = shown_rows();
   auto row = std::ranges::find(rows, key_, &text_tables::Row::key);

   return nodes::split(true, {
      text_list(rows).with({.width = kListWidth}),
      nodes::split(false, {
         text_view(row != rows.end() ? &*row : nullptr).with({.fills = true}),
         box_view().with({.fills = true}),
         languages_.view(session(), {tables_.at(place()), key_, language_field()}).with({.fills = true}),
      }).with({.fills = true}),
      preview().with({.width = kPreviewWidth}),
   }).with({.fills = true});
}

Node TextTablesPanel::table_choice()
{
   std::vector<std::string> names;
   std::ranges::transform(tables_, std::back_inserter(names), [](const asset_tables::TableFile& table)
   {
      return message(table.label, " [", table.language, "]");
   });
   size_t at = place();
   return nodes::choice_at("Table", std::move(names), at < tables_.size() ? static_cast<int>(at) : -1,
                           [this](int chosen)
   {
      path_ = tables_.at(static_cast<size_t>(chosen)).path;
      key_.clear();
      read_table();
      refresh();
   });
}

Node TextTablesPanel::text_list(const std::vector<text_tables::Row>& rows)
{
   std::set<std::string> bad;
   std::ranges::transform(table_fit_.problems, std::inserter(bad, bad.end()), &TextFit::key);
   std::vector<ListEntry> entries;

   for (const text_tables::Row& row : rows)
   {
      bool is_bad = bad.contains(row.key);
      entries.push_back({.id = row.key, .text = is_bad ? message("! ", row.key) : row.key, .style = style_of(is_bad)});
   }

   bool has_text = !key_.empty();
   return nodes::column({
      table_choice(),
      nodes::text("Filter", filter_, [this](const std::string& text)
      {
         filter_ = text;
         read_table();
         refresh();
      }).with({.tip = "A part of a key or of a text"}),
      nodes::list(std::move(entries), key_, [this](const std::string& key)
      {
         key_ = key;
         wait_ = 0;
         read_table();
         refresh();
      }).with({.key = kTexts, .fills = true}),
      nodes::row({
         nodes::button("Add...", [this] { ask_new(); }),
         nodes::button("Rename...", [this] { ask_rename(); }).with({.enabled = has_text}),
         nodes::button("Remove", [this]
         {
            edit_table("Remove text", [this] { text_tables::remove(*table_, key_); });
         }).with({.enabled = has_text}),
      }),
   });
}

std::vector<std::string> TextTablesPanel::other_keys() const
{
   std::string language = asset_tables::language_of(table_->data());
   std::vector<std::string> keys;

   for (const asset_tables::TableFile& other : tables_)
   {
      bool is_read_too = language.empty() || other.language.empty() || other.language == language;

      if (!other.is_listed || other.path == path_ || !is_read_too)
      {
         continue;
      }

      try
      {
         if (const json::Object* texts = session().table(other.path)->data().child("texts"))
         {
            std::ranges::copy(texts->keys(), std::back_inserter(keys));
         }
      }
      catch (const StudioError&)
      {
         // The Manifest tab names a table that cannot be read.
      }
   }

   return keys;
}

void TextTablesPanel::ask_new()
{
   ask_name("New text", "Key", kNewKey, [this](const std::string& key)
   {
      edit_table("New text", [&]
      {
         text_tables::add(*table_, key, other_keys());
         key_ = key;
      });
   });
}

void TextTablesPanel::ask_rename()
{
   ask_name("Rename text", "Key", key_, [this, old = key_](const std::string& key)
   {
      if (key != old)
      {
         edit_table("Rename text", [&]
         {
            text_tables::rename(*table_, old, key, other_keys());
            key_ = key;
         });
      }
   });
}

// -- the text shown ---------------------------------------------------------------------------------------------------

Node TextTablesPanel::text_view(const text_tables::Row* row)
{
   std::vector<std::string> fonts = {kBoxFont};
   std::ranges::copy(text_tables::fonts(*table_), std::back_inserter(fonts));
   bool has_text = row != nullptr;

   CodeNode code = {.text = has_text ? row->text : "", .is_read_only = !has_text, .has_line_numbers = false,
                    .insertion = insertion_, .commit = {}, .color = {}, .complete = {}, .help = {}};
   code.commit = [this, key = key_, table = table_](const std::string& text)
   {
      if (table == table_ && text_tables::row(*table, key).text != text)
      {
         attempt("Edit text", [&]
         {
            table->edit_typed("Edit text", [&] { text_tables::set_text(*table, key, text); });
         });
         session().on_edit();
      }
   };
   code.color = [names = names_](const std::string& text) { return names->spans(text); };
   code.help = [names = names_](const std::string&, const std::string& word) { return names->help(word); };

   return nodes::column({
      nodes::row({
         nodes::choice("Wrap", text_tables::kWrapModes, has_text ? row->wrap : "", [this](const std::string& mode)
         {
            edit_table("Wrap", [&] { text_tables::set_wrap(*table_, key_, mode); });
         }).with({.tip = "original: the authored breaks stay and each line must fit the box; auto: broken to the box "
                         "at spaces, a new page after the box's lines", .enabled = has_text}),
         nodes::choice("Font", fonts, has_text ? row->font.value_or(kBoxFont) : "", [this](const std::string& font)
         {
            edit_table("Font", [&]
            {
               text_tables::set_font(*table_, key_, font == kBoxFont ? std::nullopt : std::optional(font));
            });
         }).with({.enabled = has_text}),
         nodes::menu_button("Insert", names_->menu([this](const std::string& text) { insert(text); }))
            .with({.tip = "Insert a control code, a placeholder, a term or a named glyph at the cursor",
                   .enabled = has_text}),
      }),
      Node{std::move(code)}.with({.key = kText + key_, .fills = true}),
      verdict(fit_),
   });
}

void TextTablesPanel::insert(const std::string& text)
{
   insertion_ = {insertion_.number + 1, text};
   refresh();
}

Node TextTablesPanel::verdict(const std::optional<TextFit>& fit)
{
   std::string text;
   bool is_error = false;

   if (fit && fit->error)
   {
      text = message("Does not compile: ", *fit->error);
      is_error = true;
   }
   else if (fit && fit->over() > 0)
   {
      auto worst = std::ranges::max_element(fit->lines, {}, &LineFit::width);
      text = message(fit->over(), " line(s) wider than the box (", fit->box_width, " px): line ", worst->number, " is ",
                     worst->width, " px");
      is_error = true;
   }
   else if (fit)
   {
      text = !fit->lines.empty() ? "Fits the box."
                                 : fit->box_width > 0 ? "Broken to the box at spaces (auto)." : "No box to fit.";
   }

   return nodes::label(text, style_of(is_error)).with({.key = "verdict"});
}

Node TextTablesPanel::box_view()
{
   text_tables::Box box = text_tables::box(*table_).value_or(text_tables::Box{});
   std::vector<std::string> fonts = {""};
   std::ranges::copy(text_tables::fonts(*table_), std::back_inserter(fonts));
   TableNode lines = {};
   lines.columns = {{.title = "Line", .width = kNumberWidth}, {.title = "Width", .width = kNumberWidth}, {"Text"}};

   for (const LineFit& line : fit_ ? fit_->lines : std::vector<LineFit>())
   {
      TextStyle style = style_of(line.is_over());

      // A placeholder that counts nothing may make the line longer in the game.
      TextStyle width = !line.is_over() && line.is_open ? TextStyle::Warning : style;
      lines.rows.push_back({{message(line.number), style}, {message(line.width, "/", line.box), width},
                            {line.text, style}});
   }

   auto set = [this, box](text_tables::Box wanted)
   {
      if (wanted != box)
      {
         edit_table("Box", [&]
         {
            text_tables::set_box(*table_, wanted.font, given(wanted.width), given(wanted.lines));
         });
      }
   };

   return nodes::column({
      Node{std::move(lines)}.with({.key = "lines", .fills = true}),
      nodes::row({
         nodes::choice("Box font", fonts, box.font.value_or(""), [set, box](const std::string& font)
         {
            text_tables::Box wanted = box;
            wanted.font = font.empty() ? std::nullopt : std::optional(font);
            set(wanted);
         }),
         nodes::number("Width", box.width, 0, kMostBox, [set, box](int64_t width)
         {
            text_tables::Box wanted = box;
            wanted.width = width;
            set(wanted);
         }).with({.tip = "Pixels in a line; 0: nothing is fitted"}),
         nodes::number("Lines", box.lines, 0, kMostBox, [set, box](int64_t count)
         {
            text_tables::Box wanted = box;
            wanted.lines = count;
            set(wanted);
         }).with({.tip = "Lines in a page"}),
      }),
      nodes::label(summary()).with({.key = "fit summary"}),
   });
}

std::string TextTablesPanel::summary()
{
   const std::optional<std::string>& problem = session().writing_problem();
   return message(table_fit_.texts, " authored texts checked against the box: ", table_fit_.over, " lines wider (",
                  table_fit_.open, " lines with placeholders measured without them), ", table_fit_.problems.size(),
                  " texts with problems", problem ? message("; ", *problem) : "");
}

Node TextTablesPanel::language_field()
{
   std::vector<std::string> known = {kEveryLanguage};
   std::ranges::copy(asset_tables::languages(manifest(), session().tables()), std::back_inserter(known));
   std::string language = asset_tables::language_of(table_->data());

   return nodes::text_or_pick("This table's language", language.empty() ? kEveryLanguage : language, known,
                              [this, language](const std::string& text)
   {
      std::string wanted = trimmed(text) == kEveryLanguage ? "" : trimmed(text);

      if (wanted != language)
      {
         edit_table("Table language", [&] { text_tables::set_language(*table_, wanted); });
      }
   }).with({.tip = "The table's \"language\" (a table without one is in every language of the manifest); the build "
                   "language and its fallback are set in the Manifest tab", .fills = true});
}

// -- the preview ------------------------------------------------------------------------------------------------------

Node TextTablesPanel::preview()
{
   std::vector<std::string> keys = asset_list::keys(manifest().data(), text_box_fonts::kKind);
   std::vector<std::string> names = {kBareBox};
   names.insert(names.end(), keys.begin(), keys.end());

   if (!has_chosen_style_ || (!style_.empty() && !contains(keys, style_)))
   {
      style_ = keys.empty() ? "" : keys.front();
   }

   Preview drawn = draw(style_);
   auto last = static_cast<int64_t>(drawn.waits) - 1;
   std::optional<Node> picture;
   std::optional<Node> problem;

   if (drawn.picture)
   {
      picture = nodes::scroll(nodes::picture(*std::move(drawn.picture), kZoom).with({.key = "preview"}))
                   .with({.fills = true});
   }

   if (!drawn.problem.empty())
   {
      problem = nodes::label(drawn.problem, TextStyle::Error).with({.key = "problem"});
   }

   return nodes::column({
      nodes::choice("Style", names, style_.empty() ? kBareBox : style_, [this](const std::string& name)
      {
         style_ = name == kBareBox ? "" : name;
         has_chosen_style_ = true;
         refresh();
      }),
      nodes::row({
         nodes::number("Wait", std::min(static_cast<int64_t>(wait_), last), 0, last, [this](int64_t wait)
         {
            wait_ = static_cast<size_t>(wait);
            refresh();
         }).with({.tip = "Which wait of the text the preview shows"}),
         nodes::label(message("of ", drawn.waits)).with({.key = "waits"}),
      }),
      problem,
      picture,
   });
}

TextTablesPanel::Preview TextTablesPanel::draw(const std::string& key) const
{
   if (!fit_ || fit_->error || !fit_->font)
   {
      return {};
   }

   try
   {
      const GameWriting& writing = session().writing();
      std::shared_ptr<const CompiledFont> font = writing.font(*fit_->font);

      if (const json::Object* style = asset_list::find(manifest().data(), key))
      {
         // Typed as the engine types it in the style, in the table's font, with a press at each wait.
         TypingOptions options = {};
         options.placeholders = writing.stand_ins();
         TypingRun run = TypingRun::of(box_style::settings(*style, session().folder()), *font, fit_->codes, options);
         std::vector<int> waits = run.wait_frames();
         const TextWindow::Pixels& frame = run.frame_at(waits.at(std::min(wait_, waits.size() - 1)));
         return {box_picture::draw(*style, session().folder(), box_picture::WindowPixels{run.width, run.height, frame}),
                 waits.size()};
      }

      std::optional<text_tables::Box> box = text_tables::box(*table_);
      int lines = box && box->lines > 0 ? static_cast<int>(box->lines) : 1;
      std::vector<CodePage::Codes> screens = box_screens::of(fit_->codes, lines, writing.stand_ins());
      return {box_screens::draw(*font, screens.at(std::min(wait_, screens.size() - 1)), fit_->box_width, lines),
              screens.size()};
   }
   catch (const StudioError& e)
   {
      return {.problem = e.what()};
   }
}

} // namespace jasper
