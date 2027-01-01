/// @file
/// See battle_page.h.
#include "pages/battle_page.h"

#include <algorithm>

#include "battle_panels/battle_panels.h"
#include "battle_panels/logic/effects_panel.h"
#include "battles/battle_split.h"
#include "battles/old_forms.h"
#include "files.h"
#include "json/json_text.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

using namespace battle_edits;

namespace
{

constexpr const char* kContent = "content";
constexpr const char* kStructure = "structure";
constexpr const char* kLogic = "logic";
constexpr const char* kPlugins = "plugins";

/// @name What the menus and questions are called
///@{
constexpr const char* kMigrate = "Migrate stages and chart";
constexpr const char* kNew = "New battle data";
constexpr const char* kOpen = "Open battle data";
constexpr const char* kSplit = "Split battle data";
constexpr const char* kValidate = "Validate";
///@}

/// A longer message of the compiler is cut in the status line; its tip has all of it.
constexpr size_t kLongestStatus = 160;

constexpr float kNavigatorWidth = 30;

std::string file_text(const Document* document)
{
   return document == nullptr ? "" : document->path().filename().string() + (document->dirty() ? " *" : "");
}

} // namespace

BattlePage::BattlePage(const std::filesystem::path& shipped_engine) :
   StudioPage({"battle-editor"}), shipped_engine_(shipped_engine)
{
   add_group(kContent, "Content", views::content_panels(*this));
   add_group(kStructure, "Structure", views::structure_panels(*this));
   add_group(kLogic, "Logic", views::logic_panels(*this));
   panel_ = groups_.front().panels.front()->id();
}

BattlePage::~BattlePage() = default;

void BattlePage::add_group(const std::string& id, const std::string& title, Panels panels)
{
   for (const std::unique_ptr<views::BattlePanel>& one : panels)
   {
      one->on_change = [this] { refresh(); };
      one->on_status = [this](const std::string& line) { say(line); };
   }

   groups_.push_back({id, title, std::move(panels)});
}

// -- what is open -----------------------------------------------------------------------------------------------------

BattleProject* BattlePage::project() const
{
   return project_.get();
}

std::optional<std::string> BattlePage::problem() const
{
   if (project_ == nullptr)
   {
      return std::nullopt;
   }

   std::string revisions = project_->revisions();

   if (!checked_ || checked_->revisions != revisions)
   {
      std::vector<std::string> problems = project_->target_problems();
      checked_ = {std::move(revisions), problems.empty() ? std::nullopt : std::optional(problems.front())};
   }

   return checked_->problem;
}

std::string BattlePage::id() const
{
   return kId;
}

std::string BattlePage::title() const
{
   return "Battle";
}

std::string BattlePage::file_key() const
{
   return "battle";
}

void BattlePage::open_file(const std::filesystem::path& path)
{
   try
   {
      project_ = std::make_unique<BattleProject>(path, workspace(), [path, shipped = shipped_engine_]
      {
         return engine_folder::find(path, shipped);
      });
   }
   catch (const NeedsSplitError&)
   {
      single_file_ = path;
      throw;
   }

   if (GamePlugins* followers = plugins())
   {
      project_->set_plugins([followers](const std::string& kind, const std::string& old, const NewName& name,
                                        const std::string& label)
      {
         return followers->open.follow_battle_rename(kind, old, name, label);
      });
   }
}

void BattlePage::close_file()
{
   if (project_ != nullptr)
   {
      front().stop();
   }

   plugin_panel_.clear();
   project_.reset();
   single_file_.reset();
   checked_.reset();

   for (views::BattlePanel* one : all_panels())
   {
      one->reset();
   }
}

// -- its panels -------------------------------------------------------------------------------------------------------

std::vector<views::BattlePanel*> BattlePage::all_panels() const
{
   std::vector<views::BattlePanel*> all;

   for (const Group& group : groups_)
   {
      for (const std::unique_ptr<views::BattlePanel>& one : group.panels)
      {
         all.push_back(one.get());
      }
   }

   return all;
}

std::vector<Panel*> BattlePage::inner_panels()
{
   std::vector<views::BattlePanel*> all = all_panels();
   return {all.begin(), all.end()};
}

views::BattlePanel* BattlePage::find(const std::string& id) const
{
   std::vector<views::BattlePanel*> all = all_panels();
   auto found = std::ranges::find_if(all, [&](const views::BattlePanel* one) { return one->id() == id; });
   return found != all.end() ? *found : nullptr;
}

views::BattlePanel& BattlePage::front() const
{
   return *find(panel_);
}

const std::string& BattlePage::panel() const
{
   return panel_;
}

std::string BattlePage::front_tab() const
{
   return plugin_panel_.empty() ? panel_ : plugin_panel_;
}

