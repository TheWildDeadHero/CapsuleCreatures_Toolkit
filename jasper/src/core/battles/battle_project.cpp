/// @file
/// See battle_project.h.
#include "battles/battle_project.h"

#include <algorithm>

#include "battles/battle_kinds.h"
#include "battles/blank_battle.h"
#include "battles/battle_split.h"
#include "battles/targets.h"
#include "collections.h"
#include "battles/logic/logic_cache.h"
#include "compilers/battle_manifest.h"
#include "compilers/battles/battle_info.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "files.h"
#include "pages/project_manifest.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kRulesetFile = "ruleset.json";
constexpr const char* kStructureFile = "structure.json";
constexpr const char* kRuleset = "ruleset";
constexpr const char* kBenchSchema = "capsule.bench/1";
constexpr const char* kTerms = "terms";
constexpr const char* kText = "text";

std::unique_ptr<Document> open_source(const std::filesystem::path& path, std::string_view schema)
{
   std::string text = read_text_file(path);

   if (!is_utf8(text))
   {
      deny(path.string(), ": not UTF-8 text");
   }

   return Document::of_text(path, schema, std::move(text));
}

bool is_structure_key(std::string_view key)
{
   return contains(battle_manifest::structure_keys(), key);
}

} // namespace

NeedsSplitError::NeedsSplitError(const std::filesystem::path& path, const std::vector<std::string>& keys) :
   DocumentError(message(path.filename().string(), ": single-file battle data (the structure keys ", join(keys, ", "),
                         " are inline); split it into ", path.filename().string(), " + ",
                         battle_split::structure_file(path), " (capsule-studio battle ", path.string(),
                         " split) to open it"))
{
}

// -- LiveData ---------------------------------------------------------------------------------------------------------

LiveData::LiveData(json::Object& content, json::Object& structure) : content_(content), structure_(structure)
{
}

json::Object& LiveData::holder(std::string_view key) const
{
   return is_structure_key(key) ? structure_ : content_;
}

std::vector<json::Object*> LiveData::objects(std::string_view key) const
{
   return edit_objects(holder(key), key);
}

json::Object* LiveData::child(std::string_view key) const
{
   return holder(key).edit_child(key);
}

json::Array* LiveData::array(std::string_view key) const
{
   return holder(key).edit_array(key);
}

// -- Opening ----------------------------------------------------------------------------------------------------------

BattleProject::BattleProject(const std::filesystem::path& path, std::shared_ptr<Workspace> workspace,
                             EngineFinder engine) :
   workspace_(std::move(workspace)), engine_(std::move(engine)),
   battle_(workspace_->open(path, battle_manifest::kSchema)), logic_cache_(std::make_shared<LogicCache>())
{
   open_ruleset(path);
   open_structure(path);
   open_effects(path);
   battle_->set_partners({structure_});
   structure_->set_partners({battle_});

   for (Document* document : {battle_.get(), ruleset_.get(), structure_.get()})
   {
      document->set_groups_edits(true);
   }
}

void BattleProject::create(const std::filesystem::path& path, const std::string& name)
{
   std::filesystem::path folder = full_path(path).parent_path();
   std::filesystem::path structure = folder / kStructureFile;
   std::filesystem::path ruleset = folder / kRulesetFile;

   for (const std::filesystem::path& file : {path, structure, ruleset})
   {
      if (is_there(file))
      {
         deny(file.string(), " already exists");
      }
   }

   json::Object battle = blank_battle::battle();
   battle.set("id", name);
   json::save(structure, blank_battle::structure());
   json::save(ruleset, blank_battle::ruleset());
   json::save(path, battle);
}

void BattleProject::open_ruleset(const std::filesystem::path& path)
{
   const std::string* rules = battle_->data().text(kRuleset);

   if (rules == nullptr)
   {
      deny(path.string(), ": ruleset must name a ", ruleset_compiler::kSchema, " file");
   }

   std::filesystem::path file = real_path(battle_->path().parent_path() / *rules);
   ruleset_ = is_there(file) || workspace_->find(file) != nullptr
                 ? workspace_->open(file, ruleset_compiler::kSchema)
                 : started(std::make_shared<Document>(blank_battle::ruleset(), file, ruleset_compiler::kSchema));
}

