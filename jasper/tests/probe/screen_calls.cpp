/// @file
/// Screens: their tiles, maps and palettes, and the plans that set them up.
#include <algorithm>

#include "assets/asset_checks.h"
#include "assets/asset_list.h"
#include "assets/screens/map_entry.h"
#include "assets/screens/plans/plan_checks.h"
#include "assets/screens/plans/plan_edits.h"
#include "assets/screens/plans/plan_export.h"
#include "assets/screens/plans/plan_fields.h"
#include "assets/screens/plans/plan_files.h"
#include "assets/screens/plans/plan_memory.h"
#include "assets/screens/plans/plan_picture.h"
#include "assets/screens/plans/screen_plan.h"
#include "assets/screens/screen_graphics.h"
#include "assets/screens/screen_images.h"
#include "assets/screens/screen_pictures.h"
#include "calls.h"
#include "edit_run.h"
#include "files.h"
#include "text.h"

namespace jasper::probe
{

namespace
{

constexpr std::string_view kAssets = "capsule.assets/1";

/// Runs a change that gives nothing.
template <typename Change>
json::Value nothing(const Change& change)
{
   change();
   return nullptr;
}

ScreenGraphics graphics_of(Document& manifest, const Arguments& given)
{
   return {manifest, AssetRules::of(given.engine())};
}

std::vector<std::pair<std::string, json::Value>> fields_of(const json::Value& given)
{
   return {given.object()->begin(), given.object()->end()};
}

std::filesystem::path beside(const Document& document, const std::string& name)
{
   return document.path().parent_path() / name;
}

/// The fade style of a list: its step, calls, turns and rounding.
FadeStyle style_of(const json::Array& given)
{
   size_t at = 0;
   auto step = static_cast<int>(*given[at++].integer());
   auto finish = static_cast<int>(*given[at++].integer());
   bool is_alternating = *given[at++].flag();
   return {step, finish, is_alternating, *given[at].text()};
}

/// What a step on a plan works with.
struct OpenPlan
{
   PlanWords words;
   ScreenPlan plan;
   std::unique_ptr<Document> manifest;
   AssetRules rules;
   PlanAssets assets;