void BattlePage::bring_front(const std::string& id)
{
   show_panel(id);
}

void BattlePage::show_panel(const std::string& id)
{
   if (plugin_tabs().has(id))
   {
      front().stop();
      plugin_panel_ = id;
      refresh();
      return;
   }

   if (find(id) != nullptr)
   {
      plugin_panel_.clear();
   }

   // The headings of the navigator are entries too, and show nothing of their own.
   if (id != panel_ && find(id) != nullptr)
   {
      front().stop();
      panel_ = id;
   }

   refresh();
}

void BattlePage::leave()
{
   if (project_ != nullptr)
   {
      front().stop();
   }
}

void BattlePage::open_logic(const std::string& owner)
{
   show_panel(views::kEffectsPanel);

   if (!find(views::kEffectsPanel)->pick(owner))
   {
      say(owner + ": not among the Effects page's owners");
   }
}

void BattlePage::open_logic_text(const std::string& file, int line)
{
   show_panel(views::kEffectsPanel);
   dynamic_cast<views::EffectsPanel&>(*find(views::kEffectsPanel)).open_text(file, line);
}

void BattlePage::open_formula(const std::string& name)
{
   show_panel(views::kFormulasPanel);
   find(views::kFormulasPanel)->pick(name);
}

// -- documents --------------------------------------------------------------------------------------------------------

bool BattlePage::dirty() const
{
   if (project_ == nullptr)
   {
      return false;
   }

   std::vector<std::shared_ptr<Document>> documents = project_->edited_documents();
   return front().has_typed() || std::ranges::any_of(documents, [](const auto& one) { return one->dirty(); });
}

void BattlePage::save()
{
   if (project_ == nullptr)
   {
      return;
   }

   front().take_typed();
   std::vector<std::shared_ptr<Document>> documents = project_->edited_documents();

   for (const std::shared_ptr<Document>& one : documents)
   {
      if (one->dirty())
      {
         one->save();
      }
   }

   for (views::BattlePanel* one : all_panels())
   {
      one->saved();
   }

   refresh();
}

std::optional<std::string> BattlePage::undo_label() const
{
   if (!plugin_panel_.empty())
   {
      return std::nullopt;
   }

   Document* document = front().undo_document();
   return document != nullptr ? document->undo_label() : std::nullopt;
}

std::optional<std::string> BattlePage::redo_label() const
{
   if (!plugin_panel_.empty())
   {
      return std::nullopt;
   }

   Document* document = front().undo_document();
   return document != nullptr ? document->redo_label() : std::nullopt;
}

void BattlePage::undo()
{
   if (project_ != nullptr && plugin_panel_.empty())
   {
      front().take_typed();
      front().undo_document()->undo();
      refresh();
   }
}

void BattlePage::redo()
{
   if (project_ != nullptr && plugin_panel_.empty())
   {
      front().take_typed();
      front().undo_document()->redo();
      refresh();
   }
}

// -- what it shows ----------------------------------------------------------------------------------------------------

Node BattlePage::view()
{
   if (project_ == nullptr)
   {
      return closed_view();
   }

   // A plugin's panel goes when the plugins are read again.
   if (!plugin_tabs().has(plugin_panel_))
   {
      plugin_panel_.clear();
   }

   Node shown = plugin_panel_.empty() ? nodes::embedded(front()) : plugin_tabs().view(plugin_panel_);
   return nodes::column({
      old_forms(),
      nodes::split(true, {navigator(), shown.with({.key = front_tab(), .fills = true})})
         .with({.fills = true}),
      status_line(),
   }).with({.fills = true});
}

Node BattlePage::closed_view()
{
   if (single_file_)
   {
      return nodes::column({
         nodes::label(kSplit, TextStyle::Heading),
         nodes::label(single_file_->filename().string() + " holds the battle structure that now lives in its own file. "
                      "Splitting moves the values unchanged."),
         nodes::row({nodes::button("Split it into two files", [this, path = *single_file_] { split(path); })}),
      });
   }

   return nodes::column({
      nodes::label("This game has no battle data.", TextStyle::Heading),
      nodes::label("Open a game's battle data (its battle.json) or create new battle data to start editing its content "
                   "(species, moves, types, parties, presenters), its structure and its logic."),
      nodes::row({nodes::button(message(kOpen, "..."), [this] { choose_battle(); }),
                  nodes::button(message(kNew, "..."), [this] { make_battle(); })}),
   });
}

Document* BattlePage::document_of(const Group& group) const
{
   return group.id == kContent ? &project_->battle()
      : group.id == kStructure ? &project_->structure() : &project_->ruleset();
}

