/// @file
/// See code_page_panel.h.
#include "project_panels/code_page_panel.h"

#include <algorithm>

#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

namespace edits = code_page_edits;

/// Codes in a row of the grid, and its rows.
constexpr int kSide = 16;
constexpr int kCodes = kSide * kSide;

/// Pixels of a grid cell, and those around the glyph in it.
constexpr int kCellPixels = 12;
constexpr int kMargin = 2;
constexpr int kZoom = 2;

constexpr Rgb kPaper = {255, 255, 255};
constexpr Rgb kInk = {24, 24, 32};
constexpr Rgb kShadow = {150, 150, 165};
constexpr Rgb kFree = {232, 232, 232};       ///< A code without a character.
constexpr Rgb kControls = {200, 200, 212};   ///< The text's own control codes.
constexpr Rgb kNoGlyph = {244, 176, 176};    ///< A character the font has no glyph for.

/// Places a missing character's line tells.
constexpr size_t kUsesShown = 3;

constexpr float kCharacterWidth = 24;
constexpr const char* kAlias = "Alias";

/// A character in a list: itself and its code points.
std::string character_text(const std::string& character)
{
   return message(character, "  ", code_point_names(character));
}

} // namespace

CodePagePanel::CodePagePanel(Document& project, Workspace& workspace, const EngineFinder& engine) :
   OwnFilePanel(project, workspace, CodePage::kSchema), engine_(engine)
{
}

std::optional<std::filesystem::path> CodePagePanel::named_file() const
{
   return edits::page_file(project().data(), project().path());
}

void CodePagePanel::appear()
{
   OwnFilePanel::appear();
   uses_.clear();
   revision_ = -1;
   std::optional<ScriptLanguage> language;

   try
   {
      engine_path_ = engine_();
      language.emplace(ScriptMachine::of_engine(engine_path_));
   }
   catch (const StudioError&)
   {
      // Without the engine there is no page to show, which view() tells; without its table no scripts are read.
   }

   try
   {
      uses_ = game_texts::of_project(project().data(), project().path(), language);
   }
   catch (const DocumentError& e)
   {
      say(e.what());
   }
}

const CodePage& CodePagePanel::page() const
{
   return *page_;
}

void CodePagePanel::read_page()
{
   int revision = file() != nullptr ? file()->revision() : 0;

   if (page_ && revision == revision_)
   {
      return;
   }

   revision_ = revision;
   page_problem_.clear();
   page_.reset();

   try
   {
      page_.emplace(file() != nullptr ? edits::check(file()->data()) : engine_folder::default_page(engine_path_));
   }
   catch (const StudioError& e)
   {
      // A damaged page: the engine's is shown until it is repaired.
      page_problem_ = e.what();

      if (file() == nullptr)
      {
         return;
      }

      try
      {
         page_.emplace(engine_folder::default_page(engine_path_));
      }
      catch (const StudioError&)
      {
         return;
      }
   }

   cells_.clear();

   try
   {
      std::vector<std::filesystem::path> fonts = edits::font_files(project().data(), project().path(), engine_path_);
      font_problem_ = edits::font_problem(fonts, *page_);
      cells_ = edits::font(fonts).cells(*page_);
   }
   catch (const StudioError& e)
   {
      font_problem_ = e.what();
   }

   missing_ = game_texts::missing(uses_, *page_);
   PixelImage image = PixelImage::blank(kSide * kCellPixels, kSide * kCellPixels);

   for (int code = 0; code < kCodes; code++)
   {
      auto cell = cells_.find(code);
      bool has_character = page_->characters().contains(code);
      Rgb back = code > text_format::kMaxGlyphCode ? kControls
               : !has_character ? kFree : cell == cells_.end() ? kNoGlyph : kPaper;

      for (int y = 0; y < kCellPixels; y++)
      {
         for (int x = 0; x < kCellPixels; x++)
         {
            auto row = static_cast<size_t>(y - kMargin);
            auto column = static_cast<size_t>(x - kMargin);
            bool is_inside = row < FontSheet::kCell && column < FontSheet::kCell && cell != cells_.end();
            FontSheet::Pixel pixel = is_inside ? cell->second[row][column] : FontSheet::Pixel::Empty;
            int place = (code / kSide * kCellPixels + y) * image.w + code % kSide * kCellPixels + x;
            image.set(static_cast<size_t>(place), pixel == FontSheet::Pixel::Ink ? kInk
                                                : pixel == FontSheet::Pixel::Shadow ? kShadow : back);
         }
      }
   }

   picture_ = std::make_shared<const PixelImage>(std::move(image));
}

