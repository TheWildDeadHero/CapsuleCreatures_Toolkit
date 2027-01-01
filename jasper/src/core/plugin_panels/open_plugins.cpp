/// @file
/// See open_plugins.h.
#include "plugin_panels/open_plugins.h"

#include <algorithm>
#include <utility>

#include "collections.h"
#include "errors.h"
#include "files.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

PluginQuestion::PluginQuestion(PluginRequest request) : request_(std::move(request))
{
}

void PluginQuestion::run()
{
   answers_ = request_.run();
}

const std::vector<PluginAnswer>& PluginQuestion::answers() const
{
   return answers_;
}

OpenPlugins::OpenPlugins(std::vector<std::filesystem::path> places, std::filesystem::path shipped_engine) :
   places_(std::move(places)), shipped_engine_(std::move(shipped_engine))
{
}

Node OpenPlugins::view()
{
   return nodes::column(std::vector<Node>());
}

// -- the open game ----------------------------------------------------------------------------------------------------

void OpenPlugins::open(std::shared_ptr<Document> project, std::shared_ptr<Workspace> workspace)
{
   project_ = std::move(project);
   workspace_ = std::move(workspace);
   look();
}

void OpenPlugins::close()
{
   forget();
   project_.reset();
   workspace_.reset();
}

void OpenPlugins::reload()
{
   look();
}

void OpenPlugins::forget()
{
   plugins_.clear();
   problem_.clear();
   added_ = {};
   data_.reset();
   broken_connectors_.clear();
   waiting_.clear();
   is_loaded_ = false;
   is_asking_ = false;
   asked_for_++;
}

void OpenPlugins::look()
{
   forget();

   if (project_ == nullptr)
   {
      return;
   }

   try
   {
      plugins_ = GamePlugin::all(*project_);
   }
   catch (const DocumentError& e)
   {
      problem_ = e.what();
   }
}

const std::shared_ptr<Document>& OpenPlugins::project() const
{
   return project_;
}

Workspace& OpenPlugins::workspace() const
{
   return *workspace_;
}

const std::vector<GamePlugin>& OpenPlugins::plugins() const
{
   return plugins_;
}

const std::string& OpenPlugins::problem() const
{
   return problem_;
}

const Contributions& OpenPlugins::added() const
{
   return added_;
}

PluginData* OpenPlugins::data() const
{
   return data_.get();
}

const std::vector<std::string>& OpenPlugins::broken_connectors() const
{
   return broken_connectors_;
}

bool OpenPlugins::is_loaded() const
{
   return is_loaded_;
}

bool OpenPlugins::has_connector() const
{
   return std::ranges::any_of(plugins_, [](const GamePlugin& plugin)
   {
      return plugin.manifest && plugin.manifest->connector;
   });
}

std::optional<std::string> OpenPlugins::problem_of(const GamePlugin& plugin) const
{
   for (const auto& [folder, problem] : added_.errors)
   {
      if (!plugin.problem && real_path(folder) == plugin.folder)
      {
         return problem;
      }
   }

   return plugin.problem;
}

std::vector<std::string> OpenPlugins::failures() const
{
   std::vector<std::string> found = mapped(added_.errors, [](const Contributions::Pair& error)
   {
      return message(error.first, ": ", error.second);
   });

   if (!problem_.empty())
   {
      found.push_back(problem_);
   }

   return found;
}

std::string OpenPlugins::title_of(const std::string& id) const
{
   for (const GamePlugin& plugin : plugins_)
   {
      if (plugin.manifest && plugin.manifest->id == id)
      {
         return plugin.manifest->title;
      }
   }

   return id;
}

// -- asking the plugins' code -----------------------------------------------------------------------------------------

PluginTools OpenPlugins::tools() const
{
   std::filesystem::path engine = engine_folder::find(project_->path(), shipped_engine_);
   std::vector<std::filesystem::path> places = places_;
   append(places, std::vector<std::filesystem::path>{engine, project_->path()});
   return {engine, PythonEditor::find(places)};
}