void BattleProject::open_structure(const std::filesystem::path& path)
{
   const json::Value& name = battle_->data().get(battle_manifest::kStructureKey);

   if (name.is_null())
   {
      std::vector<std::string> own = kept(battle_manifest::structure_keys(), [this](const std::string& key)
      {
         return battle_->data().contains(key);
      });

      if (!own.empty())
      {
         throw NeedsSplitError(battle_->path(), own);
      }

      deny(path.string(), ": ", battle_manifest::kStructureKey, " must name a ", battle_manifest::kStructureSchema,
           " file");
   }

   structure_ = open_part(named_file(name, battle_manifest::kStructureKey), battle_manifest::kStructureSchema);
}

void BattleProject::open_effects(const std::filesystem::path& path)
{
   const json::Object& data = battle_->data();

   if (data.contains(kEffects) && data.array(kEffects) == nullptr)
   {
      deny(path.string(), ": ", kEffects, " must list effect sources (paths ending in ", kEffectSuffix, ")");
   }

   for (const json::Value& listed : data.array(kEffects) != nullptr ? *data.array(kEffects) : json::Array())
   {
      std::filesystem::path file = named_file(listed, kEffects);
      const std::string& name = *listed.text();

      if (!name.ends_with(kEffectSuffix))
      {
         deny(path.string(), ": effect sources end in ", kEffectSuffix, ", got ", json::repr(name));
      }

      if (files_->listed.contains(name))
      {
         deny(path.string(), ": ", name, " is listed twice");
      }

      files_->listed.add(name, open_part(file, kEffectSchema));
   }
}

std::shared_ptr<Document> BattleProject::open_part(const std::filesystem::path& file, const std::string& schema)
{
   bool is_source = schema == kEffectSchema;

   if (is_there(file) || workspace_->find(file) != nullptr)
   {
      return workspace_->open(file, schema, is_source ? Workspace::Opener(open_source) : Workspace::Opener());
   }

   return started(is_source ? Document::of_text(file, schema, "") : Document::create(file, schema));
}

std::shared_ptr<Document> BattleProject::started(std::shared_ptr<Document> made)
{
   made->mark_unsaved();
   return workspace_->adopt(std::move(made));
}

std::filesystem::path BattleProject::named_file(const json::Value& relative, const std::string& what) const
{
   const std::string* text = relative.text();

   if (text == nullptr || !is_filled(*text) || std::filesystem::path(*text).is_absolute())
   {
      deny(battle_->path().filename().string(), ": ", what, " must be a path relative to it, got ",
           json::repr(relative));
   }

   return real_path(battle_->path().parent_path() / *text);
}

// -- Parts ------------------------------------------------------------------------------------------------------------

Document& BattleProject::battle() const
{
   return *battle_;
}

Document& BattleProject::ruleset() const
{
   return *ruleset_;
}

Document& BattleProject::structure() const
{
   return *structure_;
}

const BattleProject::Documents& BattleProject::effects() const
{
   return files_->listed;
}

void BattleProject::list_new_source(const std::string& name)
{
   files_->started.set(name, start_source(name));
   files_->listed.add(name, files_->started.at(name));
   std::weak_ptr<EffectFiles> held = files_;

   auto takes_out = [held, name]
   {
      if (std::shared_ptr<EffectFiles> files = held.lock())
      {
         Documents kept;

         for (const auto& [other, source] : files->listed)
         {
            if (other != name)
            {
               kept.add(other, source);
            }
         }

         files->listed = std::move(kept);
      }
   };

   std::shared_ptr<EditGroup> group = EditGroup::current();
   group->on_undo(takes_out);
   group->on_rollback(takes_out);
   group->on_redo([held, name]
   {
      if (std::shared_ptr<EffectFiles> files = held.lock())
      {
         files->listed.add(name, files->started.at(name));
      }
   });
}

LogicCache& BattleProject::logic_cache() const
{
   return *logic_cache_;
}

Workspace& BattleProject::workspace() const
{
   return *workspace_;
}

const EngineFinder& BattleProject::engine() const
{
   return engine_;
}

void BattleProject::set_plugins(PluginFollower plugins)
{
   plugins_ = std::move(plugins);
}

