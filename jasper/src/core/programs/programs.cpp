/// @file
/// See programs.h.
#include "programs/programs.h"

#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <sys/wait.h>
#include <unistd.h>

#include <array>
#include <cerrno>
#include <cstdlib>
#include <cstring>
#include <utility>

#include "numbers.h"
#include "text.h"

extern char** environ;

namespace jasper
{

namespace
{

using Clock = std::chrono::steady_clock;

/// Time the last lines get to arrive; a program it left behind may keep the output open for good.
constexpr std::chrono::seconds kPatience{1};

/// A file descriptor that closes itself.
class Descriptor
{
public:
   Descriptor() = default;
   explicit Descriptor(int number) : number_(number)
   {
   }

   Descriptor(Descriptor&& other) noexcept : number_(std::exchange(other.number_, kNone))
   {
   }

   Descriptor& operator=(Descriptor&& other) noexcept
   {
      close();
      number_ = std::exchange(other.number_, kNone);
      return *this;
   }

   ~Descriptor()
   {
      close();
   }

   int number() const
   {
      return number_;
   }

   bool is_open() const
   {
      return number_ != kNone;
   }

   void close()
   {
      if (is_open())
      {
         ::close(std::exchange(number_, kNone));
      }
   }

private:
   static constexpr int kNone = -1;

   int number_ = kNone;
};

/// The two ends of a pipe; the program started gets only those it is given.
struct Pipe
{
   Descriptor out;
   Descriptor in;

   Pipe()
   {
      PairOf<int> ends{};

      if (pipe(ends.data()) != 0)
      {
         throw DocumentError(message("cannot start a program: ", std::strerror(errno)));
      }

      out = Descriptor(ends[0]);
      in = Descriptor(ends[1]);
      fcntl(out.number(), F_SETFD, FD_CLOEXEC);
      fcntl(in.number(), F_SETFD, FD_CLOEXEC);
   }
};

/// What a program prints on one of its two outputs, cut into lines.
struct Output
{
   Descriptor from;
   bool is_error;
   std::string rest = {};   ///< The start of a line whose end has not come yet.
};

void make_nonblocking(const Descriptor& descriptor)
{
   fcntl(descriptor.number(), F_SETFL, fcntl(descriptor.number(), F_GETFL) | O_NONBLOCK);
}

/// Pointers to texts, with the null the system's calls want at the end.
std::vector<char*> pointers_to(std::vector<std::string>& texts)
{
   std::vector<char*> pointers;

   for (std::string& text : texts)
   {
      pointers.push_back(text.data());
   }

   pointers.push_back(nullptr);
   return pointers;
}

/// This program's environment with some variables added or changed.
std::vector<std::string> environment_with(const std::map<std::string, std::string>& added)
{
   std::vector<std::string> made;

   for (char** entry = environ; *entry != nullptr; entry++)
   {
      if (std::string text = *entry; !added.contains(split_once(text, '=').first))
      {
         made.push_back(std::move(text));
      }
   }

   for (const auto& [name, value] : added)
   {
      made.push_back(message(name, "=", value));
   }

   return made;
}

} // namespace

struct RunningProgram::Process
{
   pid_t id = 0;
   Descriptor input;
   std::string to_write;   ///< What it has not read yet.
   PairOf<Output> outputs;
   std::vector<PrintedLine> printed;
   std::optional<int> status;   ///< What it returned.
   Clock::time_point ended;

   explicit Process(const ProgramStart& start);