Node BattlePage::navigator()
{
   std::vector<ListEntry> entries;

   for (const Group& group : groups_)
   {
      Document* shared = document_of(group);
      ListEntry heading = {.id = group.id, .text = group.title, .detail = file_text(shared),
                           .style = TextStyle::Heading};

      for (const std::unique_ptr<views::BattlePanel>& one : group.panels)
      {
         const Document* edited = one->edited();
         heading.entries.push_back({.id = one->id(), .text = one->shown_title(),
                                    .detail = edited != shared ? file_text(edited) : "",
                                    .tip = "Edits " + edited->path().filename().string()});
      }

      entries.push_back(std::move(heading));
   }

   if (std::vector<TabsNode::Tab> added = plugin_tabs().tabs(); !added.empty())
   {
      ListEntry heading = {.id = kPlugins, .text = "Plugins", .style = TextStyle::Heading};

      for (const TabsNode::Tab& tab : added)
      {
         heading.entries.push_back({.id = tab.id, .text = tab.title});
      }

      entries.push_back(std::move(heading));
   }

   return nodes::list(std::move(entries), front_tab(), [this](const std::string& id) { show_panel(id); })
      .with({.key = kNavigator, .width = kNavigatorWidth});
}

Node BattlePage::status_line() const
{
   std::optional<std::string> wrong = problem();
   std::string text = wrong ? "compile error: " + *wrong : "battle data compiles";
   std::string shown = first_characters(text, kLongestStatus);
   return nodes::label(shown.size() < text.size() ? shown + "..." : text, wrong ? TextStyle::Error : TextStyle::Muted)
      .with({.key = kStatus, .tip = text});
}

std::optional<Node> BattlePage::old_forms()
{
   if (!old_forms::are_used(*project_))
   {
      return std::nullopt;
   }

   return nodes::row({
      nodes::label("This battle data has stage or type chart data of an older version, which the engine no longer "
                   "reads. "
                   "The values move into the stages list and the chart's tiers (one undo step).", TextStyle::Warning)
         .with({.fills = true}),
      nodes::button(kMigrate, [this] { migrate(); }),
   }).with({.key = "old forms"});
}

std::vector<PageMenu> BattlePage::menus()
{
   bool is_open = project_ != nullptr;
   std::vector<MenuEntry> entries = {
      {.label = message(kNew, "..."), .click = [this] { make_battle(); }},
      {.label = message(kOpen, "..."), .click = [this] { choose_battle(); }},
      {.label = kMigrate, .click = [this] { migrate(); }, .is_enabled = is_open},
      {.label = kValidate, .click = [this] { validate(); }, .is_enabled = is_open},
   };

   for (const Group& group : groups_)
   {
      MenuEntry inside = {.label = group.title, .click = {}, .is_enabled = is_open};

      for (const std::unique_ptr<views::BattlePanel>& one : group.panels)
      {
         inside.entries.push_back({.label = one->title(), .click = [this, id = one->id()] { show_panel(id); },
                                   .is_ticked = one->id() == front_tab()});
      }

      entries.push_back(std::move(inside));
   }

   return {{"Battle", std::move(entries)}};
}

// -- what its menus do ------------------------------------------------------------------------------------------------

void BattlePage::settled(std::function<void()> then) const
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

void BattlePage::make_battle()
{
   settled([this]
   {
      if (on_new_battle)
      {
         on_new_battle([this](const std::filesystem::path& made) { open_battle(made); });
      }
   });
}

void BattlePage::choose_battle()
{
   settled([this]
   {
      Panel::open_file({kOpen, {"json"}}, [this](const std::filesystem::path& path) { open_battle(path); });
   });
}

void BattlePage::open_battle(const std::filesystem::path& path)
{
   try
   {
      open(path);
   }
   catch (const NeedsSplitError&)
   {
      // The page offers to split it.
      refresh();
   }
   catch (const StudioError& error)
   {
      tell(kOpen, message(path.string(), ": ", error.what()));
   }
}

void BattlePage::split(const std::filesystem::path& path)
{
   attempt(kSplit, [&]
   {
      std::filesystem::path made = battle_split::run(path);
      open(path);
      say(message("Split ", path.filename().string(), ": its structure moved to ", made.filename().string()));
   });
}

void BattlePage::migrate()
{
   front().take_typed();
   attempt(kMigrate, [this]
   {
      std::vector<std::string> changed;
      project_->edit(kMigrate, [&] { changed = old_forms::migrate(*project_); });
      say(changed.empty() ? "Nothing to migrate" : "Migrated: " + join(changed, ", "));
   });
}

void BattlePage::validate()
{
   front().take_typed();
   std::optional<std::string> wrong = problem();

   if (wrong)
   {
      tell(kValidate, *wrong);
   }
   else
   {
      say("The battle data compiles.");
   }
}

} // namespace jasper
