/// @file
/// See plugin_programs.h.
#include "plugin_panels/plugin_programs.h"

#include <algorithm>

#include "builds/command_text.h"
#include "collections.h"
#include "errors.h"
#include "pages/project_manifest.h"
#include "plugin_panels/command_form.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kPlugins = "Plugins";

/// @name The Python editor's programs
///@{
constexpr const char* kCommandTool = "capsule-studio";
constexpr const char* kWindowTool = "plugin-panel";
constexpr const char* kMapEditor = "map-editor";
constexpr const char* kBestiaryEditor = "bestiary-editor";
///@}

constexpr const char* kEngineVariable = "CAPSULE_ENGINE";
constexpr double kLookSeconds = 0.2;
constexpr size_t kLinesKept = 5000;
constexpr float kLogLines = 10;

} // namespace

PluginPrograms::PluginPrograms(OpenPlugins& plugins) : plugins_(plugins)
{
}

// -- what they print --------------------------------------------------------------------------------------------------

Node PluginPrograms::view()
{
   return log().value_or(nodes::column(std::vector<Node>()));
}

std::optional<Node> PluginPrograms::log()
{
   if (lines_.empty())
   {
      return std::nullopt;
   }

   CodeNode output;
   output.text = join({lines_.begin(), lines_.end()}, "\n");
   output.is_read_only = true;
   output.has_line_numbers = false;
   output.target = CodeNode::Target{.number = lines_added_, .line = count_of(lines_), .column = 1,
                                    .takes_focus = false};
   std::string state = running_.empty() ? "Output" : "Running: " + names_joined(running_, &Running::title);
   return nodes::column({
      nodes::row({nodes::label(state).with({.fills = true}),
                  nodes::button("Stop", [this] { stop(); }).with({.key = kStop, .enabled = !running_.empty()}),
                  nodes::button("Clear", [this]
                  {
                     lines_.clear();
                     refresh();
                  }).with({.key = "clear plugin output"})}),
      Node{std::move(output)}.with({.key = kOutput, .height = kLogLines}),
   });
}

void PluginPrograms::add(const std::string& line)
{
   lines_.push_back(line);
   lines_added_++;

   if (lines_.size() > kLinesKept)
   {
      lines_.pop_front();
   }
}

// -- starting them ----------------------------------------------------------------------------------------------------

void PluginPrograms::open(const PluginWindow& window)
{
   start(window.title, kWindowTool, {window.id, plugins_.project()->path().string()});
}

void PluginPrograms::open_map_editor()
{
   attempt(kPlugins, [this]
   {
      const Document& project = *plugins_.project();
      project_manifest::Files files = project_manifest::files(project.data(), project.path());
      auto world = files.find("maps");

      if (world == files.end())
      {
         throw DocumentError("the game has no maps");
      }

      start("map editor", kMapEditor, {world->second.string()});
   });
}

void PluginPrograms::open_bestiary_editor()
{
   start("bestiary editor", kBestiaryEditor, {plugins_.project()->path().string()});
}

void PluginPrograms::run(const PluginCommand& command)
{
   auto form = std::make_shared<CommandForm>(command);

   if (command.arguments.empty())
   {
      start(form->title(), kCommandTool,
            {"--project", plugins_.project()->path().string(), command.group, command.name});
   }
   else
   {
      ask(command, form);
   }
}

void PluginPrograms::ask(const PluginCommand& command, std::shared_ptr<CommandForm> form)
{
   show_form(form->title(), form, "Run", [this, command, form]
   {
      if (std::vector<std::string> missing = form->missing(); !missing.empty())
      {
         tell(form->title(), "These are needed: " + join(missing, ", "));

         // Asked again with what was entered.
         ask(command, form);
         return;
      }

      std::vector<std::string> arguments = {"--project", plugins_.project()->path().string(), command.group,
                                            command.name};
      append(arguments, form->arguments());
      start(form->title(), kCommandTool, arguments);
   });
}

void PluginPrograms::start(const std::string& title, const std::string& tool,
                           const std::vector<std::string>& arguments)
{
   auto go_on = [this, title, tool, arguments]
   {
      attempt(kPlugins, [&] { start_saved(title, tool, arguments); });
   };

   if (plugins_.workspace().unsaved().empty())
   {
      go_on();
      return;
   }

   confirm("Run command", "It works on the saved game. Save all changes first?", "Save all", [this, go_on]
   {
      if (save_all && attempt(kPlugins, save_all))
      {
         go_on();
      }
   });
}

void PluginPrograms::start_saved(const std::string& title, const std::string& tool,
                                 const std::vector<std::string>& arguments)
{
   PluginTools tools = plugins_.tools();
   ProgramStart start = {.command = tools.editor.tool(tool, arguments),
                         .folder = project_manifest::game_folder(plugins_.project()->path()),
                         .environment = {{kEngineVariable, tools.engine.string()}}};
   auto program = std::make_unique<RunningProgram>(start);

   if (running_.empty())
   {
      written_ = times();
   }

   std::vector<std::string> shown = {tool};
   append(shown, arguments);
   add("$ " + command_text::join(shown));
   running_.push_back({title, std::move(program)});
   looking_.set(later(kLookSeconds, [this] { look(); }));
}

void PluginPrograms::stop()
{
   for (const Running& one : running_)
   {
      one.program->stop();
   }
}

// -- what becomes of them ---------------------------------------------------------------------------------------------

void PluginPrograms::look()
{
   std::vector<std::string> ended;
   bool has_news = false;

   for (const Running& one : running_)
   {
      std::optional<int> code = one.program->exit_code();

      for (const PrintedLine& line : one.program->new_lines())
      {
         add(line.text);
         has_news = true;
      }

      if (code)
      {
         add(message(one.title, " ended (exit status ", *code, ")"));
         ended.push_back(one.title);
      }
   }

   std::erase_if(running_, [](const Running& one) { return one.program->exit_code().has_value(); });

   if (!running_.empty())
   {
      looking_.set(later(kLookSeconds, [this] { look(); }));
   }

   if (!ended.empty())
   {
      show_changes(join(ended, ", "));
   }

   if (has_news || !ended.empty())
   {
      refresh();
   }
}

PluginPrograms::Times PluginPrograms::times() const
{
   Times found;

   if (plugins_.project() == nullptr)
   {
      return found;
   }

   for (const std::shared_ptr<Document>& document : plugins_.workspace().documents())
   {
      std::error_code missing;
      found[document->path()] = std::filesystem::last_write_time(document->path(), missing);
   }

   return found;
}

void PluginPrograms::show_changes(const std::string& by)
{
   Times now = times();
   std::vector<std::string> changed;

   for (const auto& [file, time] : now)
   {
      auto before = written_.find(file);

      if (before != written_.end() && before->second != time)
      {
         changed.push_back(file.filename().string());
      }
   }

   written_ = now;

   if (changed.empty())
   {
      return;
   }

   if (plugins_.workspace().unsaved().empty())
   {
      reopen(by, changed.size());
      return;
   }

   confirm(kPlugins, message(by, " changed these files:\n\n", join(changed, "\n"), "\n\nOpen the game again? The "
                             "changes that are not saved here are lost."),
           "Open again", [this, by, count = changed.size()] { reopen(by, count); });
}

void PluginPrograms::reopen(const std::string& by, size_t changed)
{
   if (open_again)
   {
      open_again([this, by, changed]
      {
         say(message(by, " changed ", changed, " file(s); the game was opened again"));
      });
   }
}

} // namespace jasper
