/// @file
/// See studio.h.
#include "pages/studio.h"

#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/assets_page.h"
#include "pages/audio_page.h"
#include "pages/battle_page.h"
#include "pages/project_page.h"
#include "pages/scripts_page.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

/// The files a picked file stands for, by the project manifest's keys.
project_manifest::Files files_of(const std::filesystem::path& path)
{
   json::Object data = json::load(path);
   const json::Value& schema = data.get("schema");

   if (schema.is(kProjectSchema))
   {
      project_manifest::Files files = project_manifest::files(data, path);
      files[ProjectPage::kFileKey] = path;
      return files;
   }

   if (schema.is(kWorldSchema))
   {
      return {{"maps", path}};
   }

   throw DocumentError(message(path.filename().string(),
                               " is neither a game (project.json) nor a world (world.json)"));
}

/// The folder of performance reports, beside the settings.
constexpr const char* kReports = "profiles";

} // namespace

Studio::Studio(PanelHost* host, const ProgramFiles& program, const std::filesystem::path& settings) :
   settings_folder_(settings.parent_path()), settings_(settings), games_(*this, program, settings_),
   build_(settings_, [this] { return has_game_ ? file_ : std::nullopt; }, [this] { save_all(); }, program.engine),
   plugins_({program.templates}, program.engine), recorder_([this] { return recorder_notes(); })
{
   auto world = std::make_unique<WorldPage>(program.engine);
   world_ = world.get();
   world_->empty_view = [this] { return games_.view(); };
   page_ = world_;
   pages_.push_back(std::move(world));
   auto assets = std::make_unique<AssetsPage>(settings_, program.engine);
   assets->on_other_file = [this](const std::filesystem::path& path, const std::string& what)
   {
      games_.show_other_file(path, what);
   };
   pages_.push_back(std::move(assets));
   pages_.push_back(std::make_unique<ScriptsPage>(program.engine));
   pages_.push_back(make_battle_page(program.engine));
   pages_.push_back(make_project_page(program.engine));
   pages_.push_back(std::make_unique<AudioPage>());
   connect(games_, host);
   connect(build_, host);
   connect(recorder_, host);
   connect(plugins_.open, host);
   connect(plugins_.checks, host);
   connect(plugins_.programs, host);
   plugins_.programs.save_all = [this] { save_all(); };
   plugins_.programs.open_again = [this](std::function<void()> then) { games_.open_again(std::move(then)); };

   for (const std::unique_ptr<StudioPage>& page : pages_)
   {
      connect(*page, host);
      page->set_plugins(&plugins_);
   }
}

std::unique_ptr<ProjectPage> Studio::make_project_page(const std::filesystem::path& engine)
{
   auto project = std::make_unique<ProjectPage>(settings_, engine);
   project->shown_map = [this]
   {
      const MapSession* session = world_->session();
      return session != nullptr ? session->map_name() : std::nullopt;
   };
   return project;
}

std::unique_ptr<BattlePage> Studio::make_battle_page(const std::filesystem::path& engine)
{
   auto battle = std::make_unique<BattlePage>(engine);
   battle->on_new_battle = [this](std::function<void(std::filesystem::path)> then)
   {
      games_.new_battle(std::move(then));
   };
   battle->on_settle = [this](std::function<void()> then)
   {
      if (games_.on_settle)
      {
         games_.on_settle(std::move(then));
      }
      else
      {
         then();
      }
   };
   battle->on_show_code_page = [this]
   {
      for (const std::unique_ptr<StudioPage>& page : pages_)
      {
         auto* project = dynamic_cast<ProjectPage*>(page.get());

         if (project != nullptr && project->file())
         {
            show_page(project->id());
            project->show_tab(ProjectPage::kCodePage);
         }
      }
   };
   return battle;
}

void Studio::connect(Panel& panel, PanelHost* host) const
{
   panel.set_host(host);
   panel.on_change = [this] { changed(); };
   panel.on_status = [this](const std::string& line)
   {
      if (on_status)
      {
         on_status(line);
      }
   };
}

Recorder& Studio::recorder()
{
   return recorder_;
}