   void look_for_end();
   void write_input();
   void read(Output& output);
   void exchange();
   bool is_read() const;
};

RunningProgram::Process::Process(const ProgramStart& start) : to_write(start.input)
{
   auto path = start.environment.find("PATH");
   std::optional<std::string> search = path != start.environment.end() ? std::optional(path->second) : std::nullopt;
   std::string program = programs::find(start.command.front(), search).value_or(start.command.front());
   std::vector<std::string> arguments = start.command;
   std::vector<std::string> variables = environment_with(start.environment);
   std::vector<char*> argument_pointers = pointers_to(arguments);
   std::vector<char*> variable_pointers = pointers_to(variables);
   std::string folder = start.folder.string();
   Pipe in;
   Pipe out;
   Pipe errors;
   Pipe failure;   // closed by a start that works, else it carries the error's number
   id = fork();

   if (id == 0)
   {
      // Only calls that are safe between fork() and exec() from here on. A group of its own lets stop() end the
      // programs it starts too.
      setpgid(0, 0);
      signal(SIGPIPE, SIG_DFL);
      bool is_ready = (folder.empty() || chdir(folder.c_str()) == 0) && dup2(in.out.number(), STDIN_FILENO) >= 0 &&
                      dup2(out.in.number(), STDOUT_FILENO) >= 0 && dup2(errors.in.number(), STDERR_FILENO) >= 0;

      if (is_ready)
      {
         execve(program.c_str(), argument_pointers.data(), variable_pointers.data());
      }

      int problem = errno;
      [[maybe_unused]] ssize_t told = write(failure.in.number(), &problem, sizeof problem);
      _exit(EXIT_FAILURE);
   }

   int problem = id < 0 ? errno : 0;
   failure.in.close();

   if (id > 0 && ::read(failure.out.number(), &problem, sizeof problem) == static_cast<ssize_t>(sizeof problem))
   {
      waitpid(id, nullptr, 0);
   }

   if (problem != 0)
   {
      throw DocumentError(message("cannot start ", std::filesystem::path(start.command.front()).filename().string(),
                                  ": ", std::strerror(problem)));
   }

   signal(SIGPIPE, SIG_IGN);   // a program that ends without reading its input is no reason to end this one
   input = std::move(in.in);
   outputs[0] = {std::move(out.out), false};
   outputs[1] = {std::move(errors.out), true};
   make_nonblocking(input);
   make_nonblocking(outputs[0].from);
   make_nonblocking(outputs[1].from);
}

void RunningProgram::Process::look_for_end()
{
   int result = 0;

   if (!status && waitpid(id, &result, WNOHANG) == id)
   {
      status = WIFEXITED(result) ? WEXITSTATUS(result) : -WTERMSIG(result);
      ended = Clock::now();
   }
}

void RunningProgram::Process::write_input()
{
   while (input.is_open() && !to_write.empty())
   {
      ssize_t written = write(input.number(), to_write.data(), to_write.size());

      if (written < 0)
      {
         if (errno == EAGAIN || errno == EINTR)
         {
            return;
         }

         to_write.clear();   // it ended without reading everything; its messages say why
         break;
      }

      to_write.erase(0, static_cast<size_t>(written));
   }

   input.close();
}

void RunningProgram::Process::read(Output& output)
{
   constexpr size_t kPiece = 4096;
   std::array<char, kPiece> piece{};

   while (output.from.is_open())
   {
      ssize_t count = ::read(output.from.number(), piece.data(), piece.size());

      if (count < 0 && (errno == EAGAIN || errno == EINTR))
      {
         break;
      }

      if (count <= 0)
      {
         output.from.close();

         if (!output.rest.empty())
         {
            printed.push_back({std::exchange(output.rest, ""), output.is_error});
         }

         break;
      }

      output.rest.append(piece.data(), static_cast<size_t>(count));
   }

   size_t start = 0;

   for (size_t end = output.rest.find('\n'); end != std::string::npos; end = output.rest.find('\n', start))
   {
      std::string line = output.rest.substr(start, end - start);

      if (line.ends_with('\r'))
      {
         line.pop_back();
      }

      printed.push_back({std::move(line), output.is_error});
      start = end + 1;
   }

   output.rest.erase(0, start);
}

void RunningProgram::Process::exchange()
{
   write_input();

   for (Output& output : outputs)
   {
      read(output);
   }
}

bool RunningProgram::Process::is_read() const
{
   return !outputs[0].from.is_open() && !outputs[1].from.is_open();
}

RunningProgram::RunningProgram(const ProgramStart& start) : process_(std::make_unique<Process>(start))
{
}

RunningProgram::~RunningProgram()
{
   stop();
}

std::optional<int> RunningProgram::exit_code()
{
   process_->look_for_end();
   process_->exchange();
   bool is_done = process_->status && (process_->is_read() || Clock::now() - process_->ended > kPatience);
   return is_done ? process_->status : std::nullopt;
}

std::vector<PrintedLine> RunningProgram::new_lines()
{
   process_->exchange();
   return std::exchange(process_->printed, {});
}

void RunningProgram::wait(std::chrono::milliseconds longest)
{
   std::vector<pollfd> waited;

   for (const Output& output : process_->outputs)
   {
      if (output.from.is_open())
      {
         waited.push_back({output.from.number(), POLLIN, 0});
      }
   }

   if (process_->input.is_open())
   {
      waited.push_back({process_->input.number(), POLLOUT, 0});
   }

   poll(waited.data(), static_cast<nfds_t>(waited.size()), static_cast<int>(longest.count()));
   process_->exchange();
   process_->look_for_end();
}

void RunningProgram::stop()
{
   process_->look_for_end();

   if (!process_->status)
   {
      kill(-process_->id, SIGKILL);
      kill(process_->id, SIGKILL);   // for a program stopped before it had its own group
      int result = 0;
      waitpid(process_->id, &result, 0);
      process_->status = -SIGKILL;
      process_->ended = Clock::now();
   }
}

namespace programs
{

ProgramRun run(const ProgramStart& start, std::chrono::seconds limit, const Look& look)
{
   constexpr std::chrono::milliseconds kLookInterval{20};
   RunningProgram program(start);
   Clock::time_point begin = Clock::now();
   ProgramRun made = {0, "", ""};

   while (true)
   {
      program.wait(kLookInterval);

      // Asked before the lines are taken, so none is missed.
      std::optional<int> code = program.exit_code();
      std::vector<PrintedLine> lines = program.new_lines();

      for (const PrintedLine& line : lines)
      {
         (line.is_error ? made.errors : made.output) += line.text + "\n";
      }

      if (look)
      {
         look(lines);
      }

      if (code)
      {
         made.exit_code = *code;
         return made;
      }

      if (Clock::now() - begin > limit)
      {
         throw ProgramTimeout(message(start.command.front(), ": no answer in ", int64_t{limit.count()}, " seconds"));
      }
   }
}

std::optional<std::string> find(const std::string& name, const std::optional<std::string>& search_path)
{
   if (name.find('/') != std::string::npos)
   {
      return is_program(name) ? std::optional(name) : std::nullopt;
   }

   const char* system = std::getenv("PATH");

   for (const std::string& folder : split(search_path.value_or(system != nullptr ? system : ""), ':'))
   {
      std::filesystem::path file = std::filesystem::path(folder) / name;

      if (!folder.empty() && is_program(file))
      {
         return file.string();
      }
   }

   return std::nullopt;
}

bool is_program(const std::filesystem::path& file)
{
   std::error_code problem;
   return std::filesystem::is_regular_file(file, problem) && access(file.c_str(), X_OK) == 0;
}

} // namespace programs

} // namespace jasper
