/// @file
/// See build_memory_panel.h.
#include "project_panels/build_memory_panel.h"

#include "files.h"
#include "project/project_build.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The width of a field with a number of bytes, in characters.
constexpr float kBytesWidth = 18;
constexpr float kReserveWidth = 72;

/// The title of what goes wrong with a file.
constexpr const char* kLogTitle = "Build log";

} // namespace

void BuildMemoryPanel::read()
{
   settings_.reset();
   problem_.clear();
   reports_ = {};
   selected_ = 0;

   if (!folder().chosen())
   {
      return;
   }

   try
   {
      settings_ = build_memory::settings(*folder().chosen(), known_engine());
   }
   catch (const StudioError& e)
   {
      problem_ = e.what();
   }
}

Node BuildMemoryPanel::view()
{
   return nodes::column({folder_row(), link_settings(), report().with({.fills = true})}).with({.fills = true});
}

std::optional<int64_t> BuildMemoryPanel::game_arena() const
{
   try
   {
      return project_build::row(project(), build_settings::kArenaBytes).value;
   }
   catch (const DocumentError&)
   {
      return std::nullopt;
   }
}

Node BuildMemoryPanel::link_settings()
{
   const BuildSetting& arena = *build_settings::find(build_settings::kArenaBytes);
   std::optional<int64_t> of_game = game_arena();
   bool is_read = settings_.has_value();
   build_memory::Settings now = settings_.value_or(build_memory::Settings{true, 0, {}, true});
   std::vector<std::string> lines;

   if (of_game)
   {
      lines.push_back(message("This game's screen arena: ", *of_game,
                              " B (screen_arena_bytes, the Build settings tab)."));
   }

   if (now.arena)
   {
      lines.push_back(message("The folder's ", build_memory::kArena, " = ", *now.arena, " B overrides it."));
   }

   if (!now.is_gba)
   {
      lines.push_back("This folder does not configure a GBA build: the settings apply to GBA links only.");
   }

   return nodes::group("Link settings (CMake cache of the build folder; read at the next build)", nodes::column({
      nodes::check(message("Fail the link when the program does not fit (", build_memory::kChecks, ")"),
                   now.has_checks, [this](bool is_on)
      {
         set(build_memory::kChecks, is_on ? "ON" : "OFF",
             [is_on](const std::filesystem::path& build) { build_memory::set_checks(build, is_on); });
      }).with({.key = kChecks, .tip = "Off only to measure a program that does not fit; never for a ROM that runs",
               .enabled = is_read}),
      nodes::row({
         nodes::label(message("Stack reserve in bytes (", build_memory::kReserve, ")")),
         nodes::number("", now.reserve, 0, build_memory::kMostReserve, [this](int64_t bytes)
         {
            set(build_memory::kReserve, std::to_string(bytes),
                [bytes](const std::filesystem::path& build) { build_memory::set_reserve(build, bytes); });
         }).with({.key = kReserve, .enabled = is_read, .width = kReserveWidth}),
      }),
      nodes::row({
         nodes::check("Override every game's screen arena in this folder, in bytes", now.arena.has_value(),
                      [this, start = of_game.value_or(arena.standard)](bool is_on)
         {
            set(build_memory::kArena, is_on ? std::to_string(start) : "(default)",
                [is_on, start](const std::filesystem::path& build)
            {
               build_memory::set_arena(build, is_on ? std::optional(start) : std::nullopt);
            });
         }).with({.key = kHasArena, .enabled = is_read}),
         nodes::number("", now.arena.value_or(of_game.value_or(arena.standard)), arena.lowest, arena.highest,
                       [this](int64_t bytes)
         {
            set(build_memory::kArena, std::to_string(bytes),
                [bytes](const std::filesystem::path& build) { build_memory::set_arena(build, bytes); });
         }).with({.key = kArena, .enabled = now.arena.has_value(), .width = kBytesWidth}),
      }),
      nodes::label(join(lines, " "), TextStyle::Muted),
      !problem_.empty() ? std::optional(nodes::label(problem_, TextStyle::Error)) : std::nullopt,
   }));
}

