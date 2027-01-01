/// @file
/// See toolchain.h.
#include "battles/bench/toolchain.h"

#include <algorithm>
#include <cstdlib>
#include <regex>

#include "programs/programs.h"
#include "text.h"

namespace jasper::battle_edits::toolchain
{

namespace
{

constexpr const char* kCompilerVariable = "CXX";
constexpr std::pair<int, int> kNeeded = {3, 24};    ///< The oldest CMake the engine builds with.
constexpr std::chrono::seconds kPatience{20};

const std::vector<std::string>& compilers()
{
   static const std::vector<std::string> kCompilers = {"c++", "g++", "clang++", "cl"};
   return kCompilers;
}

} // namespace

std::optional<std::string> missing_cmake()
{
   static const std::regex kVersion("([0-9]+)\\.([0-9]+)");
   constexpr size_t kMinor = 2;
   std::string needed = message("CMake ", kNeeded.first, ".", kNeeded.second, " or newer");
   std::optional<std::string> program = programs::find(kCmake);

   if (!program)
   {
      return message(needed, " (", kCmake, " on PATH)");
   }

   std::string output;

   try
   {
      output = programs::run({.command = {*program, "--version"}}, kPatience).output;
   }
   catch (const DocumentError&)
   {
      // A program that doesn't answer has no version, which is told below.
   }

   std::smatch found;

   if (!std::regex_search(output, found, kVersion))
   {
      return needed + " (found unknown)";
   }

   bool is_enough = std::pair(std::stoi(found[1]), std::stoi(found[kMinor])) >= kNeeded;
   return is_enough ? std::nullopt : std::optional(message(needed, " (found ", found.str(), ")"));
}

std::optional<std::string> missing_compiler()
{
   std::vector<std::string> names = compilers();

   if (const char* named = std::getenv(kCompilerVariable); named != nullptr && *named != '\0')
   {
      names.insert(names.begin(), split(named, ' ').front());
   }

   bool is_found = std::ranges::any_of(names, [](const std::string& name)
   {
      return !name.empty() && programs::find(name).has_value();
   });
   return is_found ? std::nullopt
                   : std::optional(message("a C++20 compiler (", join(compilers(), ", "), " on PATH, or ",
                                           kCompilerVariable, ")"));
}

std::vector<std::string> missing()
{
   std::vector<std::string> found;

   for (const std::optional<std::string>& one : {missing_cmake(), missing_compiler()})
   {
      if (one)
      {
         found.push_back(*one);
      }
   }

   return found;
}

std::string advice(const std::vector<std::string>& missing)
{
   return message("The bench is a compiled engine program: building it needs ", join(missing, "; "),
                  ". Install them and run again; scenarios can be edited, validated and saved meanwhile.");
}

} // namespace jasper::battle_edits::toolchain