std::shared_ptr<PluginQuestion> OpenPlugins::question(const std::vector<PluginCall>& calls) const
{
   return std::make_shared<PluginQuestion>(
      PluginRequest(tools(), project_->path(), workspace_->unsaved(), calls));
}

std::shared_ptr<PluginQuestion> OpenPlugins::declarations() const
{
   json::Array folders;

   for (const GamePlugin& plugin : plugins_)
   {
      if (!plugin.problem && plugin.manifest->connector)
      {
         folders.add(plugin.folder.string());
      }
   }

   return question({{"connectors", {{"folders", std::move(folders)}}}, {"contributions"}});
}

void OpenPlugins::load(std::function<void()> then)
{
   if (then)
   {
      waiting_.push_back(std::move(then));
   }

   if (is_loaded_ || plugins_.empty())
   {
      is_loaded_ = true;
      settle();
      return;
   }

   if (is_asking_)
   {
      return;
   }

   std::shared_ptr<PluginQuestion> asked;

   try
   {
      asked = declarations();
   }
   catch (const StudioError& e)
   {
      problem_ = e.what();
      is_loaded_ = true;
      settle();
      return;
   }

   is_asking_ = true;
   work_beside([asked] { asked->run(); }, [this, asked, number = asked_for_]
   {
      // Another game may have been opened meanwhile.
      if (number != asked_for_)
      {
         return;
      }

      is_asking_ = false;

      // An edit may have needed the answer sooner.
      if (!is_loaded_)
      {
         take(asked->answers());
      }

      settle();
   });
}

void OpenPlugins::settle()
{
   for (const std::function<void()>& then : std::exchange(waiting_, {}))
   {
      then();
   }

   refresh();
}

void OpenPlugins::load_now()
{
   if (is_loaded_)
   {
      return;
   }

   if (plugins_.empty())
   {
      is_loaded_ = true;
      return;
   }

   std::shared_ptr<PluginQuestion> asked = declarations();
   asked->run();
   take(asked->answers());
}

void OpenPlugins::take(const std::vector<PluginAnswer>& answers)
{
   const PluginAnswer& of_connectors = answers.front();
   const PluginAnswer& of_extensions = answers.back();
   std::vector<std::string> problems;
   std::vector<Connector> connectors;

   if (const json::Array* described = of_connectors.result.array())
   {
      for (const json::Object* connector : described->objects())
      {
         if (const std::string* error = connector->text("error"))
         {
            broken_connectors_.push_back(*error);
         }
         else
         {
            connectors.push_back(Connector::of(*connector));
         }
      }
   }

   for (const PluginAnswer& answer : answers)
   {
      if (answer.error)
      {
         problems.push_back(*answer.error);
      }
   }

   added_ = Contributions::of(of_extensions.result);

   try
   {
      data_ = std::make_unique<PluginData>(project_, workspace_, std::move(connectors));
   }
   catch (const DocumentError& e)
   {
      // The manifest names a file wrongly.
      problems.emplace_back(e.what());
   }

   problem_ = join(distinct(problems), "\n");
   is_loaded_ = true;
}

// -- renames ----------------------------------------------------------------------------------------------------------

std::vector<std::string> OpenPlugins::follow_battle_rename(const std::string& list, const std::string& old,
                                                           const std::optional<std::string>& name,
                                                           const std::string& label)
{
   if (project_ == nullptr)
   {
      return {};
   }

   load_now();

   if (data_ == nullptr)
   {
      return {};
   }

   std::vector<std::string> places;

   EditGroup::run([&]
   {
      places = data_->follow_battle_rename(list, old, name, label);

      if (!added_.follows_renames)
      {
         return;
      }

      std::shared_ptr<PluginQuestion> asked = question({{"rename", {
         {"kind", list}, {"old", old}, {"new", name ? json::Value(*name) : json::Value()}, {"label", label}}}});
      asked->run();
      const json::Value& answer = asked->answers().front().required();
      const json::Object* changed = answer.object() != nullptr ? answer.object()->child("changed") : nullptr;

      if (name && changed != nullptr)
      {
         data_->take(*changed, label);
      }

      if (answer.object() != nullptr)
      {
         append(places, answer.object()->texts("places"));
      }
   });

   return places;
}

} // namespace jasper