   OpenPlan(const Document& document, const std::filesystem::path& engine)
      : words(PlanWords::of(engine)), plan(document.data(), words),
        manifest(Document::open(plan_files::manifest_of(document), kAssets)), rules(AssetRules::of(engine)),
        assets(*manifest, rules)
   {
   }
};

json::Value draw(const Document& document, const Arguments& given)
{
   OpenPlan open(document, given.engine());
   size_t at = 0;
   bool is_later = given.flag(at++);
   std::optional<std::string> which = given.name(at++);
   int call = given.number(at++);
   plan_picture::View view = {is_later, which ? open.plan.fade_at(*which, call) : std::nullopt, given.flag(at)};
   return digest(plan_picture::draw(open.plan, open.assets, view));
}

json::Value paint(Document& document, const Arguments& given)
{
   size_t at = 0;
   std::string key = given.text(at++);
   int x = given.number(at++);
   int y = given.number(at++);
   int entry = given.number(at++);
   int w = given.number(at++);
   int h = given.number(at++);
   graphics_of(document, given).paint(key, entry, {x, y, w, h, given.number(at)});
   return nullptr;
}

json::Value preview(const Document& document, const Arguments& given)
{
   size_t at = 0;
   std::string key = given.text(at++);
   screen_pictures::Look look;
   look.palette = given.name(at++).value_or("");
   look.bank = given.number(at++);
   look.tiles = given.name(at++).value_or("");
   look.first_tile = given.number(at);
   return digest(screen_pictures::preview(document, key, AssetRules::of(given.engine()), look));
}

json::Value import_graphics(Document& document, const Arguments& given)
{
   size_t at = 0;
   std::string name = given.text(at++);
   std::filesystem::path path = beside(document, given.text(at++));
   bool is_screen = given.flag(at++);
   return json::Array::of(screen_images::import(document, AssetRules::of(given.engine()), name, path, is_screen,
                                                given.number(at)));
}

json::Value export_graphics(const Document& document, const Arguments& given)
{
   size_t at = 0;
   std::string key = given.text(at++);
   std::filesystem::path path = beside(document, given.text(at++));
   std::string palette = given.name(at++).value_or("");
   screen_images::export_tiles(document, AssetRules::of(given.engine()), key, path, palette, given.number(at));
   return nullptr;
}

json::Value set_item(Document& document, const Arguments& given)
{
   size_t at = 0;
   std::string section = given.text(at++);
   int index = given.number(at++);
   std::string key = given.text(at++);
   PlanEdits(document, PlanWords::of(given.engine())).set_item(section, index, key, given[at]);
   return nullptr;
}

} // namespace

json::Value edit_screen_graphics(const json::Object& request)
{
   static constexpr size_t kThird = 2;
   static const Operations kOperations = {
      {"new", [](Document& d, const Arguments& a) -> json::Value
       { return graphics_of(d, a).create(a.text(0), a.text(1)); }},
      {"fields", [](Document& d, const Arguments& a)
       { return nothing([&] { graphics_of(d, a).set_fields(a.text(0), fields_of(a[1])); }); }},
      {"shapes", [](Document& d, const Arguments& a)
       { return nothing([&] { graphics_of(d, a).set_shapes(a.text(0), a[1]); }); }},
      {"color", [](Document& d, const Arguments& a)
       { return nothing([&] { graphics_of(d, a).set_color(a.text(0), a.number(1), a[kThird]); }); }},
      {"banks", [](Document& d, const Arguments& a)
       { return nothing([&] { graphics_of(d, a).set_banks(a.text(0), a.number(1)); }); }},
      {"to_cells", [](Document& d, const Arguments& a)
       { return nothing([&] { graphics_of(d, a).to_cells(a.text(0)); }); }},
      {"paint", paint},
      {"rows", [](Document& d, const Arguments& a)
       { return nothing([&] { graphics_of(d, a).set_rows(a.text(0), a.number(1)); }); }},
      {"import", import_graphics},
      {"export", export_graphics},
      {"preview", preview},
      {"rename", [](Document& d, const Arguments& a)
       { return nothing([&] { asset_list::rename(d, a.text(0), a.text(1)); }); }},
      {"remove", [](Document& d, const Arguments& a)
       { return nothing([&] { asset_list::remove(d, a.text(0)); }); }},
   };
   return run_edits(request, kOperations);
}

json::Value edit_screen_plan(const json::Object& request)
{
   static constexpr size_t kThird = 2;
   static PlanWords words;
   words = PlanWords::of(*request.text("engine"));
   static const Operations kOperations = {
      {"add", [](Document& d, const Arguments& a) -> json::Value
       { return PlanEdits(d, words).add_item(a.text(0), fields_of(a[1])); }},
      {"set", set_item},
      {"remove", [](Document& d, const Arguments& a)
       { return nothing([&] { PlanEdits(d, words).remove_item(a.text(0), a.number(1)); }); }},
      {"move", [](Document& d, const Arguments& a) -> json::Value
       { return PlanEdits(d, words).move_item(a.text(0), a.number(1), a.number(kThird)); }},
      {"mode", [](Document& d, const Arguments& a)
       { return nothing([&] { PlanEdits(d, words).set_mode(a.number(0)); }); }},
      {"name", [](Document& d, const Arguments& a)
       { return nothing([&] { PlanEdits(d, words).set_name(a.text(0)); }); }},
      {"steps", [](Document& d, const Arguments& a)
       { return nothing([&] { PlanEdits(d, words).set_steps(a.texts(0)); }); }},
      {"transition", [](Document& d, const Arguments& a)
       { return nothing([&] { PlanEdits(d, words).set_transition(a.text(0), a[1]); }); }},
      {"style", [](Document& d, const Arguments& a)
       {
          return nothing([&]
          {
             const json::Array* style = a[0].array();
             PlanEdits(d, words).set_fade_style(style != nullptr ? std::optional(style_of(*style)) : std::nullopt);
          });
       }},
      {"exit", [](Document& d, const Arguments& a)
       { return nothing([&] { PlanEdits(d, words).set_exit(a.text(0), a.text(1)); }); }},
      {"check", [](Document& d, const Arguments& a) -> json::Value
       {
          OpenPlan open(d, a.engine());
          json::Array found;
          std::ranges::for_each(plan_checks::check(open.plan, *open.manifest, open.rules, a.flag(0)),
                                [&](const PlanProblem& problem) { found.add(problem.text()); });
          return found;
       }},
      {"lines", [](Document& d, const Arguments& a) -> json::Value
       {
          OpenPlan open(d, a.engine());
          return json::Array::of(PlanMemory(open.plan, open.assets, a.flag(0)).lines());
       }},
      {"draw", draw},
      {"exit_frames", [](Document& d, const Arguments&) -> json::Value
       {
          ScreenPlan plan(d.data(), words);
          json::Array frames;
          std::ranges::for_each(plan.exit().frames(plan.out_calls()), [&](const auto& frame)
                                { frames.add(json::Array{frame.first, frame.second}); });
          return frames;
       }},
      {"export", [](Document& d, const Arguments&) -> json::Value
       { return plan_export::header(ScreenPlan(d.data(), words), d.path().filename().string()); }},
      {"storage", [](Document& d, const Arguments&) -> json::Value
       { return ScreenPlan(d.data(), words).window_tiles(); }},
   };
   return run_edits(request, kOperations);
}

json::Value parse_map_entry(const json::Object& request)
{
   return MapEntry::parse(*request.text("text"), *request.get("affine").flag());
}

json::Value show_map_entry(const json::Object& request)
{
   return MapEntry::text_of(static_cast<int>(request.integer("entry", 0)), *request.get("affine").flag());
}

json::Value run_fade(const json::Object& request)
{
   FadeStyle style = style_of(*request.array("style"));
   std::optional<PlanFade> fade = PlanFade::of(request.get("fade"));
   auto from = static_cast<int>(request.integer("from", 0));
   auto to = static_cast<int>(request.integer("to", 0));
   json::Array frames;

   for (auto [background, sprites] : fade ? fade->frames(style) : std::vector<PlanFade::Amounts>())
   {
      frames.add(json::Array{background, sprites, PlanFade::blend(from, to, background, style.rounding)});
   }

   return frames;
}

json::Value list_plan_fields(const json::Object& request)
{
   PlanWords words = PlanWords::of(*request.text("engine"));
   json::Array fields;

   for (const std::string section : plan_fields::kSections)
   {
      const std::vector<PlanField>& all = plan_fields::of(section);

      for (const PlanField& field : all)
      {
         bool has_words = field.words != PlanField::Words::None;
         fields.add(json::Array{field.key, field.missing, field.help, field.lowest, field.highest,
                                has_words ? join(field.words_of(words), ",") : field.asset_kind});
      }
   }

   return fields;
}

json::Value create_plan(const json::Object& request)
{
   std::filesystem::path manifest = *request.text("path");
   std::filesystem::path made = plan_files::create(manifest, PlanWords::of(*request.text("engine")),
                                                   *request.text("name"));
   json::Array files;
   std::ranges::for_each(plan_files::of(manifest), [&](const auto& path) { files.add(path.string()); });
   return json::Object{{"text", read_text_file(made)},
                       {"manifest", plan_files::manifest_of(*Document::open(made, ScreenPlan::kSchema)).string()},
                       {"files", files}};
}

} // namespace jasper::probe