PageMenu Studio::help_menu()
{
   return {"Help", {{.label = "Record performance",
                     .click = [this] { recorder_.toggle(settings_folder_ / kReports); },
                     .is_ticked = recorder_.is_recording()}}};
}

std::vector<std::string> Studio::recorder_notes() const
{
   std::vector<std::string> notes = {
      message("studio: page in front ", page_->id(), "; game ", file_ ? file_->string() : "none"),
   };

   for (const std::unique_ptr<StudioPage>& page : pages_)
   {
      notes.push_back(message("page ", page->id(), ": ", page->file() ? page->file()->string() : "nothing open"));
   }

   return notes;
}

UserSettings& Studio::settings()
{
   return settings_;
}

GamePlugins& Studio::plugins()
{
   return plugins_;
}

BuildPanel& Studio::build()
{
   return build_;
}

GameCommands& Studio::games()
{
   return games_;
}

void Studio::changed() const
{
   if (on_change)
   {
      on_change();
   }
}

WorldPage& Studio::world() const
{
   return *world_;
}

const std::vector<std::unique_ptr<StudioPage>>& Studio::pages() const
{
   return pages_;
}

StudioPage& Studio::page() const
{
   return *page_;
}

const std::optional<std::filesystem::path>& Studio::file() const
{
   return file_;
}

std::string Studio::name() const
{
   if (!file_)
   {
      return "";
   }

   // A game's manifest is in its folder "reference".
   std::string folder = has_game_ ? file_->parent_path().parent_path().filename().string() : "";
   return folder.empty() ? file_->filename().string() : folder;
}

bool Studio::has_game() const
{
   return has_game_;
}

bool Studio::dirty() const
{
   for (const std::unique_ptr<StudioPage>& page : pages_)
   {
      if (page->dirty())
      {
         return true;
      }
   }

   return false;
}

void Studio::show_page(const std::string& id)
{
   for (const std::unique_ptr<StudioPage>& page : pages_)
   {
      if (page->id() == id && page.get() != page_)
      {
         if (!is_beside_)
         {
            page_->leave();
         }

         page_ = page.get();
         page_->appear();
         changed();
         return;
      }
   }
}

void Studio::show_pages_beside(bool is_beside)
{
   is_beside_ = is_beside;
}

int Studio::openings() const
{
   return openings_;
}

std::vector<std::string> Studio::open(const std::filesystem::path& path)
{
   std::filesystem::path full = full_path(path);
   project_manifest::Files files = files_of(full);
   std::vector<std::string> problems;
   build_.stop_build();
   openings_++;
   StudioPage* first = nullptr;
   auto workspace = std::make_shared<Workspace>();
   plugins_.checks.forget();
   plugins_.open.close();

   for (const std::unique_ptr<StudioPage>& page : pages_)
   {
      page->close();
      page->set_workspace(workspace);
      auto part = files.find(page->file_key());

      if (part == files.end())
      {
         continue;
      }

      try
      {
         page->open(part->second);
         first = first != nullptr ? first : page.get();
      }
      catch (const StudioError& e)
      {
         // Battle data in one file stays offered for splitting.
         if (dynamic_cast<const battle_edits::NeedsSplitError*>(&e) == nullptr)
         {
            page->close();
         }

         problems.push_back(message(page->title(), ": ", part->second.string(), " did not open (", e.what(), ")"));
      }
   }

   page_ = first != nullptr ? first : world_;
   file_ = first != nullptr ? std::optional(full) : std::nullopt;
   has_game_ = first != nullptr && files.contains(ProjectPage::kFileKey);

   if (std::shared_ptr<Document> project = has_game_ ? workspace->find(full) : nullptr)
   {
      plugins_.open.open(std::move(project), workspace);
   }

   changed();

   if (first == nullptr && !problems.empty())
   {
      throw DocumentError(problems.front());
   }

   return problems;
}

void Studio::save_all()
{
   for (const std::unique_ptr<StudioPage>& page : pages_)
   {
      if (page->dirty())
      {
         page->save();
      }
   }

   changed();
}

} // namespace jasper
