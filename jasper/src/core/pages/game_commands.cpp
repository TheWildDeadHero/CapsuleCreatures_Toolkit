/// @file
/// See game_commands.h.
#include "pages/game_commands.h"

#include <algorithm>
#include <cctype>

#include "errors.h"
#include "files.h"
#include "games/game_upgrade.h"
#include "json/json_text.h"
#include "pages/battle_page.h"
#include "pages/engine_folder.h"
#include "pages/import_form.h"
#include "pages/project_manifest.h"
#include "pages/studio.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

namespace
{

/// @name What the user did, as titles of questions and messages
///@{
constexpr const char* kOpen = "Open project";
constexpr const char* kUpgrade = "Upgrade game";
constexpr const char* kNewGame = "New game";
constexpr const char* kNewBattle = "New battle data";
constexpr const char* kSample = "Open a sample";
constexpr const char* kCreateWorld = "Create a new world";
constexpr const char* kAddWorld = "Add world to game";
///@}

constexpr const char* kNoGame = "Open or make a game first (File > Open... or New game...)";
constexpr const char* kCopyText = "The copy is a game of your own in the folder below: the sample's files, its own "
                                  "copy of the engine data it uses (data/starter) and a build-safe name. Build it with "
                                  "./build gba-release --game FOLDER.";

/// The template that is chosen first.
constexpr const char* kFirstTemplate = "starter";

/// The name of battle data's own file.
constexpr const char* kBattleFile = "battle.json";

/// The name the folder of the engine used last is kept under.
constexpr const char* kEngineSetting = "engine";

/// @name Sizes of the forms, in characters and lines
///@{
constexpr float kListWidth = 38;
constexpr float kListHeight = 13;
constexpr float kTextWidth = 48;
constexpr float kFieldWidth = 76;
///@}

/// Something a new folder can be made from.
struct Origin
{
   std::string id;
   std::string label;
   std::vector<Node> lines;   ///< What it is.
};

/// What a template is, for the forms.
std::vector<Node> about(const templates::Template& one)
{
   std::vector<Node> lines = {nodes::label(one.name, TextStyle::Heading),
                              nodes::label(message(one.origin_text(), ", version ", one.version), TextStyle::Muted)};

   if (!one.description.empty())
   {
      lines.push_back(nodes::label(one.description));
   }

   for (const auto& [part, files] : one.parts)
   {
      lines.push_back(nodes::label(message(part, ": ", join(files, ", "))));
   }

   return lines;
}

} // namespace

struct GameCommands::NewFolder
{
   std::vector<Origin> origins;
   std::string none;       ///< Shown when there are no origins.
   std::string problems;
   std::string browse;     ///< The title of the folder dialog.
   int chosen = -1;
   std::string folder = {};
   std::string name = {};

   void choose(const std::string& id)
   {
      auto found = std::ranges::find(origins, id, &Origin::id);
      chosen = found != origins.end() ? static_cast<int>(found - origins.begin()) : origins.empty() ? -1 : 0;
   }

   /// The place of the chosen origin.
   size_t index() const
   {
      return static_cast<size_t>(chosen);
   }
};

GameCommands::GameCommands(Studio& studio, const ProgramFiles& program, UserSettings& settings) :
   studio_(studio), program_(program), settings_(settings)
{
}

void GameCommands::settle(std::function<void()> then) const
{
   if (on_settle)
   {
      on_settle(std::move(then));
   }
   else
   {
      then();
   }
}

std::filesystem::path GameCommands::engine() const
{
   std::string last = settings_.text(kEngineSetting);
   std::filesystem::path otherwise = !program_.engine.empty() ? program_.engine : std::filesystem::path(last);

   // The open game's, then one the program itself is in or beside.
   for (const std::filesystem::path& near : {studio_.file().value_or(std::filesystem::path()), program_.templates})
   {
      try
      {
         if (!near.empty())
         {
            return engine_folder::find(near, otherwise);
         }
      }
      catch (const StudioError&)
      {
         // Without one there are fewer templates and no samples, which the forms say.
      }
   }

   return {};
}

void GameCommands::remember_engine(const std::filesystem::path& file)
{
   try
   {
      settings_.set(kEngineSetting, engine_folder::find(file, program_.engine).string());
   }
   catch (const StudioError&)
   {
      // The last one stays.
   }
}

