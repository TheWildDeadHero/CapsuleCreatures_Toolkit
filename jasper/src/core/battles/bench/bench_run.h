/// @file
/// What a bench printed while it ran a scenario: a record per line.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battle_edits
{

/// Where in the battle's logic a traced step or draw happened.
struct TracePosition
{
   std::string owner;       ///< "move:Strike", or "" for the rules of the whole battle.
   std::string hook;
   int64_t step;            ///< The step of the compiled logic.
   std::string file;        ///< The effects file, or "".
   int line;
   int column;
   std::string from_template;
};

/// A record as a row.
struct BenchEvent
{
   int index;
   std::string kind;
   int64_t turn;
   std::string text;
   int draws;     ///< For a line: the random numbers drawn since the line before it.
};

class BenchRun
{
public:
   /// @name The kinds of records
   ///@{
   static constexpr const char* kLine = "line";
   static constexpr const char* kDraw = "rng";
   static constexpr const char* kStep = "vm";
   static constexpr const char* kEvent = "event";
   static constexpr const char* kRequest = "request";
   static constexpr const char* kTrapped = "trapped";
   static constexpr const char* kNote = "note";
   static constexpr const char* kStop = "stop";
   static constexpr const char* kError = "error";
   static constexpr const char* kBench = "bench";
   ///@}

   /// Reads what a bench printed; throws DocumentError when that isn't records.
   BenchRun(int status, const std::string& output, const std::string& error_output, std::string generator);

   const std::string& generator() const;
   const std::vector<json::Object>& records() const;

   bool is_ok() const;

   /// The battle's lines, each with its end.
   std::string transcript() const;

   std::vector<std::string> errors() const;

   std::vector<const json::Object*> of(const std::string& kind) const;

   /// The records of some kinds as rows.
   std::vector<BenchEvent> events(const std::vector<std::string>& kinds) const;

   /// The place a record names, or nothing.
   static std::optional<TracePosition> position(const json::Object& record);

   /// A record in words.
   static std::string text_of(const json::Object& record);

private:
   int status_;
   std::string error_output_;
   std::string generator_;
   std::vector<json::Object> records_;
};

} // namespace jasper::battle_edits
