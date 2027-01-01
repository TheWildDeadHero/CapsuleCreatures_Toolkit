/// @file
/// What the Project page does, for the comparison with the Python editor.
#include <functional>
#include <map>

#include "calls.h"
#include "compilers/field_profile_check.h"
#include "documents/document.h"
#include "errors.h"
#include "files.h"
#include "project/build_memory.h"
#include "project/build_usage.h"
#include "project/code_page_edits.h"
#include "project/field_sections.h"
#include "project/frame_tree.h"
#include "project/game_texts.h"
#include "project/project_build.h"
#include "scripts/script_language.h"

namespace jasper::probe
{

namespace
{

/// A text, or nothing for null.
std::optional<std::string> optional_text(const json::Object& request, const char* key)
{
   const std::string* text = request.text(key);
   return text != nullptr ? std::optional(*text) : std::nullopt;
}

json::Value or_null(const std::optional<std::string>& text)
{
   return text ? json::Value(*text) : json::Value();
}

frame_tree::Path path_of(const json::Object& request)
{
   frame_tree::Path path;
   const json::Array* given = request.array("at");

   for (const json::Value& place : given != nullptr ? *given : json::Array())
   {
      path.push_back(static_cast<size_t>(place.whole().value_or(0)));
   }

   return path;
}

json::Value path_value(const frame_tree::Path& path)
{
   json::Array places;

   for (size_t place : path)
   {
      places.add(static_cast<int64_t>(place));
   }

   return places;
}

json::Array rows_of(const std::vector<frame_tree::Node>& nodes)
{
   json::Array rows;

   for (const frame_tree::Node& node : nodes)
   {
      rows.add(json::Array{path_value(node.path), node.label});

      for (const json::Value& inner : rows_of(node.nodes))
      {
         rows.add(inner);
      }
   }

   return rows;
}

/// What the tabs read from a profile.
json::Value sections_of(const json::Object& profile)
{
   namespace sections = field_sections;
   json::Array steps;

   for (const sections::Step& step : sections::steps(profile))
   {
      steps.add(json::Array{step.item, or_null(step.hook)});
   }

   json::Array scripts, cells;

   for (const char* key : {sections::kStart, sections::kEnd, sections::kStop, sections::kRelease})
   {
      scripts.add(or_null(sections::script_hook(profile, key)));
   }

   for (const field_profile_check::CellHook& hook : field_profile_check::kCellHooks)
   {
      cells.add(or_null(sections::cell_hook(profile, hook.key)));
   }

   scripts.add(sections::spotters_stop(profile));
   sections::FadeIn fade_in = sections::fade_in(profile);
   return json::Array{sections::fade_style(profile), steps, json::Array::of(sections::no_step_on(profile)),
                      or_null(sections::intent(profile)), or_null(sections::warp_starting(profile)),
                      sections::load_frames(profile), json::Array{or_null(fade_in.condition), fade_in.step}, scripts,
                      cells};
}

using Change = std::function<json::Value(json::Object& profile, const json::Object& request)>;

const std::map<std::string, Change>& field_changes()
{
   namespace sections = field_sections;
   using Object = json::Object;
   using Value = json::Value;

   auto part = [](const Object& request) { return optional_text(request, "part"); };
   auto name = [](const Object& request) { return optional_text(request, "name"); };
   auto key = [](const Object& request) { return request.text_or("key", ""); };
   auto number = [](const Object& request) { return request.integer("number", 0); };
   auto is_on = [](const Object& request) { return request.get("on").is_truthy(); };

   static const std::map<std::string, Change> kChanges = {
      {"insert", [=](Object& p, const Object& r)
      {
         return path_value(frame_tree::insert(p, part(r), path_of(r), r.get("item")));
      }},
      {"branch", [=](Object& p, const Object& r)
      {
         return path_value(frame_tree::add_branch(p, part(r), path_of(r), name(r)));
      }},
      {"condition", [=](Object& p, const Object& r)
      {
         frame_tree::set_condition(p, part(r), path_of(r), r.text_or("name", ""));
         return Value();
      }},
      {"remove", [=](Object& p, const Object& r)
      {
         frame_tree::remove(p, part(r), path_of(r));
         return Value();
      }},
      {"move", [=](Object& p, const Object& r)
      {
         return path_value(frame_tree::move(p, part(r), path_of(r), static_cast<int>(number(r))));
      }},
      {"add part", [=](Object& p, const Object& r) { frame_tree::add_part(p, r.text_or("name", "")); return Value(); }},
      {"remove part", [=](Object& p, const Object& r)
      {
         frame_tree::remove_part(p, r.text_or("name", ""));
         return Value();
      }},
      {"intent", [=](Object& p, const Object& r) { sections::set_intent(p, name(r)); return Value(); }},
      {"style", [=](Object& p, const Object& r) { sections::set_fade_style(p, name(r).value_or("")); return Value(); }},
      {"fade number", [=](Object& p, const Object& r)
      {
         sections::set_fade_number(p, key(r), number(r));
         return Value();
      }},
      {"fade flag", [=](Object& p, const Object& r) { sections::set_fade_flag(p, key(r), is_on(r)); return Value(); }},
      {"warp choice", [=](Object& p, const Object& r)
      {
         sections::set_warp_choice(p, key(r), r.text_or("name", ""));
         return Value();
      }},
      {"warp hooks", [=](Object& p, const Object& r)
      {
         sections::set_warp_hooks(p, key(r), r.texts("names"));
         return Value();
      }},
      {"warp hook", [=](Object& p, const Object& r) { sections::set_warp_hook(p, key(r), name(r)); return Value(); }},
      {"load frames", [=](Object& p, const Object& r) { sections::set_load_frames(p, number(r)); return Value(); }},
      {"load hook", [=](Object& p, const Object& r)
      {
         sections::set_load_frame_hook(p, number(r), name(r));
         return Value();
      }},
      {"field runs", [=](Object& p, const Object& r) { sections::set_field_runs(p, is_on(r)); return Value(); }},
      {"fade in", [=](Object& p, const Object& r) { sections::set_fade_in(p, {name(r), number(r)}); return Value(); }},
      {"starting", [=](Object& p, const Object& r) { sections::set_warp_starting(p, name(r)); return Value(); }},
      {"add step", [=](Object& p, const Object& r)
      {
         return Value(static_cast<int64_t>(sections::add_step(p, {key(r), name(r)})));
      }},
      {"remove step", [=](Object& p, const Object& r)
      {
         sections::remove_step(p, static_cast<size_t>(number(r)));
         return Value();
      }},
      {"move step", [=](Object& p, const Object& r)
      {
         size_t place = static_cast<size_t>(number(r));
         return Value(static_cast<int64_t>(sections::move_step(p, place, is_on(r) ? 1 : -1)));
      }},
      {"no step", [=](Object& p, const Object& r) { sections::set_no_step_on(p, r.texts("names")); return Value(); }},
      {"script hook", [=](Object& p, const Object& r)
      {
         sections::set_script_hook(p, key(r), name(r));
         return Value();
      }},
      {"cell hook", [=](Object& p, const Object& r)
      {
         sections::set_cell_hook(p, key(r), name(r));
         return Value();
      }},
      {"spotters", [=](Object& p, const Object& r) { sections::set_spotters_stop(p, is_on(r)); return Value(); }},
   };
   return kChanges;
}

} // namespace

json::Value edit_field(const json::Object& request)
{
   json::Object profile = *request.child("data");
   json::Value made = field_changes().at(request.text_or("do", ""))(profile, request);
   std::optional<std::string> part = optional_text(request, "part");
   return json::Array{profile, made, rows_of(frame_tree::read(profile, part)), sections_of(profile),
                      or_null(field_profile_check::problem(profile))};
}

json::Value edit_code_page(const json::Object& request)
{
   json::Object page = *request.child("data");
   std::string call = request.text_or("do", "");
   std::string text = request.text_or("text", "");
   int code = static_cast<int>(request.integer("code", 0));

   if (call == "set")
   {
      code_page_edits::set_code(page, code, text);
   }
   else if (call == "unset")
   {
      code_page_edits::unset_code(page, code);
   }
   else if (call == "alias")
   {
      code_page_edits::set_alias(page, text, request.text_or("target", ""));
   }
   else
   {
      code_page_edits::remove_alias(page, text);
   }

   return page;
}

json::Value read_game_texts(const json::Object& request)
{
   std::filesystem::path manifest = request.text_or("path", "");
   std::filesystem::path engine = request.text_or("engine", "");
   json::Object project = Document::open(manifest, "capsule.project/1")->data();
   json::Array texts;
   json::Array missing;
   std::vector<game_texts::Use> uses =
      game_texts::of_project(project, manifest, ScriptLanguage(ScriptMachine::of_engine(engine)));

   for (const game_texts::Use& use : uses)
   {
      texts.add(json::Array{use.where, use.text, use.has_markup});
   }

   CodePage page = code_page_edits::check(*request.child("page"));

   for (const auto& [character, places] : game_texts::missing(uses, page))
   {
      missing.add(json::Array{character, json::Array::of(places)});
   }

   return json::Array{texts, missing,
                      code_page_edits::font_problem(code_page_edits::font_files(project, manifest, engine), page)};
}

json::Value edit_build_settings(const json::Object& request)
{
   Document project(json::Object({{"schema", "capsule.project/1"}, {"build", request.get("build")}}), "project.json",
                    "capsule.project/1");
   std::string key = request.text_or("key", "");
   request.get("value").is_null() ? project_build::clear(project, key)
                                  : project_build::set(project, key, request.get("value"));
   json::Array problems;

   for (const project_build::Problem& problem : project_build::problems(project))
   {
      problems.add(json::Array{problem.is_error ? "error" : "warning", problem.text});
   }

   json::Array rows;

   for (const project_build::Row& row : project_build::rows(project))
   {
      rows.add(json::Array{row.setting->key, row.value, row.is_given, or_null(row.error)});
   }

   return json::Array{project.data().get("build"), problems, rows};
}

json::Value read_build_usage(const json::Object& request)
{
   std::filesystem::path engine = request.text_or("engine", "");
   BuildUsage usage = build_usage::read(request.text_or("build", ""), request.text_or("game", ""), engine);
   const json::Object* given = request.child("manifest");
   std::optional<json::Object> manifest = given != nullptr ? std::optional(*given) : std::nullopt;
   json::Array modules;
   json::Array operations;
   json::Array effects;
   json::Array findings;

   for (const ModuleUsage& row : build_usage::modules(usage, manifest))
   {
      json::Value bytes = row.gba_bytes ? json::Value(*row.gba_bytes) : json::Value();
      modules.add(json::Array{row.name, json::Array::of(row.used_by), row.is_excludable, row.is_suggested,
                              row.is_called, row.is_excluded, bytes});
   }

   for (const ItemUsage& row : build_usage::script_operations(usage, manifest, engine))
   {
      operations.add(json::Array{row.name, row.uses, row.is_suggested, row.is_excluded});
   }

   for (const ItemUsage& row : build_usage::effect_items(usage, manifest, engine))
   {
      effects.add(json::Array{row.list, row.name, row.uses, row.is_suggested, row.is_excluded, row.is_core});
   }

   for (const BuildUsage::Finding& finding : usage.findings)
   {
      findings.add(json::Array{finding.level, finding.text});
   }

   build_usage::Chosen chosen;

   for (const auto& [list, names] : *request.child("chosen"))
   {
      chosen[list] = names.array()->texts();
   }

   return json::Array{modules, operations, effects, findings, build_usage::make_manifest(usage, chosen, manifest)};
}

json::Value read_build_memory(const json::Object& request)
{
   std::filesystem::path build = request.text_or("build", "");
   std::filesystem::path engine = request.text_or("engine", "");
   build_memory::Settings settings = build_memory::settings(build, engine);
   json::Array programs;
   build_memory::Reports log = build_memory::read_log(request.text_or("log", ""));

   for (const build_memory::Report& report : log.programs)
   {
      programs.add(json::Array{report.name, report.ewram_free(), report.stack, report.reserve, report.fits(),
                               json::Array::of(report.problems()),
                               build_memory::arena_share(report, request.integer("arena", 0))});
   }

   std::string change = request.text_or("do", "");
   int64_t bytes = request.integer("bytes", 0);

   if (change == "checks")
   {
      build_memory::set_checks(build, bytes > 0);
   }
   else if (change == "reserve")
   {
      build_memory::set_reserve(build, bytes);
   }
   else
   {
      build_memory::set_arena(build, bytes > 0 ? std::optional(bytes) : std::nullopt);
   }

   json::Value arena = settings.arena ? json::Value(*settings.arena) : json::Value();
   return json::Array{json::Array{settings.has_checks, settings.reserve, arena, settings.is_gba}, programs,
                      json::Array::of(log.notes), read_text_file(build / "CMakeCache.txt")};
}

} // namespace jasper::probe
