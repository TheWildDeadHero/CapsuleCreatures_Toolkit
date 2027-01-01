/// @file
/// See world_scripts.h.
#include "world_edits/world_scripts.h"

#include <algorithm>

#include "errors.h"
#include "json/json_text.h"
#include "pages/project_manifest.h"
#include "scripts/script_language.h"
#include "scripts/script_machine.h"
#include "scripts/script_project.h"
#include "scripts/script_surroundings.h"
#include "text.h"
#include "worlds/world.h"

namespace jasper
{

namespace
{

constexpr const char* kScripts = "scripts";

WorldNames::Numbers numbered(const std::vector<std::string>& names)
{
   WorldNames::Numbers numbers;

   for (const std::string& name : names)
   {
      numbers.try_emplace(name, static_cast<int>(numbers.size()));
   }

   return numbers;
}

std::optional<std::filesystem::file_time_type> changed_at(const std::filesystem::path& file)
{
   std::error_code problem;
   std::filesystem::file_time_type time = std::filesystem::last_write_time(file, problem);
   return problem ? std::nullopt : std::optional(time);
}

/// The scripts, flags and variables of compiled scripts.
void take_bank(WorldScripts::Names& names, const ScriptBank& bank)
{
   for (int i = 0; i < bank.script_count; i++)
   {
      const ScriptBank::Script& script = bank.scripts[static_cast<size_t>(i)];
      names.scripts.push_back(script.name);

      if (script.waits)
      {
         names.waiting.insert(script.name);
      }
   }

   names.using_switches = bank.self_switch_users;
   names.flags = bank.flags;
   std::ranges::transform(bank.variables, std::back_inserter(names.variables), [](const ScriptBank::Variable& one)
   {
      return WorldScripts::Variable{one.name, one.lowest, one.highest};
   });
}

} // namespace

WorldNames WorldScripts::Names::checked() const
{
   WorldNames names;

   if (file)
   {
      names.source = file->filename().string();
      names.scripts = numbered(scripts);
      names.flags = numbered(flags);
      names.waiting = waiting;
      names.self_scripts = using_switches;

      for (const Variable& one : variables)
      {
         int id = static_cast<int>(names.variables.size());
         names.variables.try_emplace(one.name, WorldNames::Variable{id, one.lowest, one.highest});
      }
   }

   return names;
}

std::vector<std::string> WorldScripts::Names::variable_names() const
{
   std::vector<std::string> names;
   std::ranges::transform(variables, std::back_inserter(names), &Variable::name);
   return names;
}

WorldScripts::WorldScripts(World& world, EngineFinder engine)
   : world_(world),
     engine_(std::move(engine))
{
}

int WorldScripts::reading() const
{
   return reading_;
}

CodePage WorldScripts::page() const
{
   return engine_folder::default_page(engine_());
}

std::set<std::string> WorldScripts::keywords() const
{
   return ScriptLanguage(ScriptMachine::of_engine(engine_())).keywords;
}

std::optional<std::filesystem::path> WorldScripts::file() const
{
   const std::filesystem::path& world_file = world_.file().path();

   if (std::string own = world_.file().data().text_or(kScripts, ""); !own.empty())
   {
      return world_file.parent_path() / own;
   }

   return project_manifest::file_beside_world(world_file, kScripts);
}

const WorldScripts::Names& WorldScripts::names()
{
   std::optional<std::filesystem::path> manifest = file();

   if (!manifest)
   {
      read_at_.reset();
      found_ = {};
      found_.problem = "the world names no scripts manifest";
      return found_;
   }

   std::shared_ptr<Workspace> shared = world_.workspace();
   Times times = {changed_at(*manifest), changed_at(world_.file().path())};
   Revisions revisions;
   auto note = [&](const std::filesystem::path& path)
   {
      std::shared_ptr<Document> open = shared != nullptr ? shared->find(path) : nullptr;
      revisions.push_back(open != nullptr ? open->revision() : 0);
   };
   note(*manifest);

   try
   {
      for (const std::string& source : json::load(*manifest).texts("sources"))
      {
         times.push_back(changed_at(manifest->parent_path() / source));
         note(manifest->parent_path() / source);
      }
   }
   catch (const StudioError&)
   {
      // Reading it below gives the reason.
   }

   if (times != read_at_ || revisions != read_revisions_ || found_.file != manifest)
   {
      read_at_ = std::move(times);
      read_revisions_ = std::move(revisions);
      reading_++;
      found_ = read(*manifest);
   }

   return found_;
}

WorldScripts::Names WorldScripts::read(const std::filesystem::path& file) const
{
   Names names;
   names.file = file;
   std::string name = file.filename().string();

   try
   {
      ScriptProject project = world_.workspace() != nullptr ? ScriptProject::open(file, world_.workspace())
                                                               : ScriptProject::open(file);
      ScriptSurroundings surroundings(project.manifest(), file, engine_());
      ScriptCheck check = surroundings.check(project.manifest(), project.texts());

      if (check.bank)
      {
         take_bank(names, *check.bank);
         return names;
      }

      // The names are still good for picking; only checks have to wait.
      names.scripts = check.outline.names(ScriptOutline::Kind::Script);
      names.flags = check.outline.names(ScriptOutline::Kind::Flag);

      auto error = std::ranges::find_if(check.diagnostics, &ScriptDiagnostic::is_error);
      names.error = error != check.diagnostics.end() ? error->words() : "";
      names.problem = message(name, " does not compile: ", *names.error);
   }
   catch (const StudioError& e)
   {
      names.problem = message("cannot read ", name, ": ", e.what());
   }

   return names;
}

} // namespace jasper