Node BuildMemoryPanel::report()
{
   TableNode table;
   table.columns = {{"Program"}, {"EWRAM used"}, {"EWRAM free"}, {"IWRAM code + data"}, {"Stack"}, {"Reserve"},
                    {"Fits"}};
   table.selected = selected_;
   table.select = [this](int row)
   {
      selected_ = row;
      refresh();
   };

   for (const build_memory::Report& program : reports_.programs)
   {
      TextStyle verdict = program.fits() ? TextStyle::Normal : TextStyle::Error;
      table.rows.push_back({{program.name}, {message(program.ewram_used, " of ", program.ewram_bytes)},
                            {to_text(program.ewram_free())}, {message(program.iwram_used, " of ", program.iwram_bytes)},
                            {to_text(program.stack)}, {to_text(program.reserve)},
                            {program.fits() ? "yes" : "NO", verdict}});
   }

   std::vector<Node> items = {
      nodes::row({
         nodes::button("Read the folder's programs", [this] { read_programs(); })
            .with({.tip = "Each linked GBA program of the folder (no build needed)",
                   .enabled = folder().chosen().has_value()}),
         nodes::button("Open build log...", [this] { open_log(); })
            .with({.tip = "A saved build's output: its report lines and any link failure"}),
      }),
      Node{std::move(table)}.with({.key = kPrograms, .fills = true}),
   };

   if (selected_ >= 0 && static_cast<size_t>(selected_) < reports_.programs.size())
   {
      const build_memory::Report& program = reports_.programs[static_cast<size_t>(selected_)];
      std::optional<int64_t> arena = settings_ && settings_->arena ? settings_->arena : game_arena();

      for (const std::string& problem : program.problems())
      {
         items.push_back(nodes::label(problem, TextStyle::Error));
      }

      if (arena)
      {
         items.push_back(nodes::label(build_memory::arena_share(program, *arena)));
      }
   }

   for (const std::string& note : reports_.notes)
   {
      items.push_back(nodes::label(note, TextStyle::Warning));
   }

   return nodes::group("Memory report (as the engine prints it after each GBA link)",
                       nodes::column(std::move(items)).with({.fills = true}));
}

void BuildMemoryPanel::set(const std::string& name, const std::string& shown,
                           const std::function<void(const std::filesystem::path&)>& change)
{
   if (!folder().chosen())
   {
      return;
   }

   std::filesystem::path build = *folder().chosen();

   bool is_done = attempt(name, [&]
   {
      change(build);
      settings_ = build_memory::settings(build, known_engine());
   });

   if (is_done)
   {
      say(message(name, " = ", shown, " in ", build.filename().string(), " (read at the next build)"));
   }
}

void BuildMemoryPanel::read_programs()
{
   selected_ = 0;

   try
   {
      reports_ = build_memory::read_programs(*folder().chosen(), known_engine());

      for (std::string& note : reports_.notes)
      {
         note = "not read: " + note;
      }

      if (reports_.programs.empty() && reports_.notes.empty())
      {
         reports_.notes.push_back(message("no linked GBA program (*.elf) in ", folder().chosen()->string()));
      }
   }
   catch (const StudioError& e)
   {
      reports_ = {{}, {e.what()}};
   }

   refresh();
}

void BuildMemoryPanel::open_log()
{
   open_file({.title = kLogTitle, .extensions = {"log", "txt"}}, [this](const std::filesystem::path& file)
   {
      attempt(kLogTitle, [&]
      {
         reports_ = build_memory::read_log(read_text_file(file));
         selected_ = 0;

         for (std::string& failure : reports_.notes)
         {
            failure = "link failed: " + failure;
         }

         if (reports_.programs.empty() && reports_.notes.empty())
         {
            reports_.notes.push_back(message(file.filename().string(), " has no GBA memory report lines"));
         }
      });
   });
}

} // namespace jasper