// -- showing ----------------------------------------------------------------------------------------------------------

Node CodePagePanel::view()
{
   read_page();
   std::vector<Node> items;

   if (file() != nullptr)
   {
      std::string language = json::words(file()->data().get("id"));
      items.push_back(nodes::label(message("Language ", language, ": ", file()->path().filename().string()),
                                   TextStyle::Heading));
   }
   else
   {
      bool can_have = problem().empty() && page_.has_value();
      items.push_back(nodes::label(problem().empty() ? "The game uses the engine's code page." : problem(),
                                   problem().empty() ? TextStyle::Normal : TextStyle::Error));
      items.push_back(nodes::row({
         nodes::label("Shown: the engine's page, plain characters only."),
         nodes::button("Give the game its own code page", [this] { create(); })
            .with({.tip = "Copies the engine's page into data/text and names it in the project", .enabled = can_have}),
      }));
   }

   if (!page_problem_.empty())
   {
      items.push_back(nodes::label(page_problem_, TextStyle::Error));
   }

   if (page_)
   {
      items.push_back(nodes::split(true, {nodes::scroll(code_pane()), list_pane()}).with({.fills = true}));
   }

   return nodes::column(std::move(items)).with({.fills = true});
}

Node CodePagePanel::code_pane()
{
   bool can_change = file() != nullptr && !is_control();
   auto found = page().characters().find(code_);
   std::string character = found != page().characters().end() ? found->second : "";
   std::vector<Node> items = {
      nodes::label(code_text(code_)),
      nodes::row({
         nodes::text("Character", character, [this](const std::string& text) { set_character(text); })
            .with({.key = message(kCharacter, " ", code_), .tip = "The character of the chosen code",
                   .enabled = can_change, .width = kCharacterWidth}),
         nodes::button("Unset", [this] { unset_character(); })
            .with({.tip = "Leave the code without a character", .enabled = can_change && !character.empty()}),
      }),
      grid(),
   };

   if (!font_problem_.empty())
   {
      items.push_back(nodes::label(font_problem_, TextStyle::Error));
   }

   return nodes::column(std::move(items));
}

Node CodePagePanel::grid()
{
   PictureNode picture;
   picture.image = picture_;
   picture.zoom = kZoom;
   picture.line_step = kCellPixels;
   picture.frames = {{code_ % kSide * kCellPixels, code_ / kSide * kCellPixels, kCellPixels, kCellPixels}};
   picture.on_event = [this](const PictureEvent& event)
   {
      int column = event.x / kCellPixels;
      int row = event.y / kCellPixels;
      bool is_inside = event.x >= 0 && event.y >= 0 && column < kSide && row < kSide;

      if (!is_inside || (event.kind != PictureEvent::Kind::Press && event.kind != PictureEvent::Kind::Hover))
      {
         return;
      }

      int code = row * kSide + column;

      if (event.kind == PictureEvent::Kind::Hover)
      {
         say(code_text(code));
      }
      else if (code != code_)
      {
         code_ = code;
         refresh();
      }
   };
   return Node{std::move(picture)}.with({.key = kGrid});
}

std::string CodePagePanel::code_text(int code) const
{
   std::string name = CodePage::code_name(code);

   if (code > text_format::kMaxGlyphCode)
   {
      return name + ": a control code of the text";
   }

   auto found = page().characters().find(code);

   if (found == page().characters().end())
   {
      return name + ": no character";
   }

   return message(name, ": ", character_text(found->second),
                  cells_.contains(code) ? "" : " (the font has no glyph for it)");
}

bool CodePagePanel::is_control() const
{
   return code_ > text_format::kMaxGlyphCode;
}

