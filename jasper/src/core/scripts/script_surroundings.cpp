/// @file
/// See script_surroundings.h.
#include "scripts/script_surroundings.h"

#include <algorithm>
#include <utility>

#include "compilers/bestiaries/bestiary_names.h"
#include "errors.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "pages/project_manifest.h"
#include "scripts/asset_kinds.h"
#include "scripts/save_shapes.h"
#include "scripts/script_battle_reader.h"
#include "scripts/script_compiler.h"
#include "scripts/script_error.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kBattle = "battle";
constexpr const char* kBestiary = "bestiary";

ScriptWorld read_world(const std::filesystem::path& file)
{
   return ScriptWorld::read(json::load(file), [&](const std::string& map) -> std::optional<json::Object>
   {
      try
      {
         return json::load(file.parent_path() / map);
      }
      catch (const StudioError&)
      {
         return std::nullopt;
      }
   });
}

std::string counted(size_t errors, size_t warnings)
{
   return message(errors, " error(s), ", warnings, " warning(s)");
}

} // namespace

ScriptSurroundings::ScriptSurroundings(const json::Object& manifest, const std::filesystem::path& path,
                                       const std::filesystem::path& engine)
   : folder_(path.parent_path()), language_(ScriptMachine::of_engine(engine))
{
   std::optional<CodePage> page;

   if (std::optional<std::filesystem::path> project = project_manifest::find(path))
   {
      json::Object data = json::load(*project);
      page = project_manifest::code_page(data, *project);
   }

   page_ = std::make_shared<const CodePage>(page ? std::move(*page) : engine_folder::default_page(engine));

   const char* kind = "assets";

   try
   {
      if (std::string relative = manifest.text_or("assets", ""); !relative.empty())
      {
         assets_ = asset_kinds::read(folder_ / relative);
      }

      kind = "world";

      if (std::string relative = manifest.text_or("world", ""); !relative.empty())
      {
         world_ = read_world(folder_ / relative);
      }
   }
   catch (const StudioError& e)
   {
      problem_ = message("cannot read ", kind, " manifest: ", e.what());
   }

   bestiary_ = project_manifest::sibling(path, "scripts", kBestiary);
}

const ScriptLanguage& ScriptSurroundings::language() const
{
   return language_;
}

const std::shared_ptr<const CodePage>& ScriptSurroundings::page() const
{
   return page_;
}

ScriptBattle ScriptSurroundings::record(const json::Object& manifest) const
{
   return script_battle_reader::read_record(manifest, folder_);
}

std::unique_ptr<const ScriptCompiler> ScriptSurroundings::compile(const json::Object& manifest,
                                                                  const ScriptOutline::Texts& sources) const
{
   if (problem_)
   {
      throw DocumentError(*problem_);
   }

   ScriptCompiler::Inputs inputs = {[&](const std::string& path)
   {
      auto source = sources.find(path);

      if (source == sources.end())
      {
         throw DocumentError(message("cannot read ", path, ": there is no such text file"));
      }

      return source->second;
   }, page_};

   inputs.assets = assets_;
   inputs.world = world_;
   inputs.battle = [&]
   {
      const json::Value& named = manifest.get(kBattle);

      if (named.is_null())
      {
         return script_battle_reader::read_record(manifest, folder_);
      }

      if (named.text() == nullptr)
      {
         throw ScriptError("battle must name the game's battle manifest");
      }

      std::filesystem::path path = folder_ / *named.text();
      return script_battle_reader::read(path, path.string());
   };
   inputs.bestiary = [&]() -> std::optional<ScriptBestiary>
   {
      std::string named = manifest.text_or(kBestiary, "");

      if (!bestiary_ && named.empty())
      {
         return std::nullopt;
      }

      try
      {
         return bestiaries::Names::load(bestiary_.value_or(folder_ / named)).scripts;
      }
      catch (const ManifestError& e)
      {
         throw ScriptError(message("bestiary: ", e.what()));
      }
   };
   inputs.save_history = [&] { save_shapes::history(save_shapes::history_file(manifest, folder_)); };
   return std::make_unique<const ScriptCompiler>(manifest, language_, std::move(inputs));
}

ScriptCheck ScriptSurroundings::check(const json::Object& manifest, const ScriptOutline::Texts& sources) const
{
   ScriptCheck found;

   if (problem_)
   {
      found.diagnostics.push_back({true, *problem_, {}});
      found.summary = counted(1, 0);
      return found;
   }

   std::unique_ptr<const ScriptCompiler> compiled = compile(manifest, sources);
   const ScriptCompiler& made = *compiled;
   found.diagnostics = made.diagnostics();
   found.outline = ScriptOutline(made, sources);
   found.override_sets = world_ ? world_->override_sets : std::vector<std::string>();

   auto errors = static_cast<size_t>(std::ranges::count_if(found.diagnostics, &ScriptDiagnostic::is_error));
   size_t warnings = found.diagnostics.size() - errors;

   if (errors > 0 || !made.bank())
   {
      found.summary = counted(errors, warnings);
      return found;
   }

   found.bank = made.bank();
   found.summary = message(found.bank->script_count, " scripts, ", found.bank->flags.size(), " flags, ",
                           found.bank->variables.size(), " variables, ", found.bank->code.size(), " B code, ",
                           made.save_bytes(), " B save", warnings > 0 ? message(", ", warnings, " warning(s)") : "");
   return found;
}

} // namespace jasper
