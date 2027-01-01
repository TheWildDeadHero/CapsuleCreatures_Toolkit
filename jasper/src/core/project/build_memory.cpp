/// @file
/// See build_memory.h.
#include "project/build_memory.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <map>

#include "files.h"
#include "json/value.h"
#include "project/build_settings.h"
#include "project/elf_symbols.h"
#include "scripts/script_characters.h"
#include "text.h"

namespace jasper::build_memory
{

namespace
{

constexpr const char* kCacheFile = "CMakeCache.txt";

/// A game's folder of build folders.
constexpr const char* kGameBuilds = "build";

/// @name Cache entries that tell a GBA build
///@{
constexpr const char* kGbaFix = "CAPSULE_GBAFIX";
constexpr const char* kToolchain = "CMAKE_TOOLCHAIN_FILE";
///@}

/// The engine's stack reserve when its CMakeLists.txt does not tell.
constexpr int64_t kDefaultReserve = 2048;

/// The files of the engine that hold its reserve and its memory regions.
constexpr const char* kEngineLists = "CMakeLists.txt";
constexpr const char* kReportScript = "cmake/gba_memory_report.cmake";

/// Folders below a build folder that are searched for programs.
constexpr int kProgramDepth = 3;

constexpr int64_t kPercent = 100;

/// @name The linker's marks: the ends of what uses EWRAM and IWRAM, and where the stack starts
///@{
constexpr const char* kEwramEnd = "__sbss_end__";
constexpr const char* kIwramEnd = "__iheap_start";
constexpr const char* kStackStart = "__sp_usr";
///@}

/// Where memory regions start and how large they are.
using Regions = std::map<std::string, int64_t>;

const Regions kDefaultRegions = {
   {"ewram_start", 0x02000000}, {"ewram_bytes", 0x40000}, {"iwram_start", 0x03000000}, {"iwram_bytes", 0x8000},
};

/// An entry of the cache: NAME:TYPE=VALUE.
struct CacheEntry
{
   std::string name;
   std::string type;
   std::string value;

   static std::optional<CacheEntry> parse(const std::string& line)
   {
      size_t colon = line.find(':');
      size_t equals = line.find('=', colon == std::string::npos ? 0 : colon);

      if (colon == std::string::npos || equals == std::string::npos)
      {
         return std::nullopt;
      }

      CacheEntry entry = {line.substr(0, colon), line.substr(colon + 1, equals - colon - 1), line.substr(equals + 1)};

      // Comments start with "//" or "#".
      bool is_name = !entry.name.empty() && !script_characters::is_digit(entry.name.front()) &&
                     std::ranges::all_of(entry.name, [](char c)
      {
         return script_characters::is_word_part(c) || c == '-' || c == '.';
      });
      bool is_type =
         !entry.type.empty() && std::ranges::all_of(entry.type, [](char c) { return c >= 'A' && c <= 'Z'; });
      return is_name && is_type ? std::optional(entry) : std::nullopt;
   }

