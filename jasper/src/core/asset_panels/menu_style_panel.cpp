/// @file
/// See menu_style_panel.h.
#include "asset_panels/menu_style_panel.h"

#include <algorithm>
#include <array>
#include <limits>

#include "assets/asset_list.h"
#include "assets/boxes/box_checks.h"
#include "assets/text_box_fonts.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kListWidth = 28;
constexpr float kFormWidth = 58;
constexpr float kItemLines = 6;
constexpr int kZoom = 2;
constexpr size_t kSettingsPerRow = 2;
constexpr size_t kKeysPerRow = 5;
constexpr size_t kButtonsPerRow = 7;
constexpr const char* kMenuMark = "(menu)";

/// The largest number of the preview's settings.
constexpr int64_t kHighest = std::numeric_limits<uint8_t>::max();

/// A key of the pad: its button and the script's word for it.
struct PadKey
{
   const char* label;
   const char* word;
};

constexpr std::array<PadKey, 7> kPad = {{
   {"Up", "up"}, {"Down", "down"}, {"Left", "left"}, {"Right", "right"}, {"A", "a"}, {"B", "b"}, {"Start", "start"},
}};

constexpr const char* kHoldDown = "down*60";

std::string remark_of(const std::map<std::string, std::string>& remarks, const std::string& name)
{
   auto found = remarks.find(name);
   return found != remarks.end() ? found->second : "";
}

} // namespace

MenuStylePanel::MenuStylePanel(AssetSession& session) : AssetPanel(session), bar_([this] { return picture(); })
{
   adopt(bar_);
}

const json::Object* MenuStylePanel::style() const
{
   const json::Object* found = key_.empty() ? nullptr : asset_list::find(manifest().data(), key_);
   return found != nullptr && found->text_or("kind", "") == text_box_fonts::kKind ? found : nullptr;
}

void MenuStylePanel::stop()
{
   bar_.stop();
}

void MenuStylePanel::documents_changed()
{
   texts_.emplace(session());
   items_text_.reset();

   if (style() == nullptr)
   {
      std::vector<const json::Object*> styles = asset_list::assets(manifest().data(), text_box_fonts::kKind);
      auto with_menu =
         std::ranges::find_if(styles, [](const json::Object* one) { return menu_styles::has_menu(*one); });
      const json::Object* first = with_menu != styles.end() ? *with_menu : styles.empty() ? nullptr : styles.front();
      key_ = first != nullptr ? first->text_or("key", "") : "";
   }

   try_menu();
}

bool MenuStylePanel::change(const std::string& label, const std::function<void()>& edits) const
{
   return !key_.empty() && edit(label, edits);
}

void MenuStylePanel::set_value(const std::string& name, const json::Value& value) const
{
   if (style() != nullptr && value != menu_styles::value(*style(), name))
   {
      change(message("menu ", name), [&] { menu_styles::set_value(manifest(), key_, name, value); });
   }
}