// -- opening -------------------------------------------------------------------------------------

void GameCommands::choose_file()
{
   open_file({"Open a game (project.json) or a world (world.json)", {"json"}},
             [this](const std::filesystem::path& file) { open(file); });
}

void GameCommands::open(const std::filesystem::path& file, std::function<void()> then)
{
   settle([this, file, then = std::move(then)] { open_settled(file, then); });
}

void GameCommands::open_settled(const std::filesystem::path& file, const std::function<void()>& then)
{
   auto found = std::make_shared<game_upgrade::Plan>();

   try
   {
      if (json::load(file).get(templates::kSchema).is(kProjectSchema))
      {
         *found = game_upgrade::plan(file);
      }
   }
   catch (const StudioError& e)
   {
      tell(kOpen, message(file.string(), ": ", e.what()));
      return;
   }

   if (!found->refused.empty())
   {
      tell(kUpgrade, "This game has files that cannot be upgraded to this release; nothing was changed:\n\n" +
                        game_upgrade::shown(found->refused));
      return;
   }

   if (found->files.empty())
   {
      open_upgraded(file, then);
      return;
   }

   confirm(kUpgrade, game_upgrade::describe(*found), "Upgrade", [this, file, then, found]
   {
      std::optional<std::filesystem::path> originals;

      if (!attempt(kUpgrade, [&] { originals = game_upgrade::apply(*found); }))
      {
         return;
      }

      open_upgraded(file, then);
      say(message(kUpgrade, ": ", found->files.size(), " file(s) upgraded",
                  originals ? message("; originals in ", originals->string()) : ""));
   });
}

void GameCommands::open_upgraded(const std::filesystem::path& file, const std::function<void()>& then)
{
   std::vector<std::string> problems;
   say("");

   try
   {
      problems = studio_.open(file);
   }
   catch (const StudioError& e)
   {
      tell(kOpen, message(file.string(), ": ", e.what()));
      return;
   }

   remember_engine(file);

   if (on_opened)
   {
      on_opened(file);
   }

   if (!problems.empty())
   {
      tell(kOpen, "Some of the game's files are not open:\n\n" + join(problems, "\n"));
   }

   if (then)
   {
      then();
   }

   greet_plugins();
}

void GameCommands::view_data_file()
{
   open_file({.title = "Open data file (read-only)", .extensions = {"json"}}, [this](const std::filesystem::path& path)
   {
      attempt("Open data file", [&] { show_data(path); });
   });
}

void GameCommands::show_other_file(const std::filesystem::path& path, const std::string& what)
{
   show_data(path);
   say(message(path.filename().string(), " is no ", what, ": shown read-only in the data view"));
}

void GameCommands::show_data(const std::filesystem::path& path)
{
   JsonFile file = JsonFile::open(path);

   if (on_show_data)
   {
      on_show_data(std::move(file));
   }
}

void GameCommands::greet_plugins()
{
   if (!studio_.has_game() || studio_.plugins().open.plugins().empty())
   {
      return;
   }

   studio_.plugins().open.load([this]
   {
      const OpenPlugins& plugins = studio_.plugins().open;

      if (std::vector<std::string> failures = plugins.failures(); !failures.empty())
      {
         tell("Plugins", "Some plugins were not loaded:\n\n" + join(failures, "\n"));
      }
      else
      {
         say("plugins: " + join(plugins.added().loaded, ", "));
      }
   });
}

void GameCommands::open_again(std::function<void()> then)
{
   if (!studio_.file())
   {
      return;
   }

   std::string page = studio_.page().id();
   std::string tab = studio_.page().front_tab();
   open_upgraded(*studio_.file(), [this, page, tab, then = std::move(then)]
   {
      studio_.show_page(page);
      studio_.page().bring_front(tab);
      then();
   });
}