   std::string line() const
   {
      return message(name, ":", type, "=", value);
   }
};

using Cache = std::map<std::string, std::string>;

std::filesystem::path cache_file(const std::filesystem::path& build)
{
   std::filesystem::path file = build / kCacheFile;
   std::error_code ignored;

   if (!std::filesystem::is_regular_file(file, ignored))
   {
      throw MemoryError(message(build.string(), ": no ", kCacheFile,
                                " (configure the build folder with CMake first)"));
   }

   return file;
}

Cache read_cache(const std::filesystem::path& build)
{
   Cache cache;

   for (const std::string& line : lines_of(read_text_file(cache_file(build))))
   {
      if (std::optional<CacheEntry> entry = CacheEntry::parse(line))
      {
         cache[entry->name] = entry->value;
      }
   }

   return cache;
}

/// Changes one entry, or adds it with a type.
void set_entry(const std::filesystem::path& build, const CacheEntry& wanted)
{
   std::filesystem::path file = cache_file(build);
   std::vector<std::string> lines = lines_of(read_text_file(file));
   bool is_set = false;

   for (std::string& line : lines)
   {
      std::optional<CacheEntry> entry = CacheEntry::parse(line);

      if (!is_set && entry && entry->name == wanted.name)
      {
         line = CacheEntry{entry->name, entry->type, wanted.value}.line();
         is_set = true;
      }
   }

   if (!is_set)
   {
      lines.push_back(wanted.line());
   }

   write_text_file(file, join(lines, "\n") + "\n");
}

std::string value_or(const Cache& cache, const std::string& name, const std::string& missing)
{
   auto found = cache.find(name);
   return found != cache.end() ? found->second : missing;
}

std::string with_case(std::string text, int (*change)(int))
{
   std::ranges::transform(text, text.begin(), [change](char c)
   {
      return static_cast<char>(change(static_cast<unsigned char>(c)));
   });
   return text;
}

bool is_gba(const Cache& cache)
{
   std::string toolchain = with_case(value_or(cache, kToolchain, ""), std::tolower);
   return cache.contains(kGbaFix) ||
          std::filesystem::path(toolchain).filename().string().find("gba") != std::string::npos ||
          toolchain.find("devkitarm") != std::string::npos;
}

/// Reads "set(NAME value)" lines of a CMake file of the engine; none when it cannot be read.
Cache cmake_values(const std::filesystem::path& file)
{
   constexpr std::string_view kSet = "set(";
   Cache values;
   std::string text;

   try
   {
      text = read_text_file(file);
   }
   catch (const FileError&)
   {
      return values;
   }

   for (size_t at = text.find(kSet); at != std::string::npos; at = text.find(kSet, at + 1))
   {
      std::string_view rest = std::string_view(text).substr(at + kSet.size());
      size_t name_end = rest.find_first_of(" \t\r\n)");

      if (name_end == std::string_view::npos || rest[name_end] == ')')
      {
         continue;
      }

      std::string name(rest.substr(0, name_end));
      size_t start = rest.find_first_not_of(" \t\r\n", name_end);
      size_t end = std::min(rest.find_first_of(" \t\r\n)", start), rest.size());

      if (start != std::string_view::npos && !values.contains(name))
      {
         values[name] = std::string(rest.substr(start, end - start));
      }
   }

   return values;
}

int64_t engine_reserve(const std::filesystem::path& engine)
{
   std::string given = engine.empty() ? "" : value_or(cmake_values(engine / kEngineLists), kReserve, "");
   return written_number(given).value_or(kDefaultReserve);
}

Regions regions(const std::filesystem::path& engine)
{
   Regions found = kDefaultRegions;

   if (!engine.empty())
   {
      for (const auto& [name, value] : cmake_values(engine / kReportScript))
      {
         std::optional<int64_t> number = written_number(value);

         if (number && found.contains(name))
         {
            found[name] = *number;
         }
      }
   }

   return found;
}

/// Reads the pieces of a line one after the other.
class LineReader
{
public:
   explicit LineReader(std::string_view rest) : rest_(rest)
   {
   }

   LineReader& skip(std::string_view expected)
   {
      is_good_ = is_good_ && rest_.starts_with(expected);
      rest_.remove_prefix(is_good_ ? expected.size() : 0);
      return *this;
   }

   LineReader& number(int64_t& value, bool may_be_negative = false)
   {
      size_t start = may_be_negative && rest_.starts_with('-') ? 1 : 0;
      size_t end = std::min(rest_.find_first_not_of("0123456789", start), rest_.size());
      std::optional<int64_t> read = end > start ? whole_number(rest_.substr(0, end), kDecimal) : std::nullopt;
      is_good_ = is_good_ && read.has_value();
      value = read.value_or(0);
      rest_.remove_prefix(is_good_ ? end : 0);
      return *this;
   }

   LineReader& until(char mark, std::string& text)
   {
      size_t end = rest_.find(mark);
      is_good_ = is_good_ && end != std::string_view::npos;
      text = is_good_ ? rest_.substr(0, end) : "";
      rest_.remove_prefix(is_good_ ? end : 0);
      return *this;
   }

   bool is_good() const
   {
      return is_good_;
   }

private:
   static constexpr int kDecimal = 10;

