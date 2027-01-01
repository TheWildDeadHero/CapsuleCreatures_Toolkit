/// @file
/// See bestiary_texts.h.
#include "bestiaries/bestiary_texts.h"

#include <array>
#include <cstdio>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::bestiary_texts
{

namespace
{

namespace words = bestiaries;

constexpr const char* kNone = "-";
constexpr char kFlagSeparator = '+';
constexpr char kCountMark = '=';
constexpr std::string_view kLeast = ">=";
constexpr const char* kJoined = ", ";
constexpr double kPercent = 100;
constexpr size_t kPercentLength = 32;   ///< Room for a share's digits.

json::Array texts(const std::vector<std::string>& parts)
{
   return json::Array::of(parts);
}

/// A value that is no list.
json::Value scalar(const std::string& kind, const std::string& text)
{
   if (kind == words::kNumber)
   {
      std::optional<int64_t> number = written_number(text);

      if (!number)
      {
         throw DocumentError(message("a number, got ", json::repr(text)));
      }

      return *number;
   }

   if (kind == words::kFlags)
   {
      return texts(text.find(kFlagSeparator) != std::string::npos ? parts_of(text, kFlagSeparator) : parts_of(text));
   }

   return trimmed(text);
}

/// A value as a list: itself when it is one.
json::Array listed(const json::Value& value)
{
   return value.array() != nullptr ? *value.array() : json::Array{value};
}

json::Value parse_condition(const std::string& part)
{
   std::string known = join(words::condition_words(), kJoined);
   size_t mark = part.find(kLeast);

   if (mark == std::string::npos)
   {
      if (!contains(words::condition_words(), part))
      {
         throw DocumentError(message(json::repr(part), ": a condition is ", known, ", COUNTER", kLeast, "N or ",
                                     words::kResearchLevel, kLeast, "N"));
      }

      return part;
   }

   std::string counter = trimmed(std::string_view(part).substr(0, mark));
   std::optional<int64_t> least = written_number(std::string_view(part).substr(mark + kLeast.size()));

   if (!least)
   {
      throw DocumentError(message(json::repr(part), ": COUNTER", kLeast, "N takes a whole number"));
   }

   return counter == words::kResearchLevel
             ? json::Object{{words::kResearchLevel, *least}}
             : json::Object{{words::kParam, counter}, {words::kAtLeast, *least}};
}

} // namespace

std::vector<std::string> parts_of(const std::string& text, char separator)
{
   std::string own = trimmed(text);

   if (own.empty() || own == kNone)
   {
      return {};
   }

   return kept(mapped(split(text, separator), [](const std::string& part) { return trimmed(part); }),
               [](const std::string& part) { return !part.empty(); });
}

// -- values -----------------------------------------------------------------------------------------------------------

json::Value parse_value(const json::Object& declaration, const std::string& text)
{
   std::string kind = declaration.text_or(words::kKind, "");

   if (kind == words::kText)
   {
      return text;
   }

   if (kind != words::kList)
   {
      return scalar(kind, text);
   }

   std::string of = declaration.text_or(words::kOf, "");
   json::Array made;

   for (const std::string& item : parts_of(text))
   {
      made.add(of == words::kFlags ? json::Value(texts(parts_of(item, kFlagSeparator))) : scalar(of, item));
   }

   return made;
}

std::string format_value(const json::Object& declaration, const json::Value& value)
{
   if (value.is_null())
   {
      return "";
   }

   const json::Value& kind = declaration.get(words::kKind);

   if (value.array() == nullptr || !(kind.is(words::kFlags) || kind.is(words::kList)))
   {
      return json::words(value);
   }

   bool is_flags = declaration.get(words::kOf).is(words::kFlags);
   auto shown = [](const json::Value& item) { return json::words(item); };

   return join(mapped(*value.array(), [&](const json::Value& item)
   {
      return is_flags && item.array() != nullptr
                ? join(mapped(*item.array(), shown), std::string(1, kFlagSeparator)) : shown(item);
   }), kJoined);
}

std::string shown_value(const Bestiary& bestiary, const std::string& key, const std::string& parameter)
{
   const json::Object& declaration = bestiary.parameter(parameter);
   json::Value own = bestiary.value(key, parameter);

   if (!own.is_null())
   {
      return format_value(declaration, own);
   }

   const json::Value& usual = declaration.get(words::kDefault);
   return usual.is_null() ? "" : "(" + format_value(declaration, usual) + ")";
}

// -- shares -----------------------------------------------------------------------------------------------------------

json::Value parse_share(const std::string& text)
{
   std::string own = trimmed(text);

   if (own.empty())
   {
      throw DocumentError("a tier needs a min: the least share of a table, e.g. 20%, 1/5, 0.2 or 0");
   }

   try
   {
      json::Value read = json::parse(own);
      bool is_number = read.integer() != nullptr || read.decimal() != nullptr || read.big() != nullptr;
      return is_number ? read : json::Value(own);
   }
   catch (const StudioError&)
   {
      return own;
   }
}

std::string format_share(const json::Value& value)
{
   return value.text() != nullptr ? *value.text() : json::format_flat(value);
}

std::string percent(const Fraction& share)
{
   std::array<char, kPercentLength> digits = {};
   std::snprintf(digits.data(), digits.size(), "%.1f",
                 static_cast<double>(share.n) / static_cast<double>(share.d) * kPercent);
   std::string text = digits.data();
   return (text.ends_with(".0") ? text.substr(0, text.find('.')) : text) + "%";
}

// -- conditions -------------------------------------------------------------------------------------------------------

json::Value parse_when(const std::string& text)
{
   json::Array conditions = json::Array(mapped(parts_of(text), parse_condition));

   if (conditions.empty())
   {
      throw DocumentError(message("a rule needs a condition: ", join(words::condition_words(), kJoined), " or COUNTER",
                                  kLeast, "N"));
   }

   return conditions.size() == 1 ? conditions[0] : json::Value(conditions);
}

std::string format_when(const json::Value& when)
{
   return join(mapped(listed(when), [](const json::Value& condition)
   {
      const json::Object* asked = condition.object();

      if (asked == nullptr)
      {
         return json::words(condition);
      }

      return asked->contains(words::kResearchLevel)
                ? message(words::kResearchLevel, kLeast, json::words(asked->get(words::kResearchLevel)))
                : message(json::words(asked->get(words::kParam)), kLeast, json::words(asked->get(words::kAtLeast)));
   }), kJoined);
}

bestiary_views::CounterValues parse_counters(const std::string& text)
{
   bestiary_views::CounterValues counters;

   for (const std::string& part : parts_of(text))
   {
      auto [name, number] = split_once(part, kCountMark);
      std::optional<int64_t> value = part.find(kCountMark) != std::string::npos ? written_number(number) : std::nullopt;

      if (!value)
      {
         throw DocumentError(message(json::repr(part), ": COUNTER=N with a whole number"));
      }

      counters[trimmed(name)] = *value;
   }

   return counters;
}

// -- numbers ----------------------------------------------------------------------------------------------------------

json::Array parse_numbers(const std::string& text, const std::string& what)
{
   json::Array numbers;

   for (const std::string& part : parts_of(text))
   {
      std::optional<int64_t> number = written_number(part);

      if (!number)
      {
         throw DocumentError(message(what, ": whole numbers joined with ',', got ", json::repr(text)));
      }

      numbers.add(*number);
   }

   return numbers;
}

json::Value parse_points(const std::string& text)
{
   json::Array numbers = parse_numbers(text, "points");

   if (numbers.empty())
   {
      throw DocumentError("points: a number, or one number per step");
   }

   return numbers.size() == 1 ? numbers[0] : json::Value(numbers);
}

std::string format_numbers(const json::Value& value)
{
   return value.is_null() ? "" : join(mapped(listed(value), [](const json::Value& one) { return json::words(one); }),
                                      kJoined);
}

} // namespace jasper::bestiary_texts