bool GameCommands::show_start_map(const std::string& before)
{
   World* world = studio_.world().world();

   if (world == nullptr)
   {
      return false;
   }

   studio_.show_page(studio_.world().id());
   const json::Object* start = world->file().data().child("start");
   std::string name = start != nullptr ? start->text_or("map", "") : "";
   std::vector<std::string> maps = world->map_names();

   if (!contains(maps, name) && !maps.empty())
   {
      name = maps.front();
   }

   if (contains(maps, name))
   {
      studio_.world().session()->select_map(name);
      say(!before.empty() ? before
                          : message(kNewGame, ": the world starts on the map ", name,
                                    "; paint it on the Map tab, add tiles on the Tileset tab"));
   }

   return true;
}

// -- new games -----------------------------------------------------------------------------------

void GameCommands::ask_folder(const std::string& title, const std::string& action, std::shared_ptr<NewFolder> asked,
                              std::function<std::filesystem::path()> make, std::function<void()> then)
{
   auto form = std::make_shared<FormPanel>([this, asked](const FormPanel& panel)
   {
      ListNode list;

      for (const Origin& origin : asked->origins)
      {
         list.entries.push_back({.id = origin.id, .text = origin.label});
      }

      bool is_chosen = asked->chosen >= 0;
      list.selected = is_chosen ? asked->origins[asked->index()].id : "";
      list.select = [asked, &panel](const std::string& id)
      {
         asked->choose(id);
         panel.refresh();
      };

      auto browse = [this, asked, &panel]
      {
         choose_folder({asked->browse, {}, asked->folder}, [asked, &panel](const std::filesystem::path& folder)
         {
            asked->folder = folder.string();
            panel.refresh();
         });
      };

      Node about = is_chosen ? nodes::column(asked->origins[asked->index()].lines) : nodes::label(asked->none);
      return nodes::column({
         nodes::row({Node{std::move(list)}.with({.key = "origin", .width = kListWidth, .height = kListHeight}),
                     nodes::scroll(std::move(about))
                        .with({.fills = true, .width = kTextWidth, .height = kListHeight})}).with({.fills = true}),
         nodes::row({nodes::text("Folder", asked->folder, [asked](const std::string& text) { asked->folder = text; })
                        .with({.tip = "The new game's folder: a new one, or an empty one", .fills = true,
                               .width = kFieldWidth}),
                     nodes::button("Browse...", browse)}),
         nodes::text("Name", asked->name, [asked](const std::string& text) { asked->name = text; })
            .with({.tip = "The game's name (left empty: the folder's name)"}),
         !asked->problems.empty() ? std::optional(nodes::label(asked->problems, TextStyle::Error)) : std::nullopt,
      });
   });

   show_form(title, form, action, [this, title, action, asked, make, then = std::move(then)]
   {
      std::filesystem::path project;
      auto work = [&]
      {
         if (asked->chosen < 0)
         {
            throw DocumentError(asked->none);
         }

         asked->folder = trimmed(asked->folder);

         if (asked->folder.empty())
         {
            throw DocumentError("Name the new game's folder.");
         }

         project = make();
      };

      if (!attempt(title, work))
      {
         // Asked again with what was entered.
         ask_folder(title, action, asked, make, then);
         return;
      }

      open_settled(project, then);
   });
}

void GameCommands::with_templates(std::function<void()> then)
{
   if (studio_.has_game())
   {
      studio_.plugins().open.load(std::move(then));
   }
   else
   {
      then();
   }
}

templates::Found GameCommands::all_templates() const
{
   std::vector<std::pair<std::string, std::filesystem::path>> added;

   for (const auto& [plugin, folder] : studio_.plugins().open.added().templates)
   {
      added.emplace_back(plugin, folder);
   }

   return templates::discover(program_, engine(), added);
}

void GameCommands::new_game()
{
   with_templates([this] { settle([this]
   {
      auto found = std::make_shared<templates::Found>(all_templates());
      auto asked = std::make_shared<NewFolder>();
      asked->none = "No templates found.";
      asked->problems = join(found->problems, "\n");
      asked->browse = "Folder for the new game";

      for (const templates::Template& one : found->templates)
      {
         asked->origins.push_back({one.id, one.label(), about(one)});
      }

      asked->choose(kFirstTemplate);

      auto make = [this, found, asked]
      {
         return templates::new_game(full_path(asked->folder), found->templates[asked->index()], trimmed(asked->name),
                                    program_, engine());
      };

      ask_folder(kNewGame, "Create", asked, make, [this] { show_start_map(""); });
   }); });
}