   std::string_view rest_;
   bool is_good_ = true;
};

/// The report in a line of the engine's build output, or nothing.
std::optional<Report> report_in(const std::string& line)
{
   constexpr std::string_view kStart = "GBA memory (";
   constexpr bool kSigned = true;

   for (size_t at = line.find(kStart); at != std::string::npos; at = line.find(kStart, at + 1))
   {
      Report report{};
      int64_t free = 0;
      LineReader reader(std::string_view(line).substr(at + kStart.size()));
      reader.until(')', report.name).skip("): EWRAM ").number(report.ewram_used, kSigned).skip(" of ")
         .number(report.ewram_bytes).skip(" B (").number(free, kSigned).skip(" B free); IWRAM code + data ")
         .number(report.iwram_used, kSigned).skip(" of ").number(report.iwram_bytes).skip(" B, stack ")
         .number(report.stack, kSigned).skip(" B (reserve ").number(report.reserve).skip(" B)");

      if (reader.is_good())
      {
         return report;
      }
   }

   return std::nullopt;
}

/// The message of a link that failed for its memory, or nothing.
std::optional<std::string> failure_in(const std::string& line)
{
   constexpr std::string_view kStart = "GBA memory: ";

   for (size_t at = line.find(kStart); at != std::string::npos; at = line.find(kStart, at + 1))
   {
      std::string_view rest = std::string_view(line).substr(at);
      std::string_view what = rest.substr(kStart.size());

      if (what.starts_with("EWRAM ") || what.starts_with("IWRAM "))
      {
         rest = rest.substr(0, rest.find('"'));
         return std::string(rest.substr(0, rest.find_last_not_of(".; ") + 1));
      }
   }

   return std::nullopt;
}

/// The linked programs in a folder and those below it.
void find_programs(const std::filesystem::path& folder, int depth, std::vector<std::filesystem::path>& found)
{
   std::error_code problem;

   for (const auto& entry : std::filesystem::directory_iterator(folder, problem))
   {
      std::error_code ignored;

      if (entry.is_directory(ignored) && depth > 0)
      {
         find_programs(entry.path(), depth - 1, found);
      }
      else if (entry.path().extension() == ".elf" && entry.is_regular_file(ignored) &&
               elf_symbols::is_arm_program(entry.path()))
      {
         found.push_back(entry.path());
      }
   }
}

Report report_of(const std::filesystem::path& program, int64_t reserve, const Regions& regions)
{
   std::map<std::string, uint32_t> symbols = elf_symbols::read(program);
   std::string name = program.stem().string();
   std::vector<std::string> missing;

   for (const char* mark : {kEwramEnd, kIwramEnd, kStackStart})
   {
      if (!symbols.contains(mark))
      {
         missing.push_back(mark);
      }
   }

   if (!missing.empty())
   {
      throw MemoryError(message(name, " has no ", join(missing, ", "), " (not a GBA program linked by the engine)"));
   }

   int64_t iwram_end = symbols.at(kIwramEnd);
   return {name, symbols.at(kEwramEnd) - regions.at("ewram_start"), regions.at("ewram_bytes"),
           iwram_end - regions.at("iwram_start"), regions.at("iwram_bytes"), symbols.at(kStackStart) - iwram_end,
           reserve};
}

} // namespace

// -- reports ----------------------------------------------------------------------------------------------------------

int64_t Report::ewram_free() const
{
   return ewram_bytes - ewram_used;
}

bool Report::fits() const
{
   return ewram_free() >= 0 && stack >= reserve;
}

std::vector<std::string> Report::problems() const
{
   std::vector<std::string> found;

   if (ewram_free() < 0)
   {
      found.push_back(message("EWRAM is ", -ewram_free(), " B over its ", ewram_bytes,
                              " B: move screen state into the screen arena (capsule/screen/arena.h)"));
   }

   if (stack < reserve)
   {
      found.push_back(message("IWRAM leaves ", stack, " B of stack, less than the ", reserve,
                              " B reserve: move statics to CAPSULE_EWRAM_BSS"));
   }

   return found;
}

Reports read_log(const std::string& text)
{
   Reports found;

   for (const std::string& line : lines_of(text))
   {
      if (std::optional<Report> report = report_in(line))
      {
         found.programs.push_back(*report);
      }
      else if (std::optional<std::string> failure = failure_in(line); failure && !contains(found.notes, *failure))
      {
         found.notes.push_back(*failure);
      }
   }

   return found;
}

Reports read_programs(const std::filesystem::path& build, const std::filesystem::path& engine)
{
   int64_t reserve = settings(build, engine).reserve;
   Regions memory = regions(engine);
   std::vector<std::filesystem::path> programs;
   find_programs(build, kProgramDepth, programs);
   std::ranges::sort(programs);
   std::ranges::stable_sort(programs, std::greater(), [](const std::filesystem::path& program)
   {
      std::error_code ignored;
      return std::filesystem::last_write_time(program, ignored);
   });
   Reports found;

   for (const std::filesystem::path& program : programs)
   {
      try
      {
         found.programs.push_back(report_of(program, reserve, memory));
      }
      catch (const StudioError& e)
      {
         found.notes.push_back(e.what());
      }
   }

   return found;
}

std::string arena_share(const Report& report, int64_t arena)
{
   if (arena > report.ewram_used)
   {
      return message("the screen arena (", arena, " B) is more than the ", report.ewram_used,
                     " B of EWRAM it uses: this program links no arena (it opens no screens) or a smaller one");
   }

   int64_t share = arena * kPercent / report.ewram_used;
   return message("the screen arena (", arena, " B) is ", share, "% of the ", report.ewram_used, " B of EWRAM it uses");
}

// -- settings ---------------------------------------------------------------------------------------------------------

std::vector<std::filesystem::path> build_folders(const std::filesystem::path& start)
{
   std::vector<std::filesystem::path> found;
   std::error_code ignored;

   auto is_configured = [&](const std::filesystem::path& folder)
   {
      return std::filesystem::is_regular_file(folder / kCacheFile, ignored);
   };

   if (is_configured(start))
   {
      found.push_back(start);
   }

   for (const std::filesystem::path& folder : {start, start / kGameBuilds})
   {
      for (const auto& entry : std::filesystem::directory_iterator(folder, ignored))
      {
         if (is_configured(entry.path()))
         {
            found.push_back(entry.path());
         }
      }
   }

   auto order = [](const std::filesystem::path& folder)
   {
      bool is_for_gba = false;

      try
      {
         is_for_gba = is_gba(read_cache(folder));
      }
      catch (const StudioError&)
      {
         // One that cannot be read comes after the others.
      }

      return std::pair(!is_for_gba, folder.filename().string());
   };

   std::ranges::sort(found);
   std::ranges::stable_sort(found, {}, order);
   return found;
}

Settings settings(const std::filesystem::path& build, const std::filesystem::path& engine)
{
   constexpr std::array<std::string_view, 5> kYes = {"1", "ON", "YES", "TRUE", "Y"};

   Cache cache = read_cache(build);
   std::string checks = with_case(value_or(cache, kChecks, "ON"), std::toupper);
   std::optional<int64_t> reserve = written_number(value_or(cache, kReserve, ""));
   return {std::ranges::find(kYes, checks) != kYes.end(), reserve ? *reserve : engine_reserve(engine),
           written_number(value_or(cache, kArena, "")), is_gba(cache)};
}

void set_checks(const std::filesystem::path& build, bool is_on)
{
   set_entry(build, {kChecks, "BOOL", is_on ? "ON" : "OFF"});
}

void set_reserve(const std::filesystem::path& build, int64_t bytes)
{
   if (bytes < 0 || bytes > kMostReserve)
   {
      throw MemoryError(message(kReserve, ": 0-", kMostReserve, " bytes"));
   }

   set_entry(build, {kReserve, "STRING", std::to_string(bytes)});
}

void set_arena(const std::filesystem::path& build, std::optional<int64_t> bytes)
{
   if (bytes)
   {
      build_settings::find(build_settings::kArenaBytes)->parse(*bytes);
   }

   set_entry(build, {kArena, "STRING", bytes ? std::to_string(*bytes) : ""});
}

} // namespace jasper::build_memory
