/// @file
/// See build_panel.h.
#include "pages/build_panel.h"

#include <algorithm>
#include <utility>

#include "builds/build_tools.h"
#include "builds/command_text.h"
#include "collections.h"
#include "errors.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

using namespace builds;

namespace
{

constexpr const char* kBuild = "Build";
constexpr const char* kBuildAndDebug = "Build and Debug";
constexpr const char* kAllTargets = "all";

/// @name What the user's choices are remembered as
///@{
constexpr const char* kGameChoices = "build/game/";
constexpr const char* kEmulators = "build/emulator/";
constexpr const char* kTarget = "build";
constexpr const char* kDebugTarget = "debug";
constexpr const char* kWithDebug = "build_debug";
constexpr const char* kYes = "true";
///@}

constexpr const char* kPoints = "\u2026";
constexpr const char* kErrorMark = "error:";
constexpr size_t kLinesKept = 20000;
constexpr double kLookSeconds = 0.2;

std::vector<std::string> target_ids()
{
   return mapped(BuildTarget::all(), &BuildTarget::id);
}

std::string title_of(const std::string& target)
{
   const BuildTarget* known = BuildTarget::find(target);
   return known != nullptr ? known->title : "All targets";
}

/// Marks the lines that tell of an error.
std::vector<CodeNode::Span> errors_of(const std::string& text)
{
   std::vector<CodeNode::Span> found;

   for (size_t start = 0; start < text.size();)
   {
      size_t end = std::min(text.find('\n', start), text.size());

      if (std::string_view(text).substr(start, end - start).find(kErrorMark) != std::string_view::npos)
      {
         found.push_back({start, end - start, CodeNode::SpanKind::Error});
      }

      start = end + 1;
   }

   return found;
}

} // namespace

BuildPanel::BuildPanel(UserSettings& settings, GameFinder game, std::function<void()> save_all,
                       std::filesystem::path shipped_engine) :
   settings_(settings), game_(std::move(game)), save_all_(std::move(save_all)),
   shipped_engine_(std::move(shipped_engine))
{
}

bool BuildPanel::is_shown() const
{
   return is_shown_;
}

bool BuildPanel::is_busy() const
{
   return program_ != nullptr;
}

const std::deque<std::string>& BuildPanel::lines() const
{
   return lines_;
}

bool BuildPanel::can_build() const
{
   return game_().has_value() && (!is_busy() || is_game_);
}

// -- what it shows ----------------------------------------------------------------------------------------------------

Node BuildPanel::view()
{
   CodeNode log;
   log.text = join({lines_.begin(), lines_.end()}, "\n");
   log.is_read_only = true;
   log.has_line_numbers = false;
   log.color = errors_of;
   log.target = CodeNode::Target{.number = lines_added_, .line = std::max(count_of(lines_), 1), .column = 1,
                                  .takes_focus = false};
   return nodes::column({
      nodes::row({nodes::label(state_).with({.key = "state", .fills = true}),
                  nodes::button("Stop", [this] { stop_build(); }).with({.enabled = is_busy()}),
                  nodes::button("Clear", [this]
                  {
                     lines_.clear();
                     refresh();
                  }),
                  nodes::button("Hide", [this] { show_log(false); })}),
      Node{std::move(log)}.with({.key = "log", .fills = true}),
   }).with({.fills = true});
}

Node BuildPanel::buttons()
{
   return nodes::row({
      nodes::button(kBuild, [this] { build(); }).with({
         .tip = message("Build the game for ", title_of(build_choice()), " (", builds_debug() ? "debug" : "release",
                        " preset). The menu beside it picks what to build."),
         .enabled = can_build()}),
      nodes::menu_button(title_of(build_choice()), build_choices())
         .with({.key = "build choices", .tip = "What to build"}),
      nodes::button(kBuildAndDebug, [this] { build_and_debug(); }).with({
         .tip = message("Build the debug preset for ", title_of(debug_choice()), " and start it (F5). The menu beside "
                        "it picks what to build and start."),
         .enabled = can_build()}),
      nodes::menu_button(title_of(debug_choice()), debug_choices())
         .with({.key = "debug choices", .tip = "What to build and start"}),
      nodes::button("Stop", [this] { stop_build(); }).with({.key = "stop build", .enabled = is_busy()}),
   }).with({.key = "build"});
}

PageMenu BuildPanel::menu()
{
   return {kBuild, {
      {.label = kBuild, .click = [this] { build(); }, .is_enabled = can_build(), .shortcut = 'b'},
      {.label = "Build target", .click = {}, .entries = build_choices()},
      {.label = kBuildAndDebug, .click = [this] { build_and_debug(); }, .is_enabled = can_build(), .shortcut = 'r'},
      {.label = "Build and Debug target", .click = {}, .entries = debug_choices()},
      {.label = "Stop", .click = [this] { stop_build(); }, .is_enabled = is_busy(), .shortcut = '.'},
      {},
      log_entry(),
   }};
}

