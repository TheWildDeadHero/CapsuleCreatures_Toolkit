/// @file
/// Records where the program spends its time while the user works: how long each page takes to show, and when the
/// window did not answer.
#pragma once

#include <chrono>
#include <filesystem>
#include <functional>
#include <map>
#include <string>
#include <vector>

#include "panels/panel.h"

namespace jasper
{

class Recorder : public Panel
{
public:
   using Clock = std::chrono::steady_clock;
   using Milliseconds = std::chrono::duration<double, std::milli>;

   /// @param notes  gives lines about what is open, for the report
   explicit Recorder(std::function<std::vector<std::string>()> notes);

   /// It shows nothing.
   Node view() override;

   bool is_recording() const;
   void start();

   /// Starts, or stops and tells where the report is.
   void toggle(const std::filesystem::path& folder);

   /// Stops and writes the report; throws FileError.
   /// @param folder  the folder for reports
   /// @return the report's file
   std::filesystem::path stop(const std::filesystem::path& folder);

   /// Notes that a page was shown.
   /// @param part      its name
   /// @param view      the time it took to work out what it shows
   /// @param controls  the time it took to show that
   void note(const std::string& part, Milliseconds view, Milliseconds controls);

private:
   /// A time the window did not answer.
   struct Stall
   {
      double at;       ///< In seconds since the start.
      double length;   ///< In milliseconds.
      std::string after;
   };

   /// Times of one kind, added up.
   struct Times
   {
      double total = 0;
      double longest = 0;

      void add(double one);
   };

   struct Shows
   {
      int count = 0;
      Times view = {};
      Times controls = {};
   };

   /// Comes late when the window did not answer.
   void tick();
   void wait();
   std::string report(const std::string& now) const;

   std::function<std::vector<std::string>()> notes_;
   bool is_recording_ = false;
   Clock::time_point started_ = {};
   Clock::time_point last_tick_ = {};
   std::string last_shown_;
   std::vector<Stall> stalls_;
   std::map<std::string, Shows> shows_;
   SingleWait ticking_;
};

} // namespace jasper
