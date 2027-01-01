/// @file
/// See font_panel.h.
#include "asset_panels/font_panel.h"

#include <algorithm>
#include <array>

#include "assets/images/image_fit.h"
#include "assets/texts/text_picture.h"
#include "compilers/assets/font_compiler.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 30;
constexpr float kSettingsWidth = 46;
constexpr int kEditZoom = 16;
constexpr int kListZoom = 2;
constexpr int kPreviewZoom = 2;
constexpr int kPreviewMargin = 2;

/// Characters without a glyph that are listed.
constexpr size_t kMissingShown = 80;

/// What a pixel of a glyph can be.
struct PixelKind
{
   const char* name;
   Rgb color;
};

constexpr std::array<PixelKind, 4> kPixelKinds = {{
   {"transparent", {232, 232, 236}},
   {"ink", {40, 40, 48}},
   {"shadow", {150, 150, 160}},
   {"fill", {255, 255, 255}},
}};

/// A color in the shade of pixels that never show.
Rgb darker(Rgb color)
{
   constexpr int kShare = 100;
   constexpr int kWhole = 115;
   auto dark = [](uint8_t channel) { return static_cast<uint8_t>(channel * kShare / kWhole); };
   return {dark(color.r), dark(color.g), dark(color.b)};
}

/// A glyph's pixels; what is past its width or height is darker.
PixelImage picture_of(const std::vector<std::string>& rows, int width, int drawn)
{
   int w = rows.empty() ? 1 : std::max(1, static_cast<int>(rows.front().size()));
   PixelImage picture = PixelImage::blank(w, std::max(1, static_cast<int>(rows.size())));

   for (size_t i = 0; i < picture.count(); i++)
   {
      size_t x = i % static_cast<size_t>(w);
      size_t y = i / static_cast<size_t>(w);
      size_t digit = y < rows.size() && x < rows[y].size() ? static_cast<size_t>(rows[y][x] - '0') : 0;
      Rgb color = kPixelKinds[digit < kPixelKinds.size() ? digit : 0].color;
      picture.set(i, static_cast<int>(x) >= width || static_cast<int>(y) >= drawn ? darker(color) : color);
   }

   return picture;
}

} // namespace

FontPanel::FontPanel(AssetSession& session) : AssetPanel(session)
{
}

Document* FontPanel::own_document()
{
   return font_.get();
}

void FontPanel::documents_changed()
{
   fonts_ = asset_tables::fonts(manifest());

   if (std::ranges::find(fonts_, path_, &asset_tables::FontFile::path) == fonts_.end())
   {
      path_ = fonts_.empty() ? std::filesystem::path() : fonts_.front().path;
   }

   font_.reset();
   glyphs_.clear();
   pictures_.clear();
   problem_.clear();
   stroke_.reset();

   if (path_.empty())
   {
      return;
   }

   try
   {
      font_ = session().font_file(path_);
      glyphs_ = font_edits::glyphs(*font_, session().writing().page());
   }
   catch (const StudioError& e)
   {
      problem_ = e.what();
      return;
   }

   int drawn = font_edits::drawn_rows(*font_);

   for (const font_edits::Glyph& glyph : glyphs_)
   {
      PixelImage small = picture_of(glyph.rows, glyph.width, drawn);
      pictures_.push_back(std::make_shared<const PixelImage>(image_fit::scale_nearest(small, small.w * kListZoom,
                                                                                      small.h * kListZoom)));
   }

   if (glyph() == nullptr)
   {
      key_ = glyphs_.empty() ? "" : glyphs_.front().key;
   }
}

