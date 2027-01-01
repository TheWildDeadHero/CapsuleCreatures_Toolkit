/// @file
/// See scripts_page.h.
#include "pages/scripts_page.h"

#include <algorithm>

#include "errors.h"
#include "files.h"
#include "pages/declaration_form.h"
#include "pages/engine_folder.h"
#include "pages/placeholders_panel.h"
#include "pages/script_settings_panel.h"
#include "text.h"

namespace jasper
{

namespace
{

/// Seconds after the last key before the sources are checked again.
constexpr double kCheckDelay = 0.4;

/// @name Sizes, in characters and lines
///@{
constexpr float kOutlineWidth = 30;
constexpr float kSideWidth = 42;
constexpr float kProblemsHeight = 8;
constexpr float kSeverityWidth = 9;
constexpr float kPlaceWidth = 26;
///@}

/// The entry over the sources in the outline; a source's own entry goes on with "/" and its path.
constexpr const char* kSourcesEntry = "sources";
constexpr const char* kManifestEnding = "json";
constexpr const char* kSourceEnding = "cscript";

/// The kinds whose declarations the outline shows at first.
constexpr std::array<ScriptOutline::Kind, 3> kOpenKinds = {
   ScriptOutline::Kind::Script, ScriptOutline::Kind::Flag, ScriptOutline::Kind::Variable,
};

std::string entry_of(const ScriptOutline::Item& item)
{
   return message(item.name, "@", item.file, ":", item.line);
}

std::string entry_of(const std::string& source)
{
   return message(kSourcesEntry, "/", source);
}

/// A source's name in a list, with a star while it has changes.
std::string shown_name(const ScriptProject& project, const std::string& source)
{
   return std::filesystem::path(source).filename().string() + (project.is_changed(source) ? " *" : "");
}

} // namespace

ScriptsPage::ScriptsPage(const std::filesystem::path& shipped_engine)
   : shipped_engine_(shipped_engine),
     settings_(std::make_unique<ScriptSettingsPanel>(*this)),
     placeholders_(std::make_unique<PlaceholdersPanel>(*this))
{
   for (Panel* panel : ScriptsPage::inner_panels())
   {
      panel->on_change = [this] { refresh(); };
      panel->on_status = [this](const std::string& line) { say(line); };
   }
}

const ScriptProject* ScriptsPage::project() const
{
   return open_ ? &open_->project : nullptr;
}

const ScriptSurroundings* ScriptsPage::surroundings() const
{
   return open_ ? &open_->surroundings : nullptr;
}

const ScriptCheck* ScriptsPage::checked() const
{
   return open_ ? &open_->check : nullptr;
}

std::string ScriptsPage::id() const
{
   return "scripts";
}

std::string ScriptsPage::title() const
{
   return "Scripts";
}

std::string ScriptsPage::file_key() const
{
   return "scripts";
}

std::vector<Panel*> ScriptsPage::inner_panels()
{
   return {settings_.get(), placeholders_.get()};
}

bool ScriptsPage::dirty() const
{
   return open_ && open_->project.dirty();
}

std::optional<std::string> ScriptsPage::undo_label() const
{
   return open_ ? open_->project.undo_label() : std::nullopt;
}

std::optional<std::string> ScriptsPage::redo_label() const
{
   return open_ ? open_->project.redo_label() : std::nullopt;
}

// -- files ------------------------------------------------------------------------------------------------------------

ScriptSurroundings ScriptsPage::read_surroundings(const ScriptProject& project) const
{
   return {project.manifest(), project.path(), engine_folder::find(project.path(), shipped_engine_)};
}

void ScriptsPage::open_file(const std::filesystem::path& path)
{
   ScriptProject project = ScriptProject::open(path, workspace());
   ScriptSurroundings surroundings = read_surroundings(project);
   ScriptWords words(surroundings.language());
   ScriptColors colors(words, surroundings.language());
   std::vector<std::string> sources = project.sources();

   open_.emplace(Open{std::move(project), std::move(surroundings), std::move(words), std::move(colors), {}});
   source_ = sources.empty() ? "" : sources.front();
   check_sources();
}

void ScriptsPage::close_file()
{
   if (waiting_)
   {
      waiting_->cancel();
   }

   waiting_.reset();
   open_.reset();
   target_.reset();
   insertion_.reset();
   source_.clear();
   picked_.clear();
}

void ScriptsPage::save()
{
   if (open_)
   {
      open_->project.save();
      refresh();
   }
}

void ScriptsPage::save_source()
{
   attempt("Save", [this]
   {
      open_->project.save(source_);
      say("Saved " + source_);
   });
}

void ScriptsPage::appear()
{
   // The manifests the scripts name may have changed on another page.
   if (open_)
   {
      attempt("Scripts", [this] { read_again(); });
   }
}

void ScriptsPage::read_again()
{
   open_->surroundings = read_surroundings(open_->project);
   check_sources();
}

void ScriptsPage::new_scripts()
{
   save_file({"New scripts manifest", {kManifestEnding}, {}, "scripts.json"}, [this](const std::filesystem::path& path)
   {
      attempt("New scripts", [&]
      {
         ScriptProject::create(path, workspace());
         open(path);
      });
   });
}

void ScriptsPage::open_scripts()
{
   Panel::open_file({"Open scripts", {kManifestEnding}}, [this](const std::filesystem::path& path)
   {
      attempt("Open scripts", [&] { open(path); });
   });
}

// -- changes ----------------------------------------------------------------------------------------------------------

void ScriptsPage::undo()
{
   step(&ScriptProject::undo);
}

void ScriptsPage::redo()
{
   step(&ScriptProject::redo);
}

void ScriptsPage::step(void (ScriptProject::*work)())
{
   if (!open_)
   {
      return;
   }

   (open_->project.*work)();
   std::vector<std::string> sources = open_->project.sources();

   // The source shown may just have left the project.
   if (!contains(sources, source_))
   {
      source_ = sources.empty() ? "" : sources.front();
   }

   check_sources();
   refresh();
}

void ScriptsPage::type(const std::string& source, const std::string& text)
{
   open_->project.type(source, text);

   // The source's control has followed what was asked of it before.
   target_.reset();
   insertion_.reset();

   if (waiting_)
   {
      waiting_->cancel();
   }

   waiting_ = later(kCheckDelay, [this]
   {
      if (open_)
      {
         open_->project.end_typing();
         check_sources();
         refresh();
      }
   });
   refresh();
}

void ScriptsPage::check_sources()
{
   if (waiting_)
   {
      waiting_->cancel();
      waiting_.reset();
   }

   open_->check = open_->surroundings.check(open_->project.manifest(), open_->project.texts());
   say((open_->check.bank ? "Compiles: " : "Does not compile: ") + open_->check.summary);
}

bool ScriptsPage::change(const std::string& title, const Change& work, bool reads_again)
{
   return open_ && attempt(title, [&]
   {
      work(open_->project, open_->surroundings);

      if (reads_again)
      {
         read_again();
      }
      else
      {
         check_sources();
      }
   });
}

void ScriptsPage::declare()
{
   std::vector<std::string> sources = open_->project.sources();

   if (sources.empty())
   {
      return;
   }

   auto wanted = std::make_shared<ScriptProject::Declaration>();
   wanted->source = source_.empty() ? sources.front() : source_;
   wanted->lifetime = open_->surroundings.language().lifetimes.front();

   show_form("Declare a flag or variable", declaration_form(wanted, open_->project, open_->surroundings.language()),
             "Declare", [this, wanted]
   {
      change("Declare", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
      {
         std::string line = project.declare(*wanted, surroundings.language(), open_->check.outline);
         say(message(wanted->source, ": ", line));
      });
   });
}

void ScriptsPage::ask_rename()
{
   if (const ScriptOutline::Item* item = item_of(picked_))
   {
      ask_new_name(item->name);
      return;
   }

   ask_text("Rename", "Name to rename:", "", [this](const std::string& name) { ask_new_name(name); });
}

void ScriptsPage::ask_new_name(const std::string& old_name)
{
   ask_text("Rename", message("New name for ", old_name, ":"), old_name, [this, old_name](const std::string& name)
   {
      if (name != old_name && open_)
      {
         rename(old_name, name);
      }
   });
}

void ScriptsPage::rename(const std::string& old_name, const std::string& name)
{
   change("Rename", [&](ScriptProject& project, const ScriptSurroundings& surroundings)
   {
      EngineFinder engine = [file = project.path(), shipped = shipped_engine_]
      {
         return engine_folder::find(file, shipped);
      };
      int count = project.rename(old_name, name, surroundings.language(), open_->check.outline, engine);
      picked_.clear();
      say(message("Renamed ", old_name, " to ", name, " in ", count, " place(s)"));
   });
}

void ScriptsPage::add_source()
{
   std::filesystem::path folder = open_->project.path().parent_path();

   save_file({"Add a source", {kSourceEnding}, folder, message("new.", kSourceEnding)},
             [this, folder](const std::filesystem::path& path)
   {
      change("Add source", [&](ScriptProject& project, const ScriptSurroundings&)
      {
         std::string added = relative_path(path, folder);
         project.add_source(added);
         source_ = added;
      });
   });
}

void ScriptsPage::remove_source()
{
   confirm("Remove source", message("Take ", source_, " out of the scripts? The file stays on the disk."), "Remove",
           [this, source = source_]
   {
      change("Remove source", [&](ScriptProject& project, const ScriptSurroundings&)
      {
         project.remove_source(source);
         std::vector<std::string> left = project.sources();
         source_ = left.empty() ? "" : left.front();
      });
   });
}

void ScriptsPage::insert(const std::string& text)
{
   insertion_ = {++last_request_, text};
   refresh();
}

void ScriptsPage::go_to(const std::string& file, int line, int column)
{
   if (contains(open_->project.sources(), file))
   {
      source_ = file;
      insertion_.reset();
      target_ = {++last_request_, std::max(line, 1), std::max(column, 1)};
      refresh();
   }
}

void ScriptsPage::show_source(const std::string& source)
{
   // Its control is a new one: it must not follow what was asked of another source.
   source_ = source;
   target_.reset();
   insertion_.reset();
   refresh();
}

// -- what it shows ----------------------------------------------------------------------------------------------------

bool ScriptsPage::can_edit() const
{
   return !source_.empty() && !open_->project.is_unreadable(source_);
}

std::vector<PageMenu> ScriptsPage::menus()
{
   bool is_open = open_.has_value();
   bool has_source = is_open && !source_.empty();
   std::vector<MenuEntry> templates;

   for (const auto& [word, text] : ScriptWords::templates())
   {
      templates.push_back({word, [this, text] { insert(text); }});
   }

   return {{"Script", {
      {.label = "Check", .click = [this] { appear(); }, .is_enabled = is_open, .shortcut = 'k'},
      {"Save This Source", [this] { save_source(); }, has_source && open_->project.is_changed(source_)},
      {},
      {.label = "Declare Flag or Variable...", .click = [this] { declare(); }, .is_enabled = is_open,
       .shortcut = 'D'},
      {.label = "Rename...", .click = [this] { ask_rename(); }, .is_enabled = is_open, .shortcut = 'R'},
      {.label = "Insert Statement", .click = {}, .is_enabled = has_source && can_edit(), .entries = templates},
      {},
      {"Add Source...", [this] { add_source(); }, is_open},
      {"Remove This Source...", [this] { remove_source(); }, has_source},
   }}};
}

Node ScriptsPage::tools()
{
   return nodes::column({
      nodes::button("Declare flag or variable...", [this] { declare(); })
         .with({.tip = "Add a declaration to a source"}),
      nodes::button("Rename...", [this] { ask_rename(); })
         .with({.tip = "Rename the declaration picked in the outline everywhere"}),
      nodes::button("Add source...", [this] { add_source(); }).with({.tip = "Add a script file to the manifest"}),
   });
}

Node ScriptsPage::view()
{
   if (!open_)
   {
      return closed_view();
   }

   return nodes::split(true, {
      outline_view().with({.width = kOutlineWidth}),
      nodes::split(false, {sources_view().with({.fills = true}), problems_view().with({.height = kProblemsHeight})})
         .with({.fills = true}),
      side_view().with({.width = kSideWidth}),
   });
}

Node ScriptsPage::closed_view()
{
   return nodes::column({
      nodes::label("This game has no scripts open", TextStyle::Heading),
      nodes::label("Scripts say what happens in a game: what people say, what doors do, which flags are set."),
      nodes::row({nodes::button("Open scripts...", [this] { open_scripts(); }),
                  nodes::button("New scripts...", [this] { new_scripts(); })}),
   });
}

Node ScriptsPage::side_view()
{
   Panel& shown = side_ == kSettings ? *settings_ : *placeholders_;
   return nodes::tabs({{kSettings, "Settings"}, {kPlaceholders, "Placeholders"}}, side_,
                      nodes::embedded(shown).with({.key = side_}), [this](const std::string& id)
   {
      side_ = id;
      refresh();
   });
}

const ScriptOutline::Item* ScriptsPage::item_of(const std::string& id) const
{
   for (size_t kind = 0; kind < ScriptOutline::kKinds.size(); kind++)
   {
      const std::vector<ScriptOutline::Item>& items =
         open_->check.outline.items(static_cast<ScriptOutline::Kind>(kind));
      auto found = std::ranges::find_if(items, [&](const ScriptOutline::Item& item) { return entry_of(item) == id; });

      if (found != items.end())
      {
         return &*found;
      }
   }

   return nullptr;
}

void ScriptsPage::open_entry(const std::string& id)
{
   for (const std::string& source : open_->project.sources())
   {
      if (entry_of(source) == id)
      {
         go_to(source, 1);
         return;
      }
   }

   if (const ScriptOutline::Item* item = item_of(id))
   {
      go_to(item->file, item->line);
   }
}

Node ScriptsPage::outline_view()
{
   std::vector<ListEntry> files;

   for (const std::string& source : open_->project.sources())
   {
      files.push_back({.id = entry_of(source), .text = shown_name(open_->project, source), .tip = source});
   }

   std::vector<ListEntry> top = {{.id = kSourcesEntry, .text = "Sources", .detail = message(files.size()),
                                  .entries = files}};

   for (size_t index = 0; index < ScriptOutline::kKinds.size(); index++)
   {
      ScriptOutline::Kind kind = static_cast<ScriptOutline::Kind>(index);
      ListEntry group = {.id = ScriptOutline::kKinds[index].word, .text = ScriptOutline::kKinds[index].title};
      group.starts_open = std::ranges::find(kOpenKinds, kind) != kOpenKinds.end();

      for (const ScriptOutline::Item& item : open_->check.outline.items(kind))
      {
         group.entries.push_back({.id = entry_of(item), .text = item.name, .detail = item.detail,
                                  .tip = message(item.file, ":", item.line)});
      }

      group.detail = message(group.entries.size());
      top.push_back(std::move(group));
   }

   ListNode list = {.entries = std::move(top), .selected = picked_, .select = {}, .activate = {}, .tick = {}};
   list.select = [this](const std::string& id)
   {
      picked_ = id;
      refresh();
   };
   list.activate = [this](const std::string& id) { open_entry(id); };
   return Node{std::move(list), kOutline};
}

Node ScriptsPage::sources_view()
{
   if (source_.empty())
   {
      return nodes::column({nodes::label("These scripts have no sources yet."),
                            nodes::row({nodes::button("Add source...", [this] { add_source(); })})});
   }

   std::vector<TabsNode::Tab> tabs;

   for (const std::string& source : open_->project.sources())
   {
      tabs.push_back({source, shown_name(open_->project, source)});
   }

   Node code = {code_view(source_), kSource + source_};
   return nodes::tabs(std::move(tabs), source_, code.with({.fills = true}),
                      [this](const std::string& source) { show_source(source); });
}

CodeNode ScriptsPage::code_view(const std::string& source)
{
   auto text = open_->project.texts().find(source);
   CodeNode code = {.text = text != open_->project.texts().end() ? text->second : "", .commit = {}, .color = {},
                    .complete = {}, .help = {}};
   code.is_read_only = open_->project.is_unreadable(source);
   code.target = target_;
   code.insertion = insertion_;

   if (code.is_read_only)
   {
      code.text = source + " is not UTF-8 text: convert it to UTF-8 to edit it here";
      return code;
   }

   for (const ScriptDiagnostic& found : open_->check.diagnostics)
   {
      if (found.place.file == source && found.place.line > 0)
      {
         code.marks.push_back({found.place.line, found.place.column, found.is_error, found.reason});
      }
   }

   code.commit = [this, source](const std::string& typed) { type(source, typed); };
   code.color = [this](const std::string& shown)
   {
      return open_ ? open_->colors.spans(shown) : std::vector<CodeNode::Span>();
   };
   code.complete = [this](const std::string& before)
   {
      return open_ ? open_->words.completions(before, open_->check) : std::vector<std::string>();
   };
   code.help = [](const std::string& before, const std::string& word) { return ScriptWords::help(before, word); };
   return code;
}

Node ScriptsPage::problems_view()
{
   TableNode table = {.columns = {{.title = "", .width = kSeverityWidth}, {.title = "Where", .width = kPlaceWidth},
                                  {.title = "Problem"}},
                      .rows = {}, .select = {}, .activate = {}, .commit = {}};

   for (const ScriptDiagnostic& found : open_->check.diagnostics)
   {
      std::string file = found.place.file.empty() ? open_->project.path().filename().string() : found.place.file;
      std::string line = found.place.line > 0 ? message(":", found.place.line) : "";
      table.rows.push_back({{found.is_error ? "error" : "warning",
                             found.is_error ? TextStyle::Error : TextStyle::Warning}, {file + line}, {found.reason}});
   }

   table.activate = [this](int row)
   {
      ScriptPlace place = open_->check.diagnostics.at(static_cast<size_t>(row)).place;
      go_to(place.file, place.line, place.column);
   };
   return Node{std::move(table), kProblems};
}

} // namespace jasper