void MenuStylePanel::set_preview(const std::string& name, const json::Value& value) const
{
   change(message("Menu preview ", name), [&] { MenuPreview::set(manifest(), key_, name, value); });
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node MenuStylePanel::view()
{
   static const json::Object kNone;
   const json::Object* shown = style();
   const json::Object& held = shown != nullptr ? *shown : kNone;
   bool is_on = menu_styles::has_menu(held);

   return nodes::split(true, {
      list_view().with({.width = kListWidth}),
      nodes::scroll(form(held, is_on)).with({.width = kFormWidth}),
      preview(held, is_on).with({.fills = true}),
   }).with({.fills = true});
}

Node MenuStylePanel::list_view()
{
   std::vector<ListEntry> entries;
   const json::Object* shown = style();
   bool is_on = shown != nullptr && menu_styles::has_menu(*shown);

   for (const json::Object* one : asset_list::assets(manifest().data(), text_box_fonts::kKind))
   {
      ListEntry entry = entry_of(one->text_or("key", ""));
      entry.detail = menu_styles::has_menu(*one) ? kMenuMark : "";
      entries.push_back(std::move(entry));
   }

   return nodes::column({
      nodes::label("Text box styles"),
      nodes::list(std::move(entries), key_, [this](const std::string& key)
      {
         key_ = key;
         items_text_.reset();
         try_menu();
         refresh();
      }).with({.key = kStyles, .fills = true}),
      nodes::row({
         nodes::button("Give menu", [this]
         {
            change("Menu", [&] { menu_styles::set_menu(manifest(), key_, true); });
         }).with({.tip = "The style gets a menu (every setting at its default)",
                    .enabled = shown != nullptr && !is_on}),
         nodes::button("Remove menu", [this]
         {
            change("Remove menu", [&] { menu_styles::set_menu(manifest(), key_, false); });
         }).with({.tip = "The style's menu is taken out", .enabled = is_on}),
      }),
   });
}

// -- settings ---------------------------------------------------------------------------------------------------------

Node MenuStylePanel::form(const json::Object& shown, bool is_on) const
{
   std::map<std::string, std::string> remarks = menu_styles::remarks(session().engine());
   std::vector<Node> fields;

   for (const MenuSetting& setting : menu_styles::all())
   {
      if (setting.kind != MenuSetting::Kind::Keys)
      {
         fields.push_back(field(shown, setting, remark_of(remarks, setting.name)));
      }
   }

   std::vector<std::string> problems;
   std::string text = "The engine draws this menu as shown.";

   if (key_.empty())
   {
      text = "No style: add one on the Text boxes tab.";
   }
   else if (!is_on)
   {
      text = "This style has no menu: Give menu.";
   }
   else if (problems = box_checks::check(run_ ? run_->style : shown, session().folder(), font_.get());
            !problems.empty())
   {
      text = join(problems, "\n");
   }

   bool is_error = std::ranges::any_of(problems, [](const std::string& problem)
   {
      return problem.starts_with(box_checks::kError);
   });

   return nodes::column({
      nodes::group("Menu (ui::MenuStyle)", nodes::column({
         nodes::rows(fields, kSettingsPerRow),
         cancel_keys(shown, remark_of(remarks, menu_styles::kCancelKeys)),
      })).with({.enabled = is_on}),
      nodes::label(text, style_of(is_error)).with({.key = kChecks}),
   }).with({.key = message("form ", key_)});
}

Node MenuStylePanel::field(const json::Object& shown, const MenuSetting& setting, const std::string& remark) const
{
   std::string tip = message("menu.", setting.name, remark.empty() ? "" : ": ", remark);
   json::Value value = menu_styles::value(shown, setting.name);
   std::string text = value.text() != nullptr ? *value.text() : "";

   if (setting.kind == MenuSetting::Kind::Word)
   {
      return nodes::choice(setting.name, setting.words, text, [this, name = setting.name](const std::string& word)
      {
         set_value(name, word);
      }).with({.tip = tip, .fills = true});
   }

   if (setting.kind == MenuSetting::Kind::Sprite)
   {
      return nodes::text(setting.name, text, [this, name = setting.name](const std::string& sprite)
      {
         set_value(name, trimmed(sprite).empty() ? json::Value() : json::Value(trimmed(sprite)));
      }).with({.tip = message(tip, " (a sprite asset: sprite:NAME; empty: no arrows)"), .fills = true});
   }

   if (setting.missing.is_null())
   {
      return number_or_none(setting.name, value.whole(), setting.lowest, setting.highest, tip, "none",
                            [this, name = setting.name](std::optional<int64_t> number)
      {
         set_value(name, number ? json::Value(*number) : json::Value());
      }).with({.fills = true});
   }

   return nodes::number(setting.name, value.whole().value_or(0), setting.lowest, setting.highest,
                        [this, name = setting.name](int64_t number) { set_value(name, number); })
      .with({.tip = message(tip, " (", setting.lowest, " to ", setting.highest, ")"), .fills = true});
}

Node MenuStylePanel::cancel_keys(const json::Object& shown, const std::string& remark) const
{
   const MenuSetting* setting = menu_styles::find(menu_styles::kCancelKeys);
   json::Value value = menu_styles::value(shown, menu_styles::kCancelKeys);
   std::vector<std::string> chosen = value.array() != nullptr ? value.array()->texts() : std::vector<std::string>();
   std::vector<Node> boxes;

   for (const std::string& name : setting->words)
   {
      boxes.push_back(nodes::check(name, contains(chosen, name), [this, name, chosen, setting](bool is_on)
      {
         json::Array changed;

         // In the pad's order.
         for (const std::string& key : setting->words)
         {
            if (key == name ? is_on : contains(chosen, key))
            {
               changed.add(key);
            }
         }

         set_value(menu_styles::kCancelKeys, changed);
      }).with({.key = message("cancel ", name)}));
   }

   return nodes::group(message(menu_styles::kCancelKeys, ": ", remark), nodes::rows(boxes, kKeysPerRow));
}

// -- the preview ------------------------------------------------------------------------------------------------------

Node MenuStylePanel::preview(const json::Object& shown, bool is_on)
{
   MenuPreview given = MenuPreview::of(shown);

   return nodes::column({
      nodes::column({options_view(given), keys_view(given), key_buttons(given)})
         .with({.key = message("preview ", key_), .enabled = is_on}),
      nodes::embedded(bar_).with({.fills = true}),
   });
}

Node MenuStylePanel::options_view(const MenuPreview& given)
{
   auto number = [this](const std::string& label, int value, int lowest, const char* name)
   {
      return nodes::number(label, value, lowest, kHighest, [this, name](int64_t chosen) { set_preview(name, chosen); });
   };
   std::string text = items_text_.value_or(join(given.items, "\n"));

   return nodes::column({
      nodes::row({
         nodes::choice("Kind", {MenuPreview::kKinds.begin(), MenuPreview::kKinds.end()}, given.kind,
                       [this](const std::string& kind) { set_preview("kind", kind); }),
         number("Columns", given.columns, 1, "columns"),
         number("Rows shown", given.shown, 0, "shown"),
         number("Cursor", given.cursor, 0, "cursor"),
      }),
      nodes::row({
         nodes::check("cancel answers", given.can_cancel, [this](bool is_on) { set_preview("cancel", is_on); }),
         nodes::check("fit window", given.is_fitted, [this](bool is_on) { set_preview("fit", is_on); })
            .with({.tip = "Size the window to the options (a game sizes a menu box per menu); off: the style's"}),
      }),
      nodes::row({
         nodes::lines(text, [this](const std::string& typed) { items_text_ = typed; })
            .with({.key = kItems + key_,
                   .tip = "The menu's options (the caller's, ui::Options::items): a line is a text, or text:KEY for "
                          "that text of the manifest's tables", .fills = true, .height = kItemLines}),
         nodes::button("Set options", [this, text]
         {
            json::Array items;

            for (const std::string& line : lines_of(items_text_.value_or(text)))
            {
               if (!trimmed(line).empty())
               {
                  items.add(trimmed(line));
               }
            }

            set_preview("items", items);
         }),
      }),
   });
}

Node MenuStylePanel::keys_view(const MenuPreview& given) const
{
   auto set = [this](int64_t start, int64_t every) { set_preview("repeat", json::Array{start, every}); };

   return nodes::column({
      nodes::row({
         nodes::number("Repeat start", given.repeat_start, 0, kHighest,
                       [set, every = given.repeat_every](int64_t start) { set(start, every); })
            .with({.key = "repeat start", .tip = "ui::Repeat::start: frames the same keys are held before the first "
                                                 "repeat (0: none)"}),
         nodes::number("every", given.repeat_every, 0, kHighest,
                       [set, start = given.repeat_start](int64_t every) { set(start, every); })
            .with({.key = "repeat every", .tip = "ui::Repeat::every: frames between repeats after that"}),
      }),
      nodes::text("Keys", given.script, [this](const std::string& script) { set_preview("script", script); })
         .with({.tip = "Keys, one word per press: up, down, left, right, a, b, start, select, l, r; KEY*n holds it n "
                       "frames; wait n waits; KEY+KEY together"}),
   });
}

Node MenuStylePanel::key_buttons(const MenuPreview& given) const
{
   auto press = [this, script = given.script](const std::string& word)
   {
      set_preview("script", trimmed(message(script, " ", word)));
   };
   std::vector<Node> buttons;

   for (const PadKey& key : kPad)
   {
      buttons.push_back(nodes::button(key.label, [press, key] { press(key.word); })
                           .with({.tip = message("Press ", key.label, " (adds `", key.word, "` to the keys)")}));
   }

   buttons.push_back(nodes::button("Hold down", [press] { press(kHoldDown); })
                        .with({.tip = "Hold Down long enough to see the repeat"}));
   buttons.push_back(nodes::button("Clear", [this] { set_preview("script", ""); }));
   return nodes::rows(buttons, kButtonsPerRow);
}

Node MenuStylePanel::picture() const
{
   const json::Object* shown = style();
   bool is_on = shown != nullptr && menu_styles::has_menu(*shown);
   std::string summary = !is_on              ? ""
                         : !problem_.empty() ? problem_
                         : run_              ? run_->text()
                                             : "No preview: the style's font is no font of this manifest.";
   std::optional<Node> cursor;
   std::optional<Node> menu;

   if (run_ && !run_->cursors.empty())
   {
      size_t frame = std::min(static_cast<size_t>(bar_.frame()), run_->cursors.size() - 1);
      cursor = nodes::label(message("cursor ", run_->cursors[frame])).with({.key = "cursor at"});
      menu = nodes::scroll(nodes::picture(run_->draw(bar_.frame(), session().folder()), kZoom)
                              .with({.key = kPicture})).with({.fills = true});
   }

   return nodes::column({nodes::label(summary, style_of(!problem_.empty())).with({.key = kSummary}), cursor, menu})
      .with({.fills = true});
}

void MenuStylePanel::try_menu()
{
   run_.reset();
   font_.reset();
   problem_.clear();
   const json::Object* shown = style();

   if (shown != nullptr && menu_styles::has_menu(*shown))
   {
      StyleTexts::Font own = texts_->font(shown->text_or("font", ""));
      font_ = own.font;
      problem_ = own.problem;
   }

   if (font_ != nullptr)
   {
      try
      {
         MenuPreview given = MenuPreview::of(*shown);
         std::vector<std::string> items = given.items;

         if (items.empty() && given.kind == MenuPreview::kYesNo)
         {
            items.assign(MenuPreview::kAnswers.begin(), MenuPreview::kAnswers.end());
         }

         std::vector<CodePage::Codes> codes;
         std::ranges::transform(items, std::back_inserter(codes),
                                [this](const std::string& item) { return texts_->option(item); });
         run_ = MenuRun::of(*shown, *font_, codes, session().folder());
      }
      catch (const StudioError& e)
      {
         problem_ = e.what();
      }
   }

   int last = run_ && !run_->frames.empty() ? static_cast<int>(run_->frames.size()) - 1 : 0;
   bar_.set_range(0, last, last);
}

} // namespace jasper