std::vector<MenuEntry> BuildPanel::build_choices()
{
   std::vector<std::string> targets = target_ids();
   targets.emplace_back(kAllTargets);
   std::vector<MenuEntry> entries = mapped(targets, [this](const std::string& target)
   {
      return MenuEntry{.label = title_of(target), .click = [this, target] { remember(kTarget, target); },
                       .is_ticked = target == build_choice()};
   });
   append(entries, std::vector<MenuEntry>
   {
      {},
      {.label = "Debug preset", .click = [this] { remember(kWithDebug, builds_debug() ? "" : kYes); },
       .is_ticked = builds_debug()},
      {},
      log_entry(),
   });
   return entries;
}

std::vector<MenuEntry> BuildPanel::debug_choices()
{
   std::vector<MenuEntry> entries = mapped(BuildTarget::all(), [this](const BuildTarget& target)
   {
      return MenuEntry{.label = target.title, .click = [this, id = target.id] { remember(kDebugTarget, id); },
                       .is_ticked = target.id == debug_choice()};
   });
   entries.emplace_back();

   for (const BuildTarget& target : BuildTarget::all())
   {
      if (target.run_kind != RunKind::Native)
      {
         entries.push_back(emulator_menu(target));
      }
   }

   append(entries, std::vector<MenuEntry>{{}, log_entry()});
   return entries;
}

MenuEntry BuildPanel::emulator_menu(const BuildTarget& target)
{
   std::string key = kEmulators + target.id;
   std::string used = settings_.text(key);
   std::vector<MenuEntry> entries = {
      {.label = "The first one found on this computer", .click = [this, key]
      {
         settings_.set(key, "");
         refresh();
      }, .is_ticked = used.empty()},
   };

   if (!used.empty())
   {
      entries.push_back({.label = used, .click = [this] { refresh(); }, .is_ticked = true});
   }

   entries.push_back({.label = std::string("Choose program") + kPoints, .click = [this, key]
   {
      open_file({.title = "Choose emulator", .extensions = {}}, [this, key](const std::filesystem::path& program)
      {
         settings_.set(key, program.string());
         refresh();
      });
   }});
   return {.label = target.title + " emulator", .click = {}, .entries = entries};
}

MenuEntry BuildPanel::log_entry()
{
   return {.label = "Show build log", .click = [this] { show_log(!is_shown_); }, .is_ticked = is_shown_};
}

// -- choices ----------------------------------------------------------------------------------------------------------

std::string BuildPanel::build_choice() const
{
   std::vector<std::string> known = target_ids();
   known.emplace_back(kAllTargets);
   return recall(kTarget, known);
}

std::string BuildPanel::debug_choice() const
{
   return recall(kDebugTarget, target_ids());
}

bool BuildPanel::builds_debug() const
{
   return game_() && settings_.text(key_of(kWithDebug)) == kYes;
}

std::string BuildPanel::key_of(const std::string& name) const
{
   return message(kGameChoices, game_().value_or("").string(), "/", name);
}

std::string BuildPanel::recall(const std::string& name, const std::vector<std::string>& known) const
{
   std::string chosen = game_() ? settings_.text(key_of(name)) : "";
   return contains(known, chosen) ? chosen : known.front();
}

void BuildPanel::remember(const std::string& name, const std::string& value)
{
   if (game_())
   {
      settings_.set(key_of(name), value);
      refresh();
   }
}

// -- building ---------------------------------------------------------------------------------------------------------

void BuildPanel::build()
{
   std::string chosen = build_choice();
   std::vector<BuildTarget> targets = kept(BuildTarget::all(), [&](const BuildTarget& target)
   {
      return chosen == kAllTargets || target.id == chosen;
   });
   start(kBuild, targets, builds_debug(), false);
}

void BuildPanel::build_and_debug()
{
   start(kBuildAndDebug, {*BuildTarget::find(debug_choice())}, true, true);
}

void BuildPanel::start(const std::string& action, const std::vector<BuildTarget>& targets, bool is_debug, bool runs)
{
   std::optional<std::filesystem::path> game = game_();

   if (!game)
   {
      tell(action, "Open a game first.");
      return;
   }

   if (is_busy() && !is_game_)
   {
      return;
   }

   // The new build replaces the running game's files.
   stop_build();
   std::vector<Plan> wanted;

   try
   {
      save_all_();
   }
   catch (const StudioError& e)
   {
      tell(action, message("A page could not be saved, so nothing was built: ", e.what()));
      return;
   }

   bool is_planned = attempt(action, [&]
   {
      try
      {
         engine_ = engine_folder::find(*game, shipped_engine_);
      }
      catch (const DocumentError&)
      {
         // The plans tell that it is missing.
         engine_.clear();
      }

      wanted = mapped(targets, [&](const BuildTarget& target) { return Plan::of(*game, target, is_debug, engine_); });
   });

   if (!is_planned)
   {
      return;
   }

   show_log(true);
   add(message("==== ", action, ": ", wanted.front().name, " for ",
               names_joined(wanted, [](const Plan& plan) { return plan.target.title; })));

   if (std::ranges::all_of(wanted, [](const Plan& plan) { return !plan.problems.empty(); }))
   {
      std::string missing;

      for (const Plan& plan : wanted)
      {
         report_missing(plan);

         for (const std::string& problem : plan.problems)
         {
            missing += message("\n", plan.target.title, ": ", problem);
         }
      }

      state_ = "Not built: something is missing";
      refresh();
      tell(action, "This computer is missing what the build needs:\n" + missing);
      return;
   }

   starts_game_ = runs;
   failed_.clear();
   plans_.assign(wanted.begin(), wanted.end());
   next_plan();
}

