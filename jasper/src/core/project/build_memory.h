/// @file
/// The memory a game's GBA programs use, and the settings of a build folder that decide what its link accepts. They
/// live in the folder's CMakeCache.txt, as cmake-gui writes them; the next build reads them.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "errors.h"

namespace jasper::build_memory
{

/// A build folder, or a program in it, that cannot be used.
class MemoryError : public StudioError
{
public:
   using StudioError::StudioError;
};

/// @name The names of the settings in the cache
///@{
inline constexpr const char* kChecks = "CAPSULE_GBA_MEMORY_CHECKS";
inline constexpr const char* kReserve = "CAPSULE_GBA_STACK_RESERVE";
inline constexpr const char* kArena = "CAPSULE_SCREEN_ARENA_BYTES";
///@}

/// The largest stack reserve: all of IWRAM.
inline constexpr int64_t kMostReserve = 32768;

/// A build folder's settings.
struct Settings
{
   bool has_checks;                 ///< Whether a link fails when the program does not fit.
   int64_t reserve;                 ///< Bytes of IWRAM kept free for the stack.
   std::optional<int64_t> arena;    ///< The screen arena of every game of the folder, or nothing: each game's own.
   bool is_gba;                     ///< Whether the folder is for GBA builds.
};

/// One program's memory use, in bytes.
struct Report
{
   std::string name;
   int64_t ewram_used;
   int64_t ewram_bytes;
   int64_t iwram_used;    ///< Code and data.
   int64_t iwram_bytes;
   int64_t stack;         ///< What is left for the stack.
   int64_t reserve;       ///< What must be left for it.

   /// What is left; negative when it is over.
   int64_t ewram_free() const;
   bool fits() const;

   /// What does not fit, and what helps.
   std::vector<std::string> problems() const;
};

/// Programs, and messages about what went wrong beside them.
struct Reports
{
   std::vector<Report> programs;
   std::vector<std::string> notes;
};

/// The configured build folders in a folder, one level below it and in its build/ folder; those for the GBA first.
std::vector<std::filesystem::path> build_folders(const std::filesystem::path& start);

/// @name A build folder's settings
/// @param engine  the engine's folder, for its defaults (empty: unknown)
/// They throw MemoryError when the folder is not configured.
///@{
Settings settings(const std::filesystem::path& build, const std::filesystem::path& engine);
void set_checks(const std::filesystem::path& build, bool is_on);
void set_reserve(const std::filesystem::path& build, int64_t bytes);

/// @param bytes  nothing: each game's own setting counts again
void set_arena(const std::filesystem::path& build, std::optional<int64_t> bytes);
///@}

/// The report lines and the link failures in a build's output.
Reports read_log(const std::string& text);

/// The memory use of every linked GBA program in a build folder, the newest first.
Reports read_programs(const std::filesystem::path& build, const std::filesystem::path& engine);

/// How much of a program's EWRAM the screen arena takes.
std::string arena_share(const Report& report, int64_t arena);

} // namespace jasper::build_memory
