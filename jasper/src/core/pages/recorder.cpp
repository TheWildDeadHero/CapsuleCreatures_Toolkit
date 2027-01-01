/// @file
/// See recorder.h.
#include "pages/recorder.h"

#include <algorithm>
#include <array>
#include <cstdio>
#include <ctime>
#include <numeric>
#include <thread>

#include "files.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr size_t kStallsShown = 60;
constexpr std::chrono::milliseconds kTick{10};
constexpr double kShortestStall = 50;
constexpr const char* kNothing = "nothing was shown just before";

/// Widths of the report's columns.
constexpr size_t kNameWidth = 20;
constexpr size_t kTimeWidth = 10;

double milliseconds(Recorder::Clock::duration span)
{
   return Recorder::Milliseconds(span).count();
}

/// The local time in a form of strftime().
std::string time_text(const char* form)
{
   constexpr size_t kRoom = 64;
   std::array<char, kRoom> room = {};
   std::time_t now = std::time(nullptr);
   std::tm parts = {};
   localtime_r(&now, &parts);
   return {room.data(), std::strftime(room.data(), room.size(), form, &parts)};
}

std::string left(const std::string& text, size_t width)
{
   return text + std::string(width - std::min(width, character_count(text)), ' ');
}

std::string right(const std::string& text, size_t width)
{
   return std::string(width - std::min(width, character_count(text)), ' ') + text;
}

} // namespace

Recorder::Recorder(std::function<std::vector<std::string>()> notes) : notes_(std::move(notes))
{
}

Node Recorder::view()
{
   return nodes::column(std::vector<Node>());
}

bool Recorder::is_recording() const
{
   return is_recording_;
}

void Recorder::start()
{
   stalls_.clear();
   shows_.clear();
   last_shown_ = kNothing;
   started_ = last_tick_ = Clock::now();
   is_recording_ = true;
   wait();
}

void Recorder::toggle(const std::filesystem::path& folder)
{
   if (!is_recording_)
   {
      start();
      say("Recording performance: use the editor, then uncheck Help > Record performance");
      refresh();
      return;
   }

   attempt("Performance report", [&]
   {
      std::filesystem::path path = stop(folder);
      say("Performance report saved: " + path.string());
      tell("Performance report", "Saved to\n" + path.string());
   });
}

std::filesystem::path Recorder::stop(const std::filesystem::path& folder)
{
   is_recording_ = false;
   ticking_.clear();
   std::filesystem::path path = folder / ("studio-" + time_text("%Y%m%d-%H%M%S") + ".txt");
   write_text_file(path, report(time_text("%Y-%m-%d %H:%M:%S")));
   return path;
}

void Recorder::wait()
{
   constexpr double kSecond = 1000;
   ticking_.set(later(static_cast<double>(kTick.count()) / kSecond, [this] { tick(); }));
}

void Recorder::tick()
{
   Clock::time_point now = Clock::now();
   double late = milliseconds(now - last_tick_ - kTick);

   if (late > kShortestStall)
   {
      stalls_.push_back({std::chrono::duration<double>(last_tick_ - started_).count(), late, last_shown_});
   }

   last_tick_ = now;
   wait();
}

void Recorder::note(const std::string& part, Milliseconds view, Milliseconds controls)
{
   if (!is_recording_)
   {
      return;
   }

   Shows& shows = shows_[part];
   shows.count++;
   shows.view.add(view.count());
   shows.controls.add(controls.count());
   last_shown_ = part + " was shown";
}

void Recorder::Times::add(double one)
{
   total += one;
   longest = std::max(longest, one);
}

std::string Recorder::report(const std::string& now) const
{
   double seconds = std::chrono::duration<double>(Clock::now() - started_).count();
   std::vector<std::string> lines = {
      "CapsuleCreatures studio performance report, " + now,
      message("recorded ", fixed(seconds, 1), " s"),
      "",
      "Setup:",
      message("  C++ port; ", static_cast<size_t>(std::thread::hardware_concurrency()), " processors"),
   };

   for (const std::string& note : notes_())
   {
      lines.push_back("  " + note);
   }

   std::vector<Stall> longest = stalls_;
   std::ranges::stable_sort(longest, std::greater(), &Stall::length);
   double stalled = std::accumulate(longest.begin(), longest.end(), 0.0,
                                    [](double sum, const Stall& stall) { return sum + stall.length; });
   lines.emplace_back("");
   lines.push_back(message("Stalls over ", fixed(kShortestStall, 0), " ms: ", longest.size(), ", ", fixed(stalled, 0),
                           " ms in all (longest first):"));
   constexpr int kSecondsDecimals = 2;
   longest.resize(std::min(longest.size(), kStallsShown));

   for (const Stall& stall : longest)
   {
      lines.push_back(message("  at ", right(fixed(stall.at, kSecondsDecimals), kTimeWidth), " s: ",
                              right(fixed(stall.length, 0), kTimeWidth), " ms  after ", stall.after));
   }

   auto row = [](const std::string& name, const std::vector<std::string>& cells)
   {
      std::string line = "  " + left(name, kNameWidth);

      for (const std::string& cell : cells)
      {
         line += right(cell, kTimeWidth);
      }

      return line;
   };

   lines.emplace_back("");
   lines.emplace_back("Time by page, milliseconds (view: working out what it shows; controls: showing it):");
   lines.push_back(row("page", {"times", "view", "longest", "controls", "longest"}));
   std::vector<std::pair<std::string, Shows>> shown(shows_.begin(), shows_.end());
   std::ranges::stable_sort(shown, std::greater(), [](const std::pair<std::string, Shows>& entry)
   {
      return entry.second.view.total + entry.second.controls.total;
   });

   for (const auto& [name, shows] : shown)
   {
      lines.push_back(row(name, {message(shows.count), fixed(shows.view.total, 1), fixed(shows.view.longest, 1),
                                 fixed(shows.controls.total, 1), fixed(shows.controls.longest, 1)}));
   }

   return join(lines, "\n") + "\n";
}

} // namespace jasper