void BuildPanel::report_missing(const Plan& missing)
{
   for (const std::string& problem : missing.problems)
   {
      add(message(kErrorMark, " ", missing.target.title, ": missing ", problem));
   }
}

void BuildPanel::next_plan()
{
   while (!plans_.empty())
   {
      plan_ = std::move(plans_.front());
      plans_.pop_front();

      if (plan_->problems.empty())
      {
         steps_.assign(plan_->steps.begin(), plan_->steps.end());
         next_step();
         return;
      }

      report_missing(*plan_);
      failed_.push_back(plan_->target.title);
   }

   finish();
}

void BuildPanel::next_step()
{
   if (!steps_.empty())
   {
      BuildStep next = std::move(steps_.front());
      steps_.pop_front();
      run(next, false);
      return;
   }

   add(message("built ", plan_->name, " for ", plan_->target.title, ": ",
               plan_->output().value_or(plan_->folder).string()));

   if (starts_game_)
   {
      start_game();
   }
   else
   {
      next_plan();
   }
}

void BuildPanel::start_game()
{
   const BuildTarget& target = plan_->target;
   std::string chosen = settings_.text(kEmulators + target.id);
   std::optional<Command> starter = chosen.empty() ? build_tools::starter(target, engine_)
                                                   : build_tools::command_of(chosen);

   if (starter && plan_->output())
   {
      run(plan_->start(*starter), true);
      return;
   }

   std::string problem = !starter ? build_tools::emulator_advice(target)
                                  : message("the build made no ", Plan::kProgramPrefix, plan_->name,
                                            target.endings.front(), " to start");
   std::string hint = target.run_kind == RunKind::Native ? ""
                    : message("\n\nThe menu beside Build and Debug has an entry for the ", target.title, " emulator.");
   add(message(kErrorMark, " ", problem));
   failed_.push_back(target.title);
   tell(kBuildAndDebug, message("Built, but not started: ", problem, ".", hint));
   next_plan();
}

void BuildPanel::run(const BuildStep& wanted, bool is_game)
{
   add("== " + wanted.title);
   add("$ " + command_text::join(wanted.command));
   state_ = wanted.title + kPoints;
   step_ = wanted.title;
   is_game_ = is_game;

   try
   {
      program_ = std::make_unique<RunningProgram>(
         ProgramStart{.command = wanted.command, .folder = wanted.folder, .environment = wanted.environment});
      look_later();
      refresh();
   }
   catch (const DocumentError& e)
   {
      fail(e.what());
   }
}

void BuildPanel::look_later()
{
   looking_.set(later(kLookSeconds, [this] { look(); }));
}

void BuildPanel::look()
{
   if (program_ == nullptr)
   {
      return;
   }

   std::optional<int> code = program_->exit_code();
   bool has_news = add_printed();

   if (!code)
   {
      look_later();

      if (has_news)
      {
         refresh();
      }

      return;
   }

   end_program();

   if (is_game_)
   {
      add(message("the game ended (exit status ", *code, ")"));
      next_plan();
   }
   else if (*code == 0)
   {
      next_step();
   }
   else
   {
      fail(message("exit status ", *code));
   }
}

void BuildPanel::end_program()
{
   program_.reset();

   // This may run inside the work that looks; it is over then and only its successor is dropped.
   looking_.clear();
}

void BuildPanel::fail(const std::string& why)
{
   add(message(kErrorMark, " ", lowered(step_), " failed (", why, ")"));
   failed_.push_back(plan_->target.title);
   next_plan();
}

void BuildPanel::finish()
{
   plan_.reset();
   state_ = failed_.empty() ? "Done" : "Failed: " + join(failed_, ", ");
   add("==== " + state_);
   refresh();
   say(message(kBuild, ": ", failed_.empty() ? "done" : state_));
}

void BuildPanel::stop_build()
{
   if (program_ == nullptr)
   {
      return;
   }

   program_->stop();
   add_printed();
   end_program();
   add(is_game_ ? "stopped the game" : "stopped the build");

   if (!is_game_)
   {
      failed_.push_back(plan_->target.title);
   }

   plans_.clear();
   steps_.clear();
   finish();
}

// -- the log ----------------------------------------------------------------------------------------------------------

void BuildPanel::show_log(bool is_on)
{
   is_shown_ = is_on;
   refresh();
}

void BuildPanel::add(const std::string& line)
{
   lines_.push_back(line);
   lines_added_++;

   if (lines_.size() > kLinesKept)
   {
      lines_.pop_front();
   }
}

bool BuildPanel::add_printed()
{
   std::vector<PrintedLine> printed = program_->new_lines();

   for (const PrintedLine& line : printed)
   {
      add(line.text);
   }

   return !printed.empty();
}

} // namespace jasper