struct GameCommands::NewBattle
{
   templates::Found found;
   std::string chosen;                 ///< The template's id (empty: none).
   std::set<std::string> left_out;     ///< The parts that are not wanted.
   std::string folder;
   std::string problem;

   const templates::Template* origin() const
   {
      auto one = std::ranges::find(found.templates, chosen, &templates::Template::id);
      return one != found.templates.end() ? &*one : nullptr;
   }

   bool has_part(const std::string& part) const
   {
      const templates::Template* from = origin();
      return from != nullptr && std::ranges::any_of(from->parts, [&](const auto& one) { return one.first == part; });
   }

   /// Copies the files. @return the battle's file
   std::filesystem::path make() const
   {
      const templates::Template* from = origin();
      std::filesystem::path target = trimmed(folder);
      std::vector<std::string> wanted;

      for (const char* part : templates::kParts)
      {
         if (has_part(part) && !left_out.contains(part))
         {
            wanted.emplace_back(part);
         }
      }

      if (from == nullptr || target.empty() || wanted.empty())
      {
         throw DocumentError(from == nullptr ? "No template is chosen."
                                             : target.empty() ? "Name the folder." : "Tick at least one part.");
      }

      target = full_path(target);
      std::vector<std::filesystem::path> written = templates::apply(*from, target, wanted);
      std::map<std::string, std::filesystem::path> manifests = templates::game_manifests(written);
      auto battle = manifests.find("battle");
      std::filesystem::path present = target / kBattleFile;

      if (battle == manifests.end() && !std::filesystem::exists(present))
      {
         throw DocumentError(message("Copied ", written.size(), " file(s), but the folder has no ", kBattleFile,
                                     " yet: copy the content part too to open it."));
      }

      return battle != manifests.end() ? battle->second : present;
   }
};

void GameCommands::new_battle(std::function<void(std::filesystem::path)> then)
{
   with_templates([this, then = std::move(then)]
   {
      auto asked = std::make_shared<NewBattle>();
      asked->found = all_templates();
      asked->problem = join(asked->found.problems, "\n");
      asked->chosen = kFirstTemplate;

      if (asked->origin() == nullptr)
      {
         asked->chosen = asked->found.templates.empty() ? "" : asked->found.templates.front().id;
      }

      ask_battle(asked, then);
   });
}

void GameCommands::ask_battle(std::shared_ptr<NewBattle> asked, std::function<void(std::filesystem::path)> then)
{
   auto form = std::make_shared<FormPanel>([this, asked](const FormPanel& panel)
   {
      return battle_form(asked, panel, [this, asked, &panel]
      {
         choose_folder({"Folder for the new battle data", {}, asked->folder},
                       [asked, &panel](const std::filesystem::path& folder)
         {
            asked->folder = folder.string();
            panel.refresh();
         });
      });
   });
   show_form(kNewBattle, form, "Create", [this, asked, then = std::move(then)]
   {
      std::filesystem::path made;

      if (attempt(kNewBattle, [&] { made = asked->make(); }))
      {
         then(made);
      }
      else
      {
         // Asked again with what was entered.
         ask_battle(asked, then);
      }
   });
}

Node GameCommands::battle_form(const std::shared_ptr<NewBattle>& asked, const Panel& panel,
                               const std::function<void()>& browse)
{
   std::vector<ListEntry> entries;

   for (const templates::Template& one : asked->found.templates)
   {
      entries.push_back({.id = one.id, .text = one.label()});
   }

   Node list = nodes::list(std::move(entries), asked->chosen, [asked, &panel](const std::string& id)
   {
      asked->chosen = id;
      panel.refresh();
   });
   std::vector<Node> parts = {nodes::label("Parts")};

   for (const char* part : templates::kParts)
   {
      std::string title = part;
      title.front() = static_cast<char>(std::toupper(static_cast<unsigned char>(title.front())));
      parts.push_back(nodes::check(title, !asked->left_out.contains(part), [asked, part, &panel](bool is_on)
      {
         if (is_on)
         {
            asked->left_out.erase(part);
         }
         else
         {
            asked->left_out.insert(part);
         }

         panel.refresh();
      }).with({.enabled = asked->has_part(part)}));
   }

   const templates::Template* from = asked->origin();
   return nodes::column({
      nodes::row({list.with({.key = "templates", .width = kListWidth, .height = kListHeight}),
                  nodes::scroll(nodes::column(from != nullptr ? about(*from)
                                                              : std::vector{nodes::label("No templates found.")}))
                     .with({.fills = true, .width = kTextWidth, .height = kListHeight})}).with({.fills = true}),
      nodes::row(parts),
      nodes::row({nodes::text("Folder", asked->folder, [asked](const std::string& text) { asked->folder = text; })
                     .with({.tip = "The folder the battle data goes in", .fills = true, .width = kFieldWidth}),
                  nodes::button("Browse...", browse)}),
      !asked->problem.empty() ? std::optional(nodes::label(asked->problem, TextStyle::Error)) : std::nullopt,
   });
}