Node CodePagePanel::list_pane()
{
   bool is_own = file() != nullptr;
   ListNode characters;
   characters.select = [this](const std::string& character)
   {
      selected_missing_ = character;
      refresh();
   };

   for (const auto& [character, uses] : missing_)
   {
      std::vector<std::string> first(uses.begin(), uses.begin() + static_cast<ptrdiff_t>(std::min(uses.size(),
                                                                                                   kUsesShown)));
      std::string more = uses.size() > kUsesShown ? message(" and ", uses.size() - kUsesShown, " more") : "";
      ListEntry entry;
      entry.id = character;
      entry.text = character_text(character);
      entry.detail = join(first, "; ") + more;
      entry.tip = join(uses, "\n");
      characters.entries.push_back(std::move(entry));

      if (character == selected_missing_)
      {
         characters.selected = character;
      }
   }

   bool has_missing = is_own && !characters.selected.empty();
   const json::Object* folds = is_own ? file()->data().child(kAliases) : nullptr;
   TableNode aliases;
   aliases.columns = {{"Text"}, {"Counts as"}};
   aliases.select = [this](int row)
   {
      const json::Object* all = file() != nullptr ? file()->data().child(kAliases) : nullptr;
      selected_alias_ = all != nullptr && row >= 0 ? all->keys().at(static_cast<size_t>(row)) : "";
      refresh();
   };

   for (const auto& [text, target] : folds != nullptr ? *folds : json::Object())
   {
      if (text == selected_alias_)
      {
         aliases.selected = static_cast<int>(aliases.rows.size());
      }

      aliases.rows.push_back({{text}, {json::words(target)}});
   }

   bool has_alias = aliases.selected >= 0;
   Node missing = missing_.empty() ? nodes::label("None: the page has every character the texts use.", TextStyle::Muted)
                                   : Node{std::move(characters)}.with({.key = kMissing, .fills = true});

   return nodes::column({
      nodes::label("Characters the game's texts use that the page lacks"),
      std::move(missing),
      nodes::row({
         nodes::button("Give it the selected code", [this]
         {
            if (!selected_missing_.empty())
            {
               set_character(selected_missing_);
            }
         }).with({.tip = "The code chosen in the grid gets the character chosen in this list",
                  .enabled = has_missing && !is_control()}),
         nodes::button("Alias...", [this] { ask_alias(selected_missing_); })
            .with({.tip = "Makes the character count as text the page has, e.g. a curly quote as '",
                   .enabled = has_missing}),
      }),
      nodes::label("Aliases"),
      Node{std::move(aliases)}.with({.key = kAliases, .fills = true}),
      nodes::row({
         nodes::button("Add...", [this]
         {
            ask_text(kAlias, "Text the page lacks (e.g. a curly quote)", "", [this](const std::string& text)
            {
               ask_alias(text);
            });
         }).with({.enabled = is_own}),
         nodes::button("Remove", [this]
         {
            change("Remove alias", [this](json::Object& page) { edits::remove_alias(page, selected_alias_); });
         }).with({.key = "remove alias", .enabled = is_own && has_alias}),
      }),
   }).with({.fills = true});
}

// -- changing ---------------------------------------------------------------------------------------------------------

void CodePagePanel::set_character(const std::string& character)
{
   if (character.empty())
   {
      unset_character();
      return;
   }

   auto had = page().characters().find(code_);

   if (had == page().characters().end() || had->second != text_of(composed_form(code_points(character))))
   {
      change("Set " + CodePage::code_name(code_), [&](json::Object& data) { edits::set_code(data, code_, character); });
   }
}

void CodePagePanel::unset_character()
{
   if (page().characters().contains(code_))
   {
      change("Unset " + CodePage::code_name(code_), [&](json::Object& data) { edits::unset_code(data, code_); });
   }
}

void CodePagePanel::ask_alias(const std::string& text)
{
   if (text.empty())
   {
      return;
   }

   ask_text(kAlias, message(json::repr(text), " counts as (characters the page has)"), "",
            [this, text](const std::string& target)
   {
      if (!target.empty())
      {
         change(kAlias, [&](json::Object& data) { edits::set_alias(data, text, target); });
      }
   });
}

void CodePagePanel::create()
{
   attempt("Own code page", [this]
   {
      project().edit("Own code page", [this]
      {
         edits::import_page(project().edit_data(), project().path(), engine_path_ / edits::kEnginePage);
      });
      open_named();
      revision_ = -1;
   });
}

} // namespace jasper
