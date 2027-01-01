/// @file
/// Text box styles and menus: their settings and edits, and texts typed and menus run in them.
#include <algorithm>
#include <climits>

#include "assets/boxes/box_checks.h"
#include "assets/boxes/box_picture.h"
#include "assets/boxes/box_style.h"
#include "assets/boxes/box_styles.h"
#include "assets/boxes/typing_run.h"
#include "assets/menus/menu_keys.h"
#include "assets/menus/menu_preview.h"
#include "assets/menus/menu_run.h"
#include "assets/menus/menu_styles.h"
#include "assets/text_box_fonts.h"
#include "calls.h"
#include "compilers/assets/font_compiler.h"
#include "edit_run.h"
#include "pages/engine_folder.h"

namespace jasper::probe
{

namespace
{

using Edit = std::function<void(Document& manifest, const Arguments& given)>;

/// A font of the folder the comparison makes, or null.
std::shared_ptr<const CompiledFont> font_of(const std::filesystem::path& folder, const std::string& key,
                                            const std::filesystem::path& engine)
{
   static const std::map<std::string, std::string> kFiles = {
      {"font:UI", "ui.font.json"}, {"font:MENU", "menu.font.json"}, {"font:DEEP", "deep.font.json"}};
   auto file = kFiles.find(key);
   return file == kFiles.end() ? nullptr
                               : std::make_shared<const CompiledFont>(fonts::compile(
                                    folder / file->second, engine_folder::default_page(engine)));
}

json::Value look(Document& manifest, const Arguments& given)
{
   std::string key = given.text(0);
   const json::Object& style = box_styles::get(manifest.data(), key);
   std::filesystem::path folder = manifest.path().parent_path();
   auto font = font_of(folder, style.text_or("font", ""), given.engine());
   std::optional<PixelImage> strip = box_picture::arrow_strip(style, folder);
   box_styles::TableBox box = box_styles::table_box(style);
   WindowStorage storage = {box_style::window(style, "width"), box_style::window(style, "height")};
   json::Object numbers;

   for (const MenuSetting& setting : menu_styles::all())
   {
      if (setting.kind != MenuSetting::Kind::Sprite)
      {
         numbers.set(setting.name, menu_styles::numbers(style)[setting.name]);
      }
   }

   return json::Array
   {
      json::Array::of(box_checks::check(style, folder, nullptr, text_box_fonts::known(manifest))),
      json::Array::of(box_checks::check(style, folder, font.get())), digest(box_picture::draw(style, folder)),
      strip ? json::Value(digest(*strip)) : json::Value(), json::Array{box.width, box.lines}, storage.text(), numbers};
}

json::Value move_old(Document& manifest, const Arguments&)
{
   json::Array moved;

   for (const box_styles::Moved& style : box_styles::move_old_styles(manifest))
   {
      moved.add(json::Array{style.name, style.key, json::Array::of(style.dropped)});
   }

   return moved;
}

Operation quiet(Edit edit)
{
   return [edit = std::move(edit)](Document& manifest, const Arguments& given) -> json::Value
   {
      edit(manifest, given);
      return nullptr;
   };
}

box_styles::Colors colors(const Arguments& given, size_t index)
{
   return given[index].is_null() ? std::nullopt : std::optional(given.texts(index));
}

const Operations& operations()
{
   enum At : size_t
   {
      kKey,
      kA,
      kB,
      kC,
   };

   namespace box = box_styles;
   static const Operations kOperations = {
      {"add", [](auto& d, auto& a) { return json::Value(box::add(d, a.text(kKey), a.name(kA), a.name(kB))); }},
      {"remove", quiet([](auto& d, auto& a) { box::remove(d, a.text(kKey)); })},
      {"key", quiet([](auto& d, auto& a) { box::rename(d, a.text(kKey), a.text(kA)); })},
      {"font", quiet([](auto& d, auto& a) { box::set_font(d, a.text(kKey), a.name(kA).value_or("")); })},
      {"value", quiet([](auto& d, auto& a) { box::set_value(d, a.text(kKey), a.text(kA), a.text(kB), a[kC]); })},
      {"palette", quiet([](auto& d, auto& a) { box::set_palette(d, a.text(kKey), colors(a, kA)); })},
      {"frame_palette", quiet([](auto& d, auto& a) { box::set_frame_palette(d, a.text(kKey), colors(a, kA)); })},
      {"frame_image", quiet([](auto& d, auto& a) { box::set_frame_image(d, a.text(kKey), a.name(kA)); })},
      {"arrow", quiet([](auto& d, auto& a) { box::set_arrow(d, a.text(kKey), a[kA].object()); })},
      {"control_font", quiet([](auto& d, auto& a)
      {
         box::set_control_font(d, a.text(kKey), a.number(kA), a.name(kB).value_or(""));
      })},
      {"colors", quiet([](auto& d, auto& a) { box::set_preview_colors(d, a.text(kKey), a.texts(kA)); })},
      {"entries", quiet([](auto& d, auto& a) { box::set_frame_entries(d, a.text(kKey), a.numbers(kA)); })},
      {"move_old", move_old},
      {"menu", quiet([](auto& d, auto& a) { menu_styles::set_menu(d, a.text(kKey), a.flag(kA)); })},
      {"menu_value", quiet([](auto& d, auto& a) { menu_styles::set_value(d, a.text(kKey), a.text(kA), a[kB]); })},
      {"menu_preview", quiet([](auto& d, auto& a) { MenuPreview::set(d, a.text(kKey), a.text(kA), a[kB]); })},
      {"look", look},
   };
   return kOperations;
}

CodePage::Codes codes_of(const json::Value& list)
{
   CodePage::Codes codes;

   for (const json::Value& code : *list.array())
   {
      codes.push_back(static_cast<int>(*code.integer()));
   }

   return codes;
}

std::string pixels_digest(const TextWindow::Pixels& pixels)
{
   return digest(PixelImage{static_cast<int>(pixels.size()), 1, pixels});
}

json::Array frame_list(const std::vector<TypingRun::Pixels>& frames)
{
   json::Array list;
   std::ranges::for_each(frames, [&](const TypingRun::Pixels& frame) { list.add(pixels_digest(*frame)); });
   return list;
}

json::Value remark_of(const std::map<std::string, std::string>& remarks, const std::string& name)
{
   auto found = remarks.find(name);
   return found != remarks.end() && !found->second.empty() ? json::Value(found->second) : json::Value();
}

} // namespace

json::Value edit_boxes(const json::Object& request)
{
   return run_edits(request, operations());
}

json::Value list_box_settings(const json::Object& request)
{
   static constexpr std::array<const char*, 4> kKinds = {"Number", "Word", "Keys", "Sprite"};
   std::filesystem::path engine = *request.text("engine");
   json::Array boxes;
   json::Array menus;

   for (const BoxSetting& setting : box_settings::all())
   {
      boxes.add(json::Array{setting.group, setting.name, setting.missing, setting.lowest, setting.highest,
                            json::Array::of(setting.words),
                            remark_of(box_settings::remarks(engine, setting.group), setting.name)});
   }

   for (const MenuSetting& setting : menu_styles::all())
   {
      menus.add(json::Array{setting.name, kKinds.at(static_cast<size_t>(setting.kind)), setting.lowest,
                            setting.highest, json::Array::of(setting.words), setting.missing,
                            remark_of(menu_styles::remarks(engine), setting.name)});
   }

   return json::Array{boxes, menus};
}

json::Value type_text(const json::Object& request)
{
   const json::Object& style = *request.child("style");
   std::filesystem::path folder = *request.text("folder");
   std::filesystem::path engine = *request.text("engine");
   TypingOptions options = {*request.text("keys"), {}, {}, static_cast<int>(request.integer("most", 0)),
                                 static_cast<int>(request.integer("sound", 0))};

   for (const auto& [number, codes] : *request.child("placeholders"))
   {
      options.placeholders[std::stoi(number)] = codes_of(codes);
   }

   for (const auto& [number, font] : text_box_fonts::control_fonts(style))
   {
      options.fonts[number] = font_of(folder, font, engine);
   }

   auto font = font_of(folder, *style.text("font"), engine);
   CodePage::Codes codes = codes_of(request.get("codes"));
   TypingRun run = TypingRun::of(box_style::settings(style, folder), *font, codes, options);
   json::Array sounds;
   json::Array shown;

   for (const TextSound& sound : run.sounds)
   {
      sounds.add(json::Array{sound.frame, sound.name, sound.argument});
   }

   for (int frame : run.wait_frames())
   {
      box_picture::WindowPixels pixels = {run.width, run.height, run.frame_at(frame)};
      shown.add(digest(box_picture::draw(style, folder, pixels)));
   }

   return json::Object
   {
      {"size", json::Array{run.width, run.height}}, {"frames", frame_list(run.frames)},
      {"waits", number_list(run.waits)}, {"presses", number_list(run.presses)},
      {"done", run.done ? json::Value(*run.done) : json::Value()}, {"drawn", run.drawn}, {"sounds", sounds},
      {"text", run.text()}, {"width", line_width(*font, codes)}, {"shown", shown}};
}

json::Value run_menu(const json::Object& request)
{
   constexpr size_t kDrawnFrames = 7;
   const json::Object& style = *request.child("style");
   std::filesystem::path folder = *request.text("folder");
   std::vector<CodePage::Codes> items;
   std::ranges::transform(*request.array("items"), std::back_inserter(items), codes_of);
   auto font = font_of(folder, *style.text("font"), *request.text("engine"));
   MenuRun run = MenuRun::of(style, *font, items, folder);
   json::Array arrows;
   json::Array shown;

   for (const MenuArrows& arrow : run.arrows)
   {
      arrows.add(json::Array{arrow.has_up, arrow.has_down, arrow.up_shift, arrow.down_shift});
   }

   for (size_t frame = 0; frame < run.frames.size(); frame += kDrawnFrames)
   {
      shown.add(digest(run.draw(static_cast<int>(frame), folder)));
   }

   return json::Object
   {
      {"size", json::Array{run.width, run.height}}, {"frames", frame_list(run.frames)},
      {"cursors", number_list(run.cursors)}, {"scrolls", number_list(run.scrolls)}, {"text", run.text()},
      {"arrows", arrows},
      {"answer", run.answer ? json::Value(json::Array{run.answer->option, run.answer->frame}) : json::Value()},
      {"style", run.style}, {"shown", shown}};
}

json::Value parse_keys(const json::Object& request)
{
   return number_list(menu_keys::parse(*request.text("script"), INT_MAX));
}

} // namespace jasper::probe