void GameCommands::open_sample()
{
   settle([this]
   {
      std::filesystem::path from = engine();
      auto found = std::make_shared<samples::Found>();
      auto asked = std::make_shared<NewFolder>();
      asked->none = "No sample projects found in the engine.";
      asked->browse = "Folder for the copy";

      if (from.empty())
      {
         asked->problems = "The samples come with the engine, which was not found. Open a game that is inside or "
                           "beside it once, or set CAPSULE_ENGINE to its folder.";
      }
      else
      {
         *found = samples::discover(from);
         asked->problems = join(found->problems, "\n");
      }

      for (const samples::Sample& one : found->samples)
      {
         std::vector<std::string> shared;
         std::ranges::transform(one.shared, std::back_inserter(shared), &samples::Shared::to);
         std::vector<Node> lines = {nodes::label(one.name, TextStyle::Heading),
                                    nodes::label(message(one.id, ", version ", one.version), TextStyle::Muted),
                                    nodes::label(one.description), nodes::label(kCopyText)};

         if (!shared.empty())
         {
            lines.push_back(nodes::label("engine data copied along: " + join(shared, ", ")));
         }

         asked->origins.push_back({one.id, one.name, std::move(lines)});
      }

      asked->choose("");

      auto make = [this, found, asked, from]
      {
         std::vector<std::filesystem::path> guarded = {from};

         if (!program_.templates.empty())
         {
            guarded.push_back(program_.templates.parent_path());
         }

         return samples::copy(found->samples[asked->index()], full_path(asked->folder), trimmed(asked->name), guarded);
      };

      ask_folder(kSample, "Copy and open", asked, make, [this, found, asked]
      {
         std::string line = message(kSample, ": copied ", found->samples[asked->index()].name, " into ", asked->folder);

         if (!show_start_map(line))
         {
            studio_.show_page(BattlePage::kId);
            say(line + " (battle data in data/starter)");
         }
      });
   });
}

// -- the game's world ----------------------------------------------------------------------------

std::optional<std::filesystem::path> GameCommands::game(const std::string& title) const
{
   if (!studio_.has_game())
   {
      tell(title, kNoGame);
      return std::nullopt;
   }

   return studio_.file();
}

void GameCommands::create_world()
{
   std::optional<std::filesystem::path> project = game(kCreateWorld);

   if (!project)
   {
      return;
   }

   settle([this, file = *project]
   {
      std::vector<std::string> lines;

      if (!attempt(kCreateWorld, [&]
      {
         std::unique_ptr<Document> document = Document::open(file, kProjectSchema);
         lines = game_world::create(*document, engine(), false);
      }))
      {
         return;
      }

      open_settled(file, [this, line = lines.front()]
      {
         studio_.show_page(studio_.world().id());
         say(message(kCreateWorld, ": ", line, "; next: Tileset tab > New tileset..., then Map tab > New map... (the "
                     "game builds once its world has a map)"));
      });
   });
}