const PluginFollower& BattleProject::plugins() const
{
   return plugins_;
}

std::vector<std::shared_ptr<Document>> BattleProject::documents() const
{
   std::vector<std::shared_ptr<Document>> found = {battle_, ruleset_, structure_};

   for (const auto& [name, source] : files_->listed)
   {
      found.push_back(source);
   }

   return found;
}

std::vector<std::shared_ptr<Document>> BattleProject::edited_documents() const
{
   std::vector<std::shared_ptr<Document>> found = documents();

   for (const Documents* more : {&scenarios_, &followers_})
   {
      for (const auto& [path, document] : *more)
      {
         found.push_back(document);
      }
   }

   return found;
}

std::string BattleProject::revisions() const
{
   std::string text = std::to_string(files_->listed.size());

   for (const std::shared_ptr<Document>& one : documents())
   {
      text += " " + std::to_string(one->revision());
   }

   return text;
}

Document& BattleProject::part_of(std::string_view key) const
{
   return is_structure_key(key) ? *structure_ : *battle_;
}

const json::Object& BattleProject::data_of(std::string_view key) const
{
   return part_of(key).data();
}

json::Object& BattleProject::live(std::string_view key) const
{
   return part_of(key).edit_data();
}

LiveData BattleProject::live() const
{
   return {battle_->edit_data(), structure_->edit_data()};
}

json::Object BattleProject::merged() const
{
   json::Object all = battle_->data();

   for (const auto& [key, value] : structure_->data())
   {
      if (key != "schema")
      {
         all.set(key, value);
      }
   }

   return all;
}

void BattleProject::edit(const std::string& label, const std::function<void()>& change)
{
   battle_->edit(label, change);
}

std::vector<std::string> BattleProject::names(const std::string& kind) const
{
   return mapped(data_of(kind).objects(kind), [](const json::Object* one) { return one->text_or(kName, "?"); });
}

std::vector<std::string> BattleProject::growth_names() const
{
   const json::Object* growth = structure_->data().child("growth");
   return growth != nullptr ? growth->keys() : std::vector<std::string>();
}

Document& BattleProject::effect_source(const std::string& name) const
{
   const std::shared_ptr<Document>* found = files_->listed.find(name);

   if (found == nullptr)
   {
      deny("no effect source ", json::repr(name), " (sources: ", battles::listed(files_->listed.names()), ")");
   }

   return **found;
}

std::shared_ptr<Document> BattleProject::start_source(const std::string& name)
{
   return started(Document::of_text(real_path(battle_->path().parent_path() / name), kEffectSchema, ""));
}

std::shared_ptr<Document> BattleProject::scenario(const std::filesystem::path& path,
                                                  const Workspace::Opener& opener) const
{
   std::filesystem::path full = real_path(path);

   if (!scenarios_.contains(full.string()))
   {
      scenarios_.add(full.string(), workspace_->open(full, kBenchSchema, opener));
   }

   return scenarios_.at(full.string());
}

const BattleProject::Documents& BattleProject::scenarios() const
{
   return scenarios_;
}

std::shared_ptr<Document> BattleProject::follower(const std::filesystem::path& path, const std::string& schema) const
{
   std::filesystem::path full = real_path(path);

   if (!followers_.contains(full.string()))
   {
      followers_.add(full.string(), workspace_->open(full, schema));
   }

   return followers_.at(full.string());
}

void BattleProject::follow(const std::shared_ptr<Document>& changed)
{
   followers_.set(changed->path().string(), workspace_->adopt(changed));
}

std::optional<std::filesystem::path> BattleProject::game_file(const std::string& key) const
{
   std::optional<std::filesystem::path> file = project_manifest::file_of_game(battle_->path(), key);
   return file && is_there(*file) ? file : std::nullopt;
}

std::optional<std::filesystem::path> BattleProject::scripts_file() const
{
   return game_file("scripts");
}

// -- Compiling --------------------------------------------------------------------------------------------------------

