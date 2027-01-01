/// @file
/// See text_panel.h.
#include "asset_panels/text_panel.h"

#include <algorithm>
#include <array>

#include "asset_panels/text_colors.h"
#include "assets/asset_list.h"
#include "assets/texts/credits_text.h"
#include "assets/texts/page_text.h"
#include "assets/texts/screen_picture.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kTextKind = "text";
constexpr float kListWidth = 30;
constexpr int kZoom = 2;

/// Cells of a line in the cutscene's box.
constexpr size_t kBoxColumns = 27;

/// The cell in the middle of the screen.
constexpr int kCenterColumn = 15;
constexpr int kCenterRow = 8;

/// A way the game shows a text.
struct Layout
{
   const char* name;
   size_t columns;   ///< Cells of a line.
   PixelImage (*draw)(const PageFont& font, const std::string& text);
};

constexpr std::array<Layout, 3> kLayouts = {{
   {"Text box (cutscene)", kBoxColumns, &screen_picture::text_box},
   {"Layer, left", page_text::kScreenColumns - 1, [](const PageFont& font, const std::string& text)
   {
      return screen_picture::text_layer(font, text, 1, 1);
   }},
   {"Layer, centred", page_text::kScreenColumns, [](const PageFont& font, const std::string& text)
   {
      return screen_picture::text_layer(font, text, kCenterColumn, kCenterRow, screen_picture::Align::Center);
   }},
}};

} // namespace

TextPanel::TextPanel(AssetSession& session) : AssetPanel(session)
{
}

std::vector<std::string> TextPanel::keys() const
{
   std::vector<std::string> found = asset_list::keys(manifest().data(), kTextKind);
   std::erase_if(found, [](const std::string& key) { return credits_text::is_credits_key(key); });
   return found;
}

void TextPanel::documents_changed()
{
   key_ = kept_choice(keys(), key_);
}

Node TextPanel::view()
{
   const json::Object* asset = asset_list::find(manifest().data(), key_);
   std::string text = asset != nullptr ? asset->text_or("text", "") : "";
   return nodes::split(true, {text_list().with({.width = kListWidth}), editor(text).with({.fills = true}),
                              preview(text).with({.fills = true})}).with({.fills = true});
}

Node TextPanel::text_list()
{
   std::vector<ListEntry> entries;
   std::ranges::transform(keys(), std::back_inserter(entries),
                          [this](const std::string& key) { return entry_of(key); });
   return nodes::column({
      nodes::label("Texts"),
      nodes::list(std::move(entries), key_, [this](const std::string& key)
      {
         key_ = key;
         refresh();
      }).with({.key = kTexts, .fills = true}),
      nodes::row({
         nodes::button("New...", [this] { ask_new(); }),
         nodes::button("Rename...", [this] { ask_rename(); }).with({.enabled = !key_.empty()}),
         nodes::button("Delete", [this]
         {
            edit("Delete text", [this] { asset_list::remove(manifest(), key_); });
         }).with({.enabled = !key_.empty()}),
      }),
   });
}

Node TextPanel::editor(const std::string& text)
{
   std::shared_ptr<const CodePage> page = session().page_font().page;
   std::vector<std::string> messages = page_text::check(*page, text, kLayouts[layout_].columns);
   bool is_error = std::ranges::any_of(messages, [](const std::string& line)
   {
      return line.starts_with(page_text::kError);
   });

   Node field = nodes::lines(text, [this, key = key_](const std::string& typed) { set_text(key, typed); });
   std::get<CodeNode>(field.kind).color = [page](const std::string& shown)
   {
      return text_colors::unmapped(*page, shown);
   };

   return nodes::column({
      field.with({.key = kText + key_, .enabled = !key_.empty(), .fills = true}),
      nodes::label(messages.empty() ? "Fits." : join(messages, "\n"), style_of(is_error)).with({.key = "checks"}),
   });
}

Node TextPanel::preview(const std::string& text)
{
   std::vector<std::string> names;
   std::ranges::transform(kLayouts, std::back_inserter(names), &Layout::name);
   std::optional<Node> picture;

   if (!key_.empty())
   {
      picture = nodes::picture(kLayouts[layout_].draw(session().page_font(), text), kZoom).with({.key = kPreview});
   }

   return nodes::column({
      nodes::choice_at("Shown as", std::move(names), static_cast<int>(layout_), [this](int place)
      {
         layout_ = static_cast<size_t>(place);
         refresh();
      }),
      picture,
   });
}

void TextPanel::set_text(const std::string& key, const std::string& text)
{
   const json::Object* asset = asset_list::find(manifest().data(), key);

   if (asset != nullptr && asset->text_or("text", "") != text)
   {
      edit_typed("Edit text", [&] { page_text::set_text(manifest(), key, text); });
   }
}

void TextPanel::ask_new()
{
   ask_name("New text", "Key", "text:NEW TEXT", [this](const std::string& key)
   {
      if (edit("New text", [&]
      {
         asset_list::add(manifest(), {{"key", key}, {"kind", kTextKind}, {"text", ""}});
      }))
      {
         key_ = key;
         refresh();
      }
   });
}

void TextPanel::ask_rename()
{
   ask_name("Rename text", "Key", key_, [this, old = key_](const std::string& key)
   {
      if (key != old && edit("Rename text", [&] { asset_list::rename(manifest(), old, key); }))
      {
         key_ = key;
         refresh();
      }
   });
}

} // namespace jasper
