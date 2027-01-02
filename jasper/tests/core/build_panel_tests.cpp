/// @file
/// Builds a game with programs that only pretend to be CMake, a compiler and the game.
#include <unistd.h>

#include <algorithm>
#include <chrono>
#include <cstdlib>
#include <thread>

#include "builds/command_text.h"
#include "checks.h"
#include "errors.h"
#include "pages/studio.h"
#include "panels/silent_host.h"
#include "test_world.h"
#include "text.h"

using namespace jasper;

namespace
{

/// A variable of the environment that gets its old value back.
class Variable
{
public:
   Variable(const char* name, const std::string& value) : name_(name)
   {
      if (const char* now = std::getenv(name))
      {
         before_ = now;
      }

      setenv(name, value.c_str(), 1);
   }

   ~Variable()
   {
      before_ ? setenv(name_, before_->c_str(), 1) : unsetenv(name_);
   }

   Variable(const Variable&) = delete;
   Variable& operator=(const Variable&) = delete;

private:
   const char* name_;
   std::optional<std::string> before_;
};

/// A game and an engine beside each other; the programs are shell scripts.
struct Workshop
{
   static constexpr const char* kCmake = R"(#!/bin/sh
if [ "$1" = --version ]; then echo "cmake version 3.28.1"; exit 0; fi
if [ "$1" = --preset ]; then echo "configured $2"; exit 0; fi
echo "src/a.cpp:1: error: oops" >&2
[ -f BROKEN ] && exit 3
mkdir -p "$2"
printf '#!/bin/sh\necho playing; exit 4\n' > "$2/capsule_quest"
chmod +x "$2/capsule_quest"
)";

   tests::TestWorld files;
   SilentHost host;
   std::unique_ptr<Studio> studio;
   std::unique_ptr<Variable> path;

   Workshop()
   {
      files.write("engine/src/script/script_vm.json", "{}");
      files.write("quest/reference/project.json", R"({"schema": "capsule.project/1", "name": "quest"})");
      program("cmake", kCmake);
      program("c++", "#!/bin/sh\n");
      path = std::make_unique<Variable>("PATH", message(files.path("bin").string(), ":/usr/bin:/bin"));
      studio = std::make_unique<Studio>(&host);
      studio->open(files.path("quest/reference/project.json"));
   }

   void program(const std::string& name, const std::string& text) const
   {
      files.write("bin/" + name, text);
      std::filesystem::permissions(files.path("bin/" + name), std::filesystem::perms::owner_all);
   }

   BuildPanel& panel() const
   {
      return studio->build();
   }

   /// Lets the time pass until nothing runs any more.
   void finish()
   {
      constexpr int kLooks = 1000;
      constexpr std::chrono::milliseconds kPause(5);

      for (int i = 0; i < kLooks && panel().is_busy(); i++)
      {
         std::this_thread::sleep_for(kPause);
         host.run_waiting();
      }

      CHECK(!panel().is_busy());
   }

   bool has_line(const std::string& text) const
   {
      return std::ranges::any_of(panel().lines(), [&](const std::string& line)
      {
         return line.find(text) != std::string::npos;
      });
   }
};

} // namespace

TEST(build_runs_the_steps_and_shows_the_log)
{
   Workshop shop;
   CHECK(!shop.panel().is_shown());
   press(shop.panel().buttons(), "Start");
   CHECK(shop.panel().is_busy());
   CHECK(shop.panel().is_shown());
   CHECK(tests::throws<DocumentError>([&] { press(shop.panel().buttons(), "Start"); }));
   shop.finish();
   CHECK(shop.has_line("configured desktop-debug"));
   CHECK(shop.has_line("built quest for"));
   CHECK_EQUAL(shop.panel().lines().back(), "==== Done");
   CHECK_EQUAL(code_of(shop.panel().view(), "log").color("a\nx error: b\n").size(), size_t{1});
}

TEST(build_and_test_starts_the_game)
{
   Workshop shop;
   shop.panel().build_and_test();
   shop.finish();
   CHECK(shop.has_line("configured desktop-debug"));
   CHECK(shop.has_line("playing"));
   CHECK(shop.has_line("the game ended (exit status 4)"));
}

TEST(build_failure_and_missing_programs_are_told)
{
   Workshop shop;
   shop.files.write("engine/BROKEN", "");
   press(shop.panel().buttons(), "Start");
   shop.finish();
   CHECK(shop.has_line("failed (exit status 3)"));
   CHECK(shop.panel().lines().back().starts_with("==== Failed: "));

   shop.program("cmake", "#!/bin/sh\necho cmake version 3.10.0\n");
   press(shop.panel().buttons(), "Start");
   CHECK(shop.host.asked().back().find("CMake 3.24 or newer (found 3.10)") != std::string::npos);
}

TEST(build_choices_are_remembered)
{
   Workshop shop;
   auto entries = [&](const std::string& menu)
   {
      std::vector<MenuEntry> shown = shop.panel().menu().entries;
      return std::ranges::find(shown, menu, &MenuEntry::label)->entries;
   };
   auto choose = [&](const std::string& menu, const std::string& label)
   {
      std::vector<MenuEntry> offered = entries(menu);
      std::ranges::find(offered, label, &MenuEntry::label)->click();
   };
   auto takes_all = [&]
   {
      return entries("Target").back().label == "All targets";
   };

   // Only a release build is offered for all targets.
   CHECK(!takes_all());
   choose("Build type", "Release build");
   CHECK(takes_all());
   choose("Target", "All targets");
   CHECK(entries("Target").back().is_ticked);
   choose("Build type", "Build and test");
   CHECK(!takes_all());
   CHECK(entries("Target").front().is_ticked);
   choose("Build type", "Release build");

   press(shop.panel().buttons(), "Start");
   shop.finish();
   CHECK(shop.has_line("configured desktop-release"));
   CHECK(shop.has_line("error: Dreamcast: missing KallistiOS"));
   CHECK(shop.panel().lines().back().find("Dreamcast") != std::string::npos);
}

TEST(build_is_stopped)
{
   Workshop shop;
   shop.program("cmake", "#!/bin/sh\n[ \"$1\" = --version ] && echo version 3.30 || sleep 60\n");
   press(shop.panel().buttons(), "Start");
   CHECK(shop.panel().is_busy());
   press(shop.panel().buttons(), "stop build");
   CHECK(!shop.panel().is_busy());
   CHECK(shop.has_line("stopped the build"));
}

TEST(commands_are_split_and_joined)
{
   CHECK_EQUAL(command_text::join(command_text::split(R"(a 'b c' "d\"e" f\ g '')")), R"(a 'b c' 'd"e' 'f g' '')");
}
