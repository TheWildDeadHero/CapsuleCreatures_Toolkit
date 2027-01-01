/// @file
/// See choice_texts.h.
#include "battles/bench/choice_texts.h"

#include <algorithm>

#include "battles/bench/scenario_words.h"
#include "battles/entry_tools.h"
#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::choice_texts
{

namespace
{

using namespace scenario_words;
using battles::quote;
using battles::shown;

constexpr char kSeparator = '|';    ///< Between the choices of several battlers.
constexpr char kMark = '@';         ///< Before a target.

/// The number a text of digits holds, or null.
json::Value count(const std::string& text)
{
   bool is_number = std::ranges::all_of(text, [](char one) { return one >= '0' && one <= '9'; });
   return is_number ? number(text) : json::Value();
}

/// The first word of a text, and what follows it.
std::pair<std::string, std::string> halves(const std::string& text)
{
   auto [first, rest] = split_once(text, ' ');
   return {first, trimmed(rest)};
}

std::string turn_text(const json::Value& choice)
{
   if (const json::Array* several = choice.array())
   {
      return join(mapped(*several, turn_text), message(" ", std::string(1, kSeparator), " "));
   }

   if (choice.text() != nullptr)
   {
      return *choice.text();
   }

   const json::Object* object = choice.object();

   if (object != nullptr && object->contains(kMove))
   {
      std::string target = object->contains(kTarget) ? " " + std::string(1, kMark) + shown(object->get(kTarget)) : "";
      return message(kMove, " ", shown(object->get(kMove)), target);
   }

   if (object != nullptr && object->contains(kSwitch))
   {
      return message(kSwitch, " ", shown(object->get(kSwitch)));
   }

   return json::format_flat(choice);
}

json::Object read_move(const std::string& text, const std::string& rest)
{
   size_t mark = rest.rfind(kMark);
   std::string move = trimmed(rest.substr(0, mark));
   json::Value target = mark != std::string::npos ? count(trimmed(rest.substr(mark + 1))) : json::Value();

   if (move.empty() || (mark != std::string::npos && target.is_null()))
   {
      deny(quote(text), ": move SLOT|NAME [@TARGET]");
   }

   json::Value slot = count(move);
   json::Object made = {{kMove, slot.is_null() ? json::Value(move) : slot}};

   if (!target.is_null())
   {
      made.set(kTarget, target);
   }

   return made;
}

json::Value read_choice(const std::string& text)
{
   std::string choice = trimmed(text);

   if (choice == kFirstMove || choice == kRunAway)
   {
      return choice;
   }

   auto [word, rest] = halves(choice);

   if (word == kSwitch)
   {
      json::Value member = count(rest);

      if (!member.is_null())
      {
         return json::Object{{kSwitch, member}};
      }
   }

   if (word == kMove && !rest.empty())
   {
      return read_move(text, rest);
   }

   deny(quote(text), ": a choice is first, run, move SLOT|NAME [@TARGET] or switch MEMBER");
}

/// Reads every line that isn't blank.
template <typename Read>
json::Array read_lines(const std::string& text, const char* what, Read read)
{
   json::Array made;
   std::vector<std::string> lines = lines_of(text);

   for (size_t i = 0; i < lines.size(); i++)
   {
      if (trimmed(lines[i]).empty())
      {
         continue;
      }

      try
      {
         made.add(read(lines[i]));
      }
      catch (const DocumentError& error)
      {
         deny(what, " line ", i + 1, ": ", error.what());
      }
   }

   return made;
}

} // namespace

std::string choices(const json::Array& given)
{
   return join(mapped(given, turn_text), "\n");
}

json::Array read_choices(const std::string& text)
{
   return read_lines(text, "choices", [](const std::string& line) -> json::Value
   {
      std::vector<std::string> parts = split(line, kSeparator);
      return parts.size() == 1 ? read_choice(line) : json::Value(json::Array(mapped(parts, read_choice)));
   });
}

std::string answers(const json::Array& given)
{
   std::vector<std::string> lines = mapped(given, [](const json::Value& one)
   {
      const json::Object* answer = one.object();
      return answer != nullptr && answer->size() == 1
                ? message(answer->begin()->first, " ", shown(answer->begin()->second)) : json::format_flat(one);
   });
   return join(lines, "\n");
}

json::Array read_answers(const std::string& text)
{
   return read_lines(text, "answers", [](const std::string& line) -> json::Value
   {
      std::string given = trimmed(line);
      auto [kind, value] = halves(given);
      json::Value answer = count(value);

      if (!contains(answer_kinds(), kind) || answer.is_null())
      {
         deny(quote(given), ": KIND N with KIND one of ", join(answer_kinds(), ", "));
      }

      return json::Object{{kind, answer}};
   });
}

} // namespace jasper::battle_edits::choice_texts