void GameCommands::add_world()
{
   std::optional<std::filesystem::path> project = game(kAddWorld);

   if (!project)
   {
      return;
   }

   std::optional<std::filesystem::path> sample = game_world::sample_world(engine());

   auto choose = [this, folder = project_manifest::game_folder(*project)]
   {
      open_file({kAddWorld, {"json"}, folder}, [this](const std::filesystem::path& file) { add_world(file); });
   };

   if (!sample)
   {
      choose();
      return;
   }

   auto takes_sample = std::make_shared<bool>(true);
   auto form = std::make_shared<FormPanel>([takes_sample](const FormPanel& panel)
   {
      const std::vector<std::string> kinds = {"Map sandbox", "World file..."};
      return nodes::column({
         nodes::choice("Which world should the game use?", kinds, *takes_sample ? kinds.front() : kinds.back(),
                       [takes_sample, kinds, &panel](const std::string& kind)
         {
            *takes_sample = kind == kinds.front();
            panel.refresh();
         }).with({.key = "world"}),
         nodes::label("The map sandbox is the engine's sample world. A world from outside the game folder is imported "
                      "into the game first."),
      });
   });

   show_form(kAddWorld, form, "Continue", [this, sample, takes_sample, choose]
   {
      if (*takes_sample)
      {
         add_world(*sample);
      }
      else
      {
         choose();
      }
   });
}

void GameCommands::add_world(const std::filesystem::path& source)
{
   settle([this, source]
   {
      std::shared_ptr<Document> project;
      game_world::Plan plan;

      if (!attempt(kAddWorld, [&]
      {
         project = Document::open(*studio_.file(), kProjectSchema);
         plan = game_world::plan(*project, source);
      }))
      {
         return;
      }

      if (plan.action == game_world::Action::Linked)
      {
         studio_.show_page(studio_.world().id());
         say(message("The game names this world already (", plan.relative, ")"));
         return;
      }

      if (plan.action == game_world::Action::Link)
      {
         auto link = [this, project, source] { run_add(project, source, std::nullopt); };

         if (plan.replaces)
         {
            confirm(kAddWorld, message("The game names ", *plan.replaces, " now. Use ", plan.relative, " instead?"),
                    "Use it", link);
         }
         else
         {
            link();
         }

         return;
      }

      // The form imports into the world only to look ahead; run_add() opens it again.
      std::shared_ptr<World> target;
      std::shared_ptr<ImportForm> form;

      if (!attempt(kAddWorld, [&]
      {
         target = game_world::target_world(*project, plan);
         form = std::make_shared<ImportForm>(
            *target, std::make_shared<World>(source),
            message("This world is not in the game yet. Its maps are imported into ",
                    plan.creates ? "a new world" : "the game's world", " (", plan.relative,
                    ") first, then the game names it."),
            true);
      }))
      {
         return;
      }

      show_form(message(kAddWorld, ": import into ", plan.relative), form, "Import",
                [this, project, source, target, form] { run_add(project, source, form->choice()); });
   });
}

void GameCommands::run_add(std::shared_ptr<Document> project, const std::filesystem::path& source,
                           const std::optional<game_world::Choice>& chosen)
{
   std::filesystem::path file = project->path();
   std::vector<std::string> lines;
   EngineFinder engine = [file, shipped = program_.engine] { return engine_folder::find(file, shipped); };

   if (!attempt(kAddWorld, [&] { lines = game_world::run(*project, source, chosen, engine); }))
   {
      return;
   }

   open_settled(file, [this, lines]
   {
      studio_.show_page(studio_.world().id());
      say(message(kAddWorld, ": ", lines.back()));
      tell(kAddWorld, join(lines, "\n"));
   });
}

// -- the World page without a world --------------------------------------------------------------

Node GameCommands::view()
{
   if (!studio_.has_game())
   {
      return nodes::column({
         nodes::label("No game is open", TextStyle::Heading),
         nodes::label("Open a game's project manifest (its reference/project.json) or make a new game; its world shows "
                      "here."),
         nodes::row({nodes::button("Open...", [this] { choose_file(); }),
                     nodes::button("New game...", [this] { new_game(); }),
                     nodes::button("Open a sample...", [this] { open_sample(); })}),
      });
   }

   return nodes::column({
      nodes::label("This game has no world yet", TextStyle::Heading),
      nodes::label("A world holds the game's maps and tilesets. Create a new, empty one in the game "
                   "(data/world.json), or add an existing world: the engine's map sandbox or another world file, "
                   "imported into the game when it is outside it."),
      nodes::row({nodes::button(kCreateWorld, [this] { create_world(); }),
                  nodes::button("Add an existing world...", [this] { add_world(); })}),
   });
}

} // namespace jasper
