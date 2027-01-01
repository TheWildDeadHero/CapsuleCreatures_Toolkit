/// @file
/// See box_styles.h.
#include "assets/boxes/box_styles.h"

#include <algorithm>
#include <cctype>

#include "assets/asset_list.h"
#include "assets/boxes/box_settings.h"
#include "assets/boxes/box_style.h"
#include "assets/text_box_fonts.h"
#include "compilers/assets/asset_expansion.h"
#include "compilers/assets/asset_input.h"
#include "compilers/assets/text_box_compiler.h"
#include "errors.h"
#include "game_text/text_format.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper::box_styles
{

namespace
{

constexpr unsigned char kLastAscii = 0x7F;

constexpr const char* kKeyPrefix = "text_box:";
constexpr const char* kOldStyles = "text_boxes";
constexpr const char* kFonts = "fonts";

/// The settings of an arrow's picture, sorted.
const std::vector<std::string> kArrowKeys = {"delay", "height", "image", "steps"};

void set_or_remove(json::Object& target, const std::string& name, const json::Value& value)
{
   if (value.is_null())
   {
      target.remove(name);
   }
   else
   {
      target.set(name, value);
   }
}

/// Sets a value of a part of the style; a part left empty goes.
void set_part(json::Object& style, const std::string& group, const std::string& name, const json::Value& value)
{
   json::Object& part = style.child_or_new(group);
   set_or_remove(part, name, value);

   if (part.empty())
   {
      style.remove(group);
   }
}

json::Array parsed(const std::vector<std::string>& colors)
{
   json::Array list;
   std::ranges::for_each(colors, [&](const std::string& color) { list.add(box_style::parse_color(color).text()); });
   return list;
}

json::Value checked_palette(const Colors& colors)
{
   // Entry 0 is clear, so a palette gives the others.
   constexpr size_t kMost = TextPens::kColors - 1;

   if (!colors)
   {
      return {};
   }

   if (colors->empty() || colors->size() > kMost)
   {
      throw DocumentError(message("a palette is 1-", kMost, " colours (#rrggbb) for entries 1-", kMost));
   }

   return parsed(*colors);
}

/// A path from the manifest's folder, without the parts that say nothing.
std::string tidy_path(const std::string& path)
{
   std::string text = trimmed(path);
   std::ranges::replace(text, '\\', '/');
   bool has_drive = text.size() > 1 && std::isalpha(static_cast<unsigned char>(text.front())) != 0 && text[1] == ':';

   if (text.empty() || text.front() == '/' || has_drive)
   {
      throw DocumentError("an image is a path relative to the manifest");
   }

   std::vector<std::string> parts = split(text, '/');
   std::erase_if(parts, [](const std::string& part) { return part.empty() || part == "."; });
   return parts.empty() ? "." : join(parts, "/");
}

json::Object new_style(const std::string& key, const std::optional<std::string>& font)
{
   json::Object style = {{"key", key}, {"kind", text_box_fonts::kKind}};

   if (font && !font->empty())
   {
      style.set("font", *font);
   }

   static constexpr std::pair<const char*, int> kWindow[] = {
      {"x", 2}, {"y", 15}, {"width", 26}, {"height", 4}, {"top", 1}, {"lines", 2}, {"background", 1}, {"ink", 2},
      {"shadow", 3},
   };
   json::Object window;
   std::ranges::for_each(kWindow, [&](const auto& setting) { window.set(setting.first, setting.second); });
   style.set(box_settings::kWindow, window);
   style.set(box_settings::kFrame, json::Object{{"pad_left", 1}});

   json::Array entries;
   json::Array colors;
   std::ranges::for_each(box_style::kNewEntries, [&](int entry) { entries.add(entry); });
   std::ranges::for_each(TextPens::kUsualColors, [&](Rgb color) { colors.add(color.text()); });
   json::Object preview = {{box_style::kFrameEntries, entries}, {box_style::kColors, colors}};
   style.set(box_style::kEditor, json::Object{{box_style::kPreview, preview}});
   return style;
}

/// The settings of an old style's part the engine has; the names of the others go to a list.
json::Object known_settings(const json::Object* old, const std::string& group, std::vector<std::string>& dropped)
{
   json::Object kept;

   if (old == nullptr)
   {
      return kept;
   }

   for (const auto& [name, value] : *old)
   {
      if (name == "arrow" && value.integer() != nullptr && *value.integer() == text_format::kEnd)
      {
         // The older way to say that there is none.
         continue;
      }

      const BoxSetting* setting = box_settings::find(group, name);

      if (setting != nullptr && setting->words.empty() &&
          asset_input::is_number(value, setting->lowest, setting->highest))
      {
         kept.set(name, value);
      }
      else
      {
         dropped.push_back(message(group, ".", name));
      }
   }

   return kept;
}

/// A key nothing has yet, made of an old style's name.
std::string key_for(const json::Object& manifest, const std::string& name)
{
   std::string made;

   for (char c : name)
   {
      auto byte = static_cast<unsigned char>(c);

      if (byte <= kLastAscii && std::isalnum(byte) != 0)
      {
         made += static_cast<char>(std::toupper(byte));
      }
      else if (!made.empty() && made.back() != '_')
      {
         made += '_';
      }
   }

   if (!made.empty() && made.back() == '_')
   {
      made.pop_back();
   }

   std::string wanted = kKeyPrefix + (made.empty() ? "STYLE" : made);
   std::string key = wanted;

   for (int number = kSecondNumber; asset_list::find(manifest, key) != nullptr; number++)
   {
      key = message(wanted, "_", number);
   }

   return key;
}

} // namespace

const json::Object& get(const json::Object& manifest, const std::string& key)
{
   const json::Object* found = asset_list::find(manifest, key);

   if (found == nullptr || !found->get("kind").is(text_box_fonts::kKind))
   {
      throw DocumentError(message("no text box style ", json::repr(key)));
   }

   return *found;
}

json::Object& edit(Document& manifest, const std::string& key)
{
   get(manifest.data(), key);
   return asset_list::edit(manifest, key);
}

std::string add(Document& manifest, const std::string& key, const std::optional<std::string>& font,
                const std::optional<std::string>& like)
{
   std::string full = full_key(key);
   asset_list::check_new_key(manifest.data(), full);
   json::Object added = like ? get(manifest.data(), *like) : new_style(full, font);
   added.set("key", full);

   if (font)
   {
      added.set("font", *font);
   }

   manifest.edit_data().array_or_new("assets").add(added);
   return full;
}

std::string full_key(const std::string& key)
{
   std::string name = trimmed(key);

   if (name.empty())
   {
      throw DocumentError("a style has a key (text_box:NAME)");
   }

   return name.starts_with(kKeyPrefix) ? name : kKeyPrefix + name;
}

void remove(Document& manifest, const std::string& key)
{
   get(manifest.data(), key);
   asset_list::remove(manifest, key);
}

void rename(Document& manifest, const std::string& key, const std::string& name)
{
   get(manifest.data(), key);
   asset_list::rename(manifest, key, full_key(name));
}

void set_font(Document& manifest, const std::string& key, const std::string& font)
{
   json::Object& style = edit(manifest, key);
   set_or_remove(style, "font", font.empty() ? json::Value() : json::Value(font));
}

void set_value(Document& manifest, const std::string& key, const std::string& group, const std::string& name,
               const json::Value& value)
{
   json::Object& style = edit(manifest, key);
   const BoxSetting* setting = box_settings::find(group, name);

   if (setting == nullptr)
   {
      throw DocumentError(message("the engine's text_box has no ", group, " setting ", json::repr(name)));
   }

   if (!setting->words.empty() && !value.is_null() &&
       (value.text() == nullptr || !contains(setting->words, *value.text())))
   {
      throw DocumentError(message(name, " is one of ", join(setting->words, ", ")));
   }

   if (setting->words.empty() && !value.is_null() && !asset_input::is_number(value, setting->lowest, setting->highest))
   {
      throw DocumentError(message(name, " is ", setting->lowest, "-", setting->highest));
   }

   set_part(style, group, name, value);
}

void set_palette(Document& manifest, const std::string& key, const Colors& colors)
{
   json::Object& style = edit(manifest, key);
   set_or_remove(style, box_style::kPalette, checked_palette(colors));
}

void set_frame_palette(Document& manifest, const std::string& key, const Colors& colors)
{
   json::Object& style = edit(manifest, key);
   set_part(style, box_settings::kFrame, box_style::kPalette, checked_palette(colors));
}

void set_frame_image(Document& manifest, const std::string& key, const std::optional<std::string>& path)
{
   json::Object& style = edit(manifest, key);
   set_part(style, box_settings::kFrame, box_style::kFrameImage,
            path ? json::Value(tidy_path(*path)) : json::Value());
}

void set_arrow(Document& manifest, const std::string& key, const json::Object* arrow)
{
   json::Object& style = edit(manifest, key);

   if (arrow == nullptr)
   {
      set_part(style, box_settings::kWindow, box_style::kArrowImage, {});
      return;
   }

   std::vector<std::string> unknown = arrow->keys();
   std::erase_if(unknown, [](const std::string& name) { return contains(kArrowKeys, name); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      throw DocumentError(message("an arrow image has no setting ", join(unknown, ", "), " (it takes ",
                                  join(kArrowKeys, ", "), ")"));
   }

   json::Object picture = *arrow;
   picture.set("image", tidy_path(arrow->get("image").is_truthy() ? json::words(arrow->get("image")) : ""));
   set_part(style, box_settings::kWindow, box_style::kArrowImage, picture);
}

void set_control_font(Document& manifest, const std::string& key, int number, const std::string& font)
{
   if (number < 0 || number >= text_boxes::kMaxFonts)
   {
      throw DocumentError(message("a Font control's number is 0-", text_boxes::kMaxFonts - 1));
   }

   json::Object& style = edit(manifest, key);
   set_part(style, kFonts, std::to_string(number), font.empty() ? json::Value() : json::Value(font));

   if (const json::Object* fonts = style.child(kFonts))
   {
      constexpr int kDecimal = 10;
      std::vector<json::Object::Entry> entries(fonts->begin(), fonts->end());
      std::ranges::stable_sort(entries, {}, [](const json::Object::Entry& entry)
      {
         return whole_number(entry.first, kDecimal).value_or(0);
      });
      json::Object ordered;
      std::ranges::for_each(entries, [&](const json::Object::Entry& entry) { ordered.set(entry.first, entry.second); });
      style.set(kFonts, ordered);
   }
}

void set_preview_colors(Document& manifest, const std::string& key, const std::vector<std::string>& colors)
{
   json::Object& preview = edit(manifest, key).child_or_new(box_style::kEditor).child_or_new(box_style::kPreview);

   if (colors.size() > TextPens::kColors)
   {
      throw DocumentError(message("colors are at most ", TextPens::kColors, " hex colours (#rrggbb)"));
   }

   preview.set(box_style::kColors, parsed(colors));
}

void set_frame_entries(Document& manifest, const std::string& key, const std::vector<int>& entries)
{
   json::Object& preview = edit(manifest, key).child_or_new(box_style::kEditor).child_or_new(box_style::kPreview);
   bool are_right = std::ranges::all_of(entries, [](int entry)
   {
      return entry >= 0 && entry < static_cast<int>(TextPens::kColors);
   });

   if (entries.size() != box_style::kNewEntries.size() || !are_right)
   {
      throw DocumentError(message("frame_entries are ", box_style::kNewEntries.size(),
                                  " palette entries (outer, inner)"));
   }

   json::Array list;
   std::ranges::for_each(entries, [&](int entry) { list.add(entry); });
   preview.set(box_style::kFrameEntries, list);
}

std::vector<const json::Object*> old_styles(const json::Object& manifest)
{
   const json::Object* editor = manifest.child(box_style::kEditor);
   return editor != nullptr ? editor->objects(kOldStyles) : std::vector<const json::Object*>();
}

std::vector<Moved> move_old_styles(Document& manifest)
{
   std::vector<Moved> moved;
   json::Object before = manifest.data();

   for (const json::Object* old : old_styles(before))
   {
      std::string name = json::words(old->get("name", "style"));
      Moved made = {name, key_for(manifest.data(), name), {}};
      json::Object asset = {{"key", made.key}, {"kind", text_box_fonts::kKind}};

      if (old->get("font").is_truthy())
      {
         asset.set("font", old->get("font"));
      }

      for (const char* group : {box_settings::kWindow, box_settings::kFrame})
      {
         if (json::Object kept = known_settings(old->child(group), group, made.dropped); !kept.empty())
         {
            asset.set(group, kept);
         }
      }

      if (const json::Object* preview = old->child(box_style::kPreview))
      {
         asset.set(box_style::kEditor, json::Object{{box_style::kPreview, *preview}});
      }

      manifest.edit_data().array_or_new("assets").add(asset);
      moved.push_back(std::move(made));
   }

   if (json::Object* editor = manifest.edit_data().edit_child(box_style::kEditor))
   {
      editor->remove(kOldStyles);

      if (editor->empty())
      {
         manifest.edit_data().remove(box_style::kEditor);
      }
   }

   return moved;
}

TableBox table_box(const json::Object& style)
{
   int width = box_style::window(style, "width") * box_limits::kTile - box_style::window(style, "left");
   return {std::max(width, 0), box_style::window(style, "lines")};
}

void fit_table(Document& table, const json::Object& style)
{
   TableBox fitted = table_box(style);
   const json::Object* old = table.data().child("box");
   json::Object box;

   if (old != nullptr && !old->get("font").is_null())
   {
      box.set("font", old->get("font"));
   }

   box.set("width", fitted.width);
   box.set("lines", fitted.lines);
   table.edit_data().set("box", box);

   try
   {
      asset_expansion::table_texts(table.data(), table.path());
   }
   catch (const ManifestError& e)
   {
      throw DocumentError(e.what());
   }
}

} // namespace jasper::box_styles
