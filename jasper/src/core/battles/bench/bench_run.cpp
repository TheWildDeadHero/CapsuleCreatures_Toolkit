/// @file
/// See bench_run.h.
#include "battles/bench/bench_run.h"

#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kKind = "t";
constexpr const char* kOwner = "owner";
constexpr const char* kPlaceStep = "pc";

std::string kind_of(const json::Object& record)
{
   return record.text_or(kKind, "");
}

/// What a key holds, in words.
std::string shown(const json::Object& record, const char* key)
{
   return battles::shown(record.get(key));
}

std::string place(const json::Object& record)
{
   std::optional<TracePosition> from = BenchRun::position(record);

   if (!from)
   {
      return "";
   }

   std::string source;

   if (!from->file.empty())
   {
      source = message(" (", from->file, ":", from->line, ":", from->column, ")");
   }
   else if (battles::is_true(record.get("generated")))
   {
      source = " (generated)";
   }

   return message(shown(record, kOwner), " ", from->hook, " pc ", from->step, source);
}

std::string error_text(const json::Object& record)
{
   std::string where = record.text_or("where", "");
   return (where.empty() ? "" : where + ": ") + shown(record, "message");
}

std::vector<json::Object> read(const std::string& output)
{
   std::vector<json::Object> found;
   std::vector<std::string> lines = lines_of(output);

   for (size_t i = 0; i < lines.size(); i++)
   {
      if (trimmed(lines[i]).empty())
      {
         continue;
      }

      std::string where = message("bench output line ", i + 1, ": ");

      try
      {
         json::Value value = json::parse(lines[i]);

         if (value.object() == nullptr || !value.object()->contains(kKind))
         {
            deny(where, "not a record");
         }

         found.push_back(*value.object());
      }
      catch (const JsonError& error)
      {
         deny(where, error.what());
      }
   }

   return found;
}

} // namespace

BenchRun::BenchRun(int status, const std::string& output, const std::string& error_output, std::string generator)
   : status_(status), error_output_(trimmed(error_output)), generator_(std::move(generator)), records_(read(output))
{
}

const std::string& BenchRun::generator() const
{
   return generator_;
}

const std::vector<json::Object>& BenchRun::records() const
{
   return records_;
}

bool BenchRun::is_ok() const
{
   return status_ == 0 && of(kError).empty();
}

std::string BenchRun::transcript() const
{
   std::string text;

   for (const json::Object* one : of(kLine))
   {
      text += one->text_or("text", "") + "\n";
   }

   return text;
}

std::vector<std::string> BenchRun::errors() const
{
   std::vector<std::string> found = mapped(of(kError), [](const json::Object* one) { return error_text(*one); });

   if (status_ != 0 && found.empty() && !error_output_.empty())
   {
      found.push_back(error_output_);
   }

   return found;
}

std::vector<const json::Object*> BenchRun::of(const std::string& kind) const
{
   std::vector<const json::Object*> found;

   for (const json::Object& one : records_)
   {
      if (kind_of(one) == kind)
      {
         found.push_back(&one);
      }
   }

   return found;
}

std::vector<BenchEvent> BenchRun::events(const std::vector<std::string>& kinds) const
{
   std::vector<BenchEvent> found;
   int draws = 0;
   int64_t turn = 0;

   for (int i = 0; i < count_of(records_); i++)
   {
      const json::Object& record = at(records_, i);
      std::string kind = shown(record, kKind);
      turn = record.integer("turn", turn);
      draws += kind == kDraw ? 1 : 0;

      if (contains(kinds, kind))
      {
         found.push_back({i, kind, turn, text_of(record), kind == kLine ? draws : 0});
      }

      draws = kind == kLine ? 0 : draws;
   }

   return found;
}

std::optional<TracePosition> BenchRun::position(const json::Object& record)
{
   if (!record.contains(kOwner) || !record.contains(kPlaceStep))
   {
      return std::nullopt;
   }

   auto [list, name] = split_once(shown(record, kOwner), ' ');
   return TracePosition{.owner = name.empty() ? "" : list + ":" + name,
                        .hook = record.text_or("hook", ""),
                        .step = record.integer(kPlaceStep, 0),
                        .file = record.text_or("file", ""),
                        .line = static_cast<int>(record.integer("line", 0)),
                        .column = static_cast<int>(record.integer("column", 0)),
                        .from_template = record.text_or("template", "")};
}

std::string BenchRun::text_of(const json::Object& record)
{
   std::string kind = kind_of(record);
   auto of = [&](const char* key) { return shown(record, key); };

   if (kind == kLine)
   {
      return record.text_or("text", "");
   }

   if (kind == kDraw)
   {
      std::string by = position(record) ? " by " + place(record) : "";
      return message("draw #", of("n"), ": ", of("value"), " [", record.text_or("phase", ""), "]", by);
   }

   if (kind == kStep)
   {
      return message(record.text_or("op", "?"), record.contains("value") ? " = " + of("value") : "",
                     record.contains("sub") ? " in " + of("sub") : "", ": ", place(record));
   }

   if (kind == kEvent)
   {
      return message(of("kind"), " battler ", of("battler"), " target ", of("target"), " extra ", of("extra"), " a ",
                     of("a"), " b ", of("b"));
   }

   if (kind == kRequest)
   {
      return message("request ", of("kind"), " of battler ", of("battler"), ": answer ", of("answer"), " (",
                     battles::is_true(record.get("scripted")) ? "scripted" : "default", ")");
   }

   if (kind == kTrapped)
   {
      return message("trapped: battler ", of("battler"), " on turn ", of("turn"),
                     " (try_switch hooks keep it from switching out or running)");
   }

   if (kind == kNote)
   {
      return "note: " + of("message");
   }

   if (kind == kStop)
   {
      return message("stop: ", of("reason"), " after ", of("steps"), " steps, turn ", of("turn"), ", outcome ",
                     of("outcome"), ", ", of("draws"), " draws");
   }

   if (kind == kError)
   {
      return "error: " + error_text(record);
   }

   if (kind == kBench)
   {
      return message("bench of ", of("manifest"), ", generator ", of("rng"), ": ", of("scenario"));
   }

   return json::format_flat(record);
}

} // namespace jasper::battle_edits
