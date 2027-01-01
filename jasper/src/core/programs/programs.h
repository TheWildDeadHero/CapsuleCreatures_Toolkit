/// @file
/// Starts other programs: compilers, the engine's tools, a game's own programs.
#pragma once

#include <chrono>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "errors.h"

namespace jasper
{

/// What to start.
struct ProgramStart
{
   std::vector<std::string> command;                       ///< The program and its arguments.
   std::filesystem::path folder = {};                      ///< The folder it runs in (empty: this program's).
   std::map<std::string, std::string> environment = {};    ///< What is added to its environment.
   std::string input = {};                                 ///< What it reads from its standard input.
};

/// A line a program printed, without its end.
struct PrintedLine
{
   std::string text;
   bool is_error;   ///< Whether it was printed as an error.
};

/// A program that runs beside this one. Ask it now and then for what it printed: it has no thread of its own, and
/// nothing is read or written between the calls.
class RunningProgram
{
public:
   /// Starts a program; throws DocumentError when it does not start.
   explicit RunningProgram(const ProgramStart& start);
   RunningProgram(const RunningProgram&) = delete;
   RunningProgram& operator=(const RunningProgram&) = delete;

   /// Ends the program if it still runs.
   ~RunningProgram();

   /// What it returned, or nothing while it runs or may still print.
   std::optional<int> exit_code();

   /// The lines printed since the last call.
   std::vector<PrintedLine> new_lines();

   /// Waits until it prints or ends, but not longer than some time.
   void wait(std::chrono::milliseconds longest);

   /// Ends the program and those it started.
   void stop();

private:
   struct Process;

   std::unique_ptr<Process> process_;
};

/// A program that ran to its end.
struct ProgramRun
{
   int exit_code;        ///< 0 means it worked.
   std::string output;   ///< What it printed.
   std::string errors;   ///< What it printed as errors.
};

/// Thrown when a program took too long and was ended.
class ProgramTimeout : public DocumentError
{
public:
   using DocumentError::DocumentError;
};

namespace programs
{

/// Called now and then with the lines printed since; it ends the program by throwing.
using Look = std::function<void(const std::vector<PrintedLine>&)>;

/// Runs a program and waits for its end. Throws DocumentError when it does not start, ProgramTimeout when it takes
/// longer than the limit.
ProgramRun run(const ProgramStart& start, std::chrono::seconds limit, const Look& look = {});

/// The full path of a program on the system's search path (or another one), or nothing.
std::optional<std::string> find(const std::string& name, const std::optional<std::string>& search_path = {});

/// Whether a file is a program that may be started.
bool is_program(const std::filesystem::path& file);

} // namespace programs

} // namespace jasper
