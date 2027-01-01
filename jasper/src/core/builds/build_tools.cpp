/// @file
/// See build_tools.h.
#include "builds/build_tools.h"

#include <algorithm>
#include <cstdlib>
#include <thread>

#include "battles/bench/toolchain.h"
#include "builds/command_text.h"
#include "collections.h"
#include "programs/programs.h"
#include "text.h"

namespace jasper::builds
{

namespace
{

using std::filesystem::path;
using Paths = std::vector<path>;

/// @name Variables of the environment
///@{
constexpr const char* kJobs = "CMAKE_BUILD_PARALLEL_LEVEL";   ///< How many files CMake compiles at once.
constexpr const char* kDevkitpro = "DEVKITPRO";
constexpr const char* kKosScript = "KOS_ENVIRON";
constexpr const char* kGbaEmulator = "CAPSULE_GBA_EMULATOR";
constexpr const char* kDreamcastEmulator = "CAPSULE_DC_EMULATOR";
constexpr const char* kNocashPlace = "CAPSULE_NOCASH_GBA";
///@}

/// @name Places
///@{
constexpr const char* kDevkitproFolder = "/opt/devkitpro";
constexpr const char* kKosFile = "/opt/toolchains/dc/kos/environ.sh";
///@}

constexpr const char* kNocash = "NO$GBA.EXE";
constexpr const char* kWine = "wine";
constexpr const char* kFlatpak = "flatpak";
constexpr const char* kWindowsEnding = ".exe";

const std::vector<std::string>& nocash_folders()
{
   static const std::vector<std::string> kFolders = {"no$gba", "nocash", "NO$GBA"};
   return kFolders;
}

/// Where mGBA is when it is not on the search path: the places systems install it to.
const Paths& mgba_places()
{
   static const Paths kPlaces = {"/boot/system/apps/mGBA", "/boot/home/config/apps/mGBA",
                                 "/Applications/mGBA.app/Contents/MacOS/mGBA"};
   return kPlaces;
}

/// Where a copy of its sources beside the engine builds it.
const Paths& mgba_builds()
{
   static const Paths kBuilds = {"mgba/build/qt/mgba-qt", "mgba/build/mgba-qt", "mgba/build/qt/mGBA.exe",
                                 "mgba/build/mGBA.exe"};
   return kBuilds;
}

std::optional<std::string> variable(const char* name)
{
   const char* value = std::getenv(name);
   return value != nullptr && *value != '\0' ? std::optional<std::string>(value) : std::nullopt;
}

path home()
{
   return variable("HOME").value_or("/");
}

bool has_program(const path& file)
{
   return is_regular_file(file) || is_regular_file(path(file.string() + kWindowsEnding));
}

/// Paths in the folder the engine and the toolkit are side by side in.
Paths in_workspace(const path& engine, const Paths& files)
{
   path workspace = engine.parent_path().parent_path();
   return engine.empty() ? Paths() : mapped(files, [&](const path& file) { return workspace / file; });
}

/// The first of some files that is there.
std::optional<path> first_file(const Paths& files)
{
   auto found = std::ranges::find_if(files, [](const path& file) { return is_regular_file(file); });
   return found != files.end() ? std::optional(*found) : std::nullopt;
}

/// The first of some programs that is on the search path.
std::optional<Command> on_path(const std::vector<std::string>& names)
{
   for (const std::string& name : names)
   {
      if (std::optional<std::string> program = programs::find(name))
      {
         return Command{*program};
      }
   }

   return std::nullopt;
}

std::optional<Command> flatpak(const std::string& app)
{
   bool is_installed = programs::find(kFlatpak) && std::ranges::any_of(
      Paths{"/var/lib/flatpak/app", home() / ".local/share/flatpak/app"},
      [&](const path& folder) { return is_directory(folder / app); });
   return is_installed ? std::optional(Command{kFlatpak, "run", app}) : std::nullopt;
}

std::optional<Command> nocash(const path& engine)
{
   Paths places;

   for (const std::optional<std::string>& one : {variable(kNocashPlace), programs::find(kNocash)})
   {
      if (one)
      {
         places.emplace_back(*one);
      }
   }

   append(places, in_workspace(engine, mapped(nocash_folders(),
                                              [](const std::string& folder) { return path(folder) / kNocash; })));
   append(places, mapped(nocash_folders(), [](const std::string& folder)
   {
      return home() / ".wine/drive_c" / folder / kNocash;
   }));
   std::optional<path> found = first_file(places);
   std::optional<std::string> wine = programs::find(kWine);
   return found && wine ? std::optional(Command{*wine, found->string()}) : std::nullopt;
}

std::optional<Command> gba_emulator(const path& engine)
{
   if (std::optional<std::string> given = variable(kGbaEmulator))
   {
      return command_text::split(*given);
   }

   for (const std::optional<Command>& one : {on_path({"mgba-qt", "mgba", "mGBA"}), flatpak("io.mgba.mGBA")})
   {
      if (one)
      {
         return one;
      }
   }

   Paths places = mgba_places();
   append(places, in_workspace(engine, mgba_builds()));
   std::optional<path> known = first_file(places);
   return known ? std::optional(Command{known->string()}) : nocash(engine);
}

std::optional<Command> dreamcast_emulator()
{
   if (std::optional<std::string> given = variable(kDreamcastEmulator))
   {
      return command_text::split(*given);
   }

   std::optional<Command> known = on_path({"flycast", "redream", "lxdream"});
   return known ? known : flatpak("org.flycast.Flycast");
}

path devkitpro()
{
   return variable(kDevkitpro).value_or(kDevkitproFolder);
}

std::vector<std::string> missing_for_gba()
{
   std::vector<std::string> found;
   path kit = devkitpro();
   path arm = variable("DEVKITARM").value_or((kit / "devkitARM").string());
   path library = variable("LIBGBA").value_or((kit / "libgba").string());
   path tools = kit / "tools/bin";

   if (!has_program(arm / "bin/arm-none-eabi-g++"))
   {
      found.push_back(message("devkitARM (looked in ", arm.string(), "; set ", kDevkitpro, ")"));
   }

   if (!is_regular_file(library / "lib/libgba.a"))
   {
      found.push_back(message("libgba (looked in ", library.string(), "; set LIBGBA)"));
   }

   if (!has_program(tools / "gbafix"))
   {
      found.push_back(message("gbafix (looked in ", tools.string(), ")"));
   }

   return found;
}

} // namespace

namespace build_tools
{

std::map<std::string, std::string> environment()
{
   std::map<std::string, std::string> found;

   if (std::getenv(kJobs) == nullptr)
   {
      found[kJobs] = std::to_string(std::max(std::thread::hardware_concurrency(), 1u));
   }

   return found;
}

std::vector<std::string> missing(const BuildTarget& target)
{
   std::vector<std::string> found;

   if (std::optional<std::string> cmake = battle_edits::toolchain::missing_cmake())
   {
      found.push_back(*cmake);
   }

   if (target.run_kind == RunKind::Native)
   {
      if (std::optional<std::string> compiler = battle_edits::toolchain::missing_compiler())
      {
         found.push_back(*compiler);
      }
   }
   else if (target.run_kind == RunKind::Gba)
   {
      append(found, missing_for_gba());
   }
   else if (std::string script = variable(kKosScript).value_or(kKosFile); !std::filesystem::is_regular_file(script))
   {
      found.push_back(message("KallistiOS (no ", script, "; set ", kKosScript, ")"));
   }

   return found;
}

std::optional<Command> starter(const BuildTarget& target, const path& engine)
{
   return target.run_kind == RunKind::Gba ? gba_emulator(engine)
        : target.run_kind == RunKind::Dreamcast ? dreamcast_emulator()
        : Command();
}

std::string emulator_advice(const BuildTarget& target)
{
   bool is_gba = target.run_kind == RunKind::Gba;
   return message("no ", is_gba ? "GBA" : "Dreamcast", " emulator found: install ",
                  is_gba ? "mGBA (or No$GBA)" : "Flycast", ", or set ",
                  is_gba ? kGbaEmulator : kDreamcastEmulator, " to the emulator's command");
}

Command command_of(const path& program)
{
   bool needs_wine = lowered(program.extension().string()) == kWindowsEnding;
   return needs_wine ? Command{kWine, program.string()} : Command{program.string()};
}

} // namespace build_tools

} // namespace jasper::builds