const font_edits::Glyph* FontPanel::glyph() const
{
   auto found = std::ranges::find(glyphs_, key_, &font_edits::Glyph::key);
   return found != glyphs_.end() ? &*found : nullptr;
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node FontPanel::view()
{
   std::vector<std::string> names;
   int chosen = -1;

   for (const asset_tables::FontFile& font : fonts_)
   {
      chosen = font.path == path_ ? static_cast<int>(names.size()) : chosen;
      names.push_back(message(font.label, " (", font.path.filename().string(), ")"));
   }

   Node choice = nodes::choice_at("Font", std::move(names), chosen, [this](int place)
   {
      path_ = fonts_.at(static_cast<size_t>(place)).path;
      key_.clear();
      documents_changed();
      refresh();
   });

   if (font_ == nullptr)
   {
      std::string why = problem_.empty() ? "This manifest names no proportional font (a font asset or a table's font)."
                                         : problem_;
      return nodes::column({choice, nodes::label(why, style_of(!problem_.empty())).with({.key = "verdict"})});
   }

   return nodes::split(true, {glyph_list(choice).with({.width = kListWidth}), glyph_editor().with({.fills = true}),
                              settings().with({.width = kSettingsWidth})}).with({.fills = true});
}

Node FontPanel::glyph_list(Node choice)
{
   std::vector<ListEntry> entries;

   for (size_t i = 0; i < glyphs_.size(); i++)
   {
      constexpr int kDigits = 2;
      const font_edits::Glyph& one = glyphs_[i];
      std::string code = one.code ? hex_text(static_cast<uint32_t>(*one.code), kDigits) : "no code";
      entries.push_back({.id = one.key, .text = one.key, .detail = code,
                         .tip = message(json::repr(one.key), ": ", code, ", width ", one.width),
                         .picture = pictures_[i]});
   }

   return nodes::column({
      std::move(choice),
      nodes::list(std::move(entries), key_, [this](const std::string& key)
      {
         key_ = key;
         stroke_.reset();
         refresh();
      }).with({.key = kGlyphs, .fills = true}),
   });
}

Node FontPanel::canvas(const font_edits::Glyph& shown)
{
   const Rows& rows = stroke_ ? *stroke_ : shown.rows;
   int drawn = font_edits::drawn_rows(*font_);
   PictureNode picture = {.image = std::make_shared<const PixelImage>(picture_of(rows, shown.width, drawn)),
                          .zoom = kEditZoom, .line_step = 1};

   // The frame holds what the game shows.
   picture.frames = {{0, 0, shown.width, drawn}};
   picture.on_event = [this, shown](const PictureEvent& event) { paint(shown, event); };
   return Node{std::move(picture)}.with({.key = kCanvas});
}

Node FontPanel::glyph_editor()
{
   const font_edits::Glyph* shown = glyph();
   std::string title;
   std::vector<std::string> kinds;
   std::optional<Node> picture;

   if (shown != nullptr)
   {
      constexpr int kDigits = 2;
      title = message("Glyph ", json::repr(shown->key),
                      shown->code ? message(", code ", hex_text(static_cast<uint32_t>(*shown->code), kDigits))
                                  : ", no code in the page");

      if (!shown->rows.empty())
      {
         picture = nodes::scroll(nodes::live(canvas_part_, canvas(*shown))).with({.fills = true});
      }
   }

   std::ranges::transform(kPixelKinds, std::back_inserter(kinds), &PixelKind::name);

   return nodes::column({
      nodes::label(title).with({.key = "glyph"}),
      nodes::row({
         nodes::choice_at("Paint", std::move(kinds), value_, [this](int place)
         {
            value_ = place;
            refresh();
         }),
         nodes::swatch(kPixelKinds[static_cast<size_t>(value_)].color),
      }),
      picture,
      nodes::row({
         nodes::number("Width", shown != nullptr ? shown->width : 0, 0, fonts::kMaxMetric, [this](int64_t width)
         {
            edit_font("Glyph width", [&] { font_edits::set_width(*font_, key_, static_cast<int>(width)); });
         }).with({.enabled = shown != nullptr}),
         nodes::button("Add glyph...", [this] { ask_glyph(); }),
         nodes::button("Remove glyph", [this]
         {
            edit_font("Remove glyph", [this] { font_edits::remove_glyph(*font_, key_); });
         }).with({.enabled = shown != nullptr}),
      }),
   });
}

Node FontPanel::metric(const std::string& label, const std::string& name, int64_t missing, int highest)
{
   return nodes::number(label, font_->data().integer(name, missing), 0, highest, [this, label, name](int64_t value)
   {
      edit_font(label, [&] { font_edits::set_metric(*font_, name, static_cast<int>(value)); });
   });
}

Node FontPanel::settings()
{
   const CodePage& page = session().writing().page();
   font_edits::CellSize cell = font_edits::cell(*font_);
   std::optional<std::string> problem = font_edits::problem(*font_, page);
   std::string missing = join(font_edits::missing_characters(*font_, page), "");
   std::string verdict = problem ? message("Does not compile: ", *problem)
                                 : message("Compiles for the code page ", json::repr(page.id()), ": ", glyphs_.size(),
                                           " glyphs.");
   std::string lacking = missing.empty() ? "none" : first_characters(missing, kMissingShown);

   return nodes::column({
      nodes::number("Cell width", cell.w, fonts::kCellWidthStep, fonts::kMaxCell, [this, cell](int64_t w)
      {
         edit_font("Cell", [&] { font_edits::set_cell(*font_, static_cast<int>(w), cell.h); });
      }).with({.tip = message("In steps of ", fonts::kCellWidthStep, " pixels")}),
      nodes::number("Cell height", cell.h, 1, fonts::kMaxCell, [this, cell](int64_t h)
      {
         edit_font("Cell", [&] { font_edits::set_cell(*font_, cell.w, static_cast<int>(h)); });
      }),
      metric("Line height", font_edits::kLineHeight, cell.h, fonts::kMaxMetric),
      metric("Letter spacing", font_edits::kLetterSpacing, 0, fonts::kMaxMetric),
      metric("Glyph height", font_edits::kGlyphHeight, 0, cell.h)
         .with({.tip = "The rows of each glyph a text window draws (the handheld games' glyph height); rows below it "
                       "stay in the font but never show (0: the whole cell)"}),
      nodes::label(verdict, style_of(problem.has_value())).with({.key = "verdict"}),
      nodes::label(message("Page characters without a glyph: ", lacking)).with({.key = "missing"}),
      nodes::text("Preview", sample_, [this](const std::string& text)
      {
         sample_ = text;
         refresh();
      }),
      preview(),
   });
}

Node FontPanel::preview() const
{
   try
   {
      const CodePage& page = session().writing().page();
      CompiledFont compiled = font_edits::compile(*font_, page);
      PixelImage picture = text_picture::render(compiled, page.encode(sample_, "preview", {}), TextPens::preview(),
                                                kPreviewMargin);
      return nodes::scroll(nodes::picture(std::move(picture), kPreviewZoom).with({.key = "preview"}))
         .with({.fills = true});
   }
   catch (const StudioError& e)
   {
      return nodes::label(e.what(), TextStyle::Error).with({.key = "no preview"});
   }
}

// -- edits ------------------------------------------------------------------------------------------------------------

bool FontPanel::edit_font(const std::string& label, const std::function<void()>& change) const
{
   return edit_in(*font_, label, change);
}

void FontPanel::paint(const font_edits::Glyph& shown, const PictureEvent& event)
{
   using Kind = PictureEvent::Kind;

   if (event.kind == Kind::Release && stroke_)
   {
      Rows done = *std::exchange(stroke_, std::nullopt);

      if (done != shown.rows)
      {
         edit_font("Paint glyph", [&] { font_edits::set_rows(*font_, shown.key, done); });
      }

      refresh();
      return;
   }

   if (event.kind == Kind::Press)
   {
      stroke_ = shown.rows;
   }

   bool is_painting = stroke_ && (event.kind == Kind::Press || event.kind == Kind::Drag);

   if (is_painting && event.x >= 0 && event.y >= 0 && static_cast<size_t>(event.y) < stroke_->size() &&
       static_cast<size_t>(event.x) < (*stroke_)[static_cast<size_t>(event.y)].size())
   {
      // The right button clears.
      int value = event.is_secondary ? 0 : value_;
      (*stroke_)[static_cast<size_t>(event.y)][static_cast<size_t>(event.x)] = static_cast<char>('0' + value);

      if (canvas_part_->show)
      {
         canvas_part_->show(canvas(shown));
      }
      else
      {
         refresh();
      }
   }
}

void FontPanel::ask_glyph()
{
   ask_name("New glyph", "Character (or a named glyph's key)", "", [this](const std::string& key)
   {
      if (edit_font("Add glyph", [&] { font_edits::add_glyph(*font_, key); }))
      {
         key_ = key;
         refresh();
      }
   });
}

} // namespace jasper