BattleProject::Compiled BattleProject::compile(const std::optional<std::string>& platform) const
{
   std::string now = revisions();
   Kept& kept_result = compiled_[platform.value_or("")];

   if (kept_result.revisions != now)
   {
      kept_result = {now, {}};

      try
      {
         kept_result.result.battle = compile_with(options_for(platform));
      }
      catch (const ManifestError& error)
      {
         kept_result.result.problem = error.what();
      }
   }

   return kept_result.result;
}

std::shared_ptr<const battles::BattleInfo> BattleProject::compiled() const
{
   Compiled result = compile();

   if (result.battle == nullptr)
   {
      deny(*result.problem);
   }

   return result.battle;
}

std::optional<std::string> BattleProject::problem_now() const
{
   return problem_of(options_for(std::nullopt));
}

std::vector<std::string> BattleProject::targets() const
{
   return battle_edits::targets::of(battle_->path());
}

std::vector<std::string> BattleProject::target_problems() const
{
   std::vector<std::string> found;

   try
   {
      for (const std::string& platform : targets())
      {
         if (std::optional<std::string> problem = compile(platform).problem)
         {
            found.push_back(platform + ": " + *problem);
         }
      }
   }
   catch (const DocumentError& error)
   {
      found = {error.what()};
   }

   return found;
}

battles::BattleOptions BattleProject::options_for(const std::optional<std::string>& platform,
                                                  const json::Object* content, const json::Object* structure) const
{
   battles::BattleOptions options = {.page = page(), .platform = platform, .scripts = scripts_file()};
   auto& open = options.sources.documents;
   open[real_path(battle_->path())] = content != nullptr ? *content : battle_->data();
   open[real_path(ruleset_->path())] = ruleset_->data();
   open[real_path(structure_->path())] = structure != nullptr ? *structure : structure_->data();

   for (const auto& [name, source] : files_->listed)
   {
      open[real_path(source->path())] = source->data().text_or(kText, "");
   }

   return options;
}

std::optional<std::string> BattleProject::problem_of(const battles::BattleOptions& options) const
{
   try
   {
      compile_with(options);
      return std::nullopt;
   }
   catch (const ManifestError& error)
   {
      return error.what();
   }
}

battles::BattleTexts BattleProject::texts() const
{
   json::Object terms;
   text_format::Arguments placeholders;

   try
   {
      terms = battles::battle_messages::compile_terms(data_of(kTerms).get(kTerms, json::Object()), kTerms);
   }
   catch (const ManifestError&)
   {
      terms = battles::battle_messages::compile_terms(json::Object(), kTerms);
   }

   try
   {
      UnsavedFiles unsaved(other_unsaved());
      placeholders = battles::battle_compiler::placeholders_of(scripts_file(), page(),
                                                               battle_->path().filename().string());
   }
   catch (const ManifestError&)
   {
      // The compile says what is wrong with them.
   }

   return battles::BattleTexts(*page(), std::move(terms), std::move(placeholders));
}

std::shared_ptr<const CodePage> BattleProject::page() const
{
   return page_of(battle_->path());
}

std::shared_ptr<const CodePage> BattleProject::page_of(const std::filesystem::path& battle) const
{
   if (std::optional<std::filesystem::path> project = project_manifest::find(battle))
   {
      try
      {
         if (std::optional<CodePage> own = project_manifest::code_page(json::load(*project), *project))
         {
            return std::make_shared<const CodePage>(std::move(*own));
         }
      }
      catch (const StudioError&)
      {
         // The Project page says what is wrong with it.
      }
   }

   return std::make_shared<const CodePage>(engine_folder::default_page(engine_()));
}

std::shared_ptr<const battles::BattleInfo> BattleProject::compile_with(const battles::BattleOptions& options) const
{
   UnsavedFiles unsaved(other_unsaved());
   return battles::battle_compiler::compile(battle_->path(), options);
}

/// The game's other files with unsaved changes; the battle's own are given to the compiler as they are.
UnsavedFiles::Texts BattleProject::other_unsaved() const
{
   UnsavedFiles::Texts texts;
   std::vector<std::shared_ptr<Document>> own = documents();

   for (const std::shared_ptr<Document>& one : workspace_->unsaved())
   {
      if (std::ranges::find(own, one) == own.end())
      {
         texts[one->path()] = one->file_text();
      }
   }

   return texts;
}

} // namespace jasper::battle_edits
