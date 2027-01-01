/// @file
/// See checks.h.
#include "compilers/battles/checks.h"

#include <algorithm>
#include <cmath>

#include "collections.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "text.h"
#include "unicode.h"

namespace jasper::battles
{

namespace
{

/// The largest lower part of a fraction read from a decimal number.
constexpr int64_t kDecimalLimit = 4096;

constexpr const char* kItemReference = "$item";
constexpr uint32_t kItemAsset = UINT32_MAX;
constexpr const char* kDamaged = "damaged data";

/// The fraction's parts as they are written, not reduced: odds keep their numbers.
std::optional<Fraction> written_ratio(std::string_view text)
{
   constexpr int kDecimal = 10;
   auto [above, below] = split_once(text, '/');
   auto digits = [](const std::string& part) -> std::optional<int64_t>
   {
      std::string plain = trimmed(part);
      bool is_number = !plain.empty() && std::ranges::all_of(plain, [](char c) { return c >= '0' && c <= '9'; });
      return is_number ? whole_number(plain, kDecimal) : std::nullopt;
   };
   std::optional<int64_t> n = digits(above);
   std::optional<int64_t> d = digits(below);
   return n && d && *d != 0 ? std::optional(Fraction{*n, *d}) : std::nullopt;
}

int64_t floored(int64_t n, int64_t d)
{
   return n / d - (n % d < 0 ? 1 : 0);
}

} // namespace

bool is_true(const json::Value& value)
{
   if (value.integer() != nullptr)
   {
      return *value.integer() != 0;
   }

   if (value.text() != nullptr)
   {
      return !value.text()->empty();
   }

   if (value.array() != nullptr)
   {
      return !value.array()->empty();
   }

   if (value.object() != nullptr)
   {
      return !value.object()->empty();
   }

   return !value.is_null() && !(value == json::Value(false)) && !(value == json::Value(0.0));
}

std::string listed(const std::vector<std::string>& names, std::string_view missing)
{
   std::string all = join(names, ", ");
   return all.empty() ? std::string(missing) : all;
}

json::Value value_in(const json::Value& value, std::string_view key)
{
   return value.object() != nullptr ? value.object()->get(key) : json::Value();
}

const json::Object& object_in(const json::Value& value)
{
   if (value.object() == nullptr)
   {
      refuse(kDamaged);
   }

   return *value.object();
}

const std::string& text_in(const json::Object& object, std::string_view key)
{
   if (object.text(key) == nullptr)
   {
      refuse(kDamaged, " (", key, ")");
   }

   return *object.text(key);
}

const json::Object& check_keys(const json::Value& value, const Keys& allowed, const std::string& where)
{
   const json::Object* found = value.object();

   if (found == nullptr)
   {
      refuse(where, ": must be an object");
   }

   std::vector<std::string> unknown = kept(found->keys(), [&](const std::string& key)
   {
      return !allowed.contains(key);
   });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      refuse(where, ": unknown key(s) ", join(unknown, ", "));
   }

   return *found;
}

std::vector<std::string> unknown_keys(const json::Object& object, const std::vector<std::string>& known)
{
   std::vector<std::string> unknown = without(object.keys(), known);
   std::ranges::sort(unknown);
   return unknown;
}

int integer(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where)
{
   return static_cast<int>(whole(value, lowest, highest, where));
}

int64_t whole(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where)
{
   const int64_t* number = value.integer();

   if (number == nullptr || *number < lowest || *number > highest)
   {
      refuse(where, ": must be an integer ", lowest, "-", highest, ", got ", quote(value));
   }

   return *number;
}

bool flag(const json::Object& from, std::string_view key, bool missing, const std::string& where)
{
   json::Value value = from.get(key, missing);

   if (value.flag() == nullptr)
   {
      refuse(where, ".", key, ": true or false");
   }

   return *value.flag();
}

json::Array list_of(const json::Object& from, std::string_view key)
{
   json::Value value = from.get(key, json::Array());

   if (value.array() != nullptr)
   {
      return *value.array();
   }

   if (value.text() != nullptr)
   {
      json::Array letters;

      for (uint32_t point : code_points(*value.text()))
      {
         letters.add(text_of({point}));
      }

      return letters;
   }

   if (value.object() == nullptr)
   {
      refuse(key, ": must be a list");
   }

   return json::Array::of(value.object()->keys());
}

uint32_t asset_key(const json::Value& value, const std::string& where)
{
   if (value.is(kItemReference))
   {
      return kItemAsset;
   }

   if (value.text() == nullptr || value.text()->find(':') == std::string::npos)
   {
      refuse(where, ": asset reference must be 'namespace:NAME', got ", quote(value));
   }

   auto [name_space, name] = split_once(*value.text(), ':');
   return manifests::asset_key(name_space, name, where);
}

int choice(const json::Value& value, const std::vector<std::string>& names, const std::string& where,
           std::string_view rule)
{
   int index = position(names, value);

   if (index < 0)
   {
      refuse(where, ": ", rule, " ", join(names, ", "), ", got ", quote(value));
   }

   return index;
}

std::string one_of(const json::Value& value, const std::vector<std::string>& names, const std::string& where)
{
   if (position(names, value) < 0)
   {
      refuse(where, ": one of ", join(names, ", "));
   }

   return *value.text();
}

int position(const std::vector<std::string>& names, const json::Value& value)
{
   return manifests::place_in(names, value);
}

std::vector<std::string> name_list(const json::Value& value, const std::string& where)
{
   const json::Array* list = value.array();
   std::vector<std::string> names = list != nullptr ? list->texts() : std::vector<std::string>();

   if (list == nullptr || names.size() != list->size() || distinct(names).size() != names.size())
   {
      refuse(where, " must be a list of distinct names");
   }

   return names;
}

bool is_identifier(const json::Value& value)
{
   return value.text() != nullptr && ruleset_compiler::is_rule_name(*value.text());
}

Fraction fraction(const json::Value& value, const std::string& where)
{
   if (value.flag() != nullptr)
   {
      refuse(where, ": expected a fraction");
   }

   if (value.integer() != nullptr)
   {
      return {*value.integer(), 1};
   }

   if (value.big() != nullptr)
   {
      return {value.big()->digits.starts_with('-') ? INT64_MIN / kPercent : INT64_MAX / kPercent, 1};
   }

   std::optional<Fraction> found =
      value.decimal() != nullptr && std::isfinite(*value.decimal()) ? Fraction::near(*value.decimal(), kDecimalLimit)
      : value.text() != nullptr                                     ? Fraction::read(*value.text())
                                                                    : std::nullopt;

   if (!found)
   {
      refuse(where, ": expected a fraction like \"1/8\", \"30%\" or 0.125, got ", quote(value));
   }

   return *found;
}

int q8(const json::Value& value, const std::string& where, int64_t lowest, int64_t highest)
{
   constexpr int64_t kTwice = 2;
   Fraction given = fraction(value, where);

   // What is far out of range could overflow the rounding below.
   bool is_sane = std::abs(given.n / given.d) <= INT32_MAX && std::abs(given.n) < INT64_MAX / (kQ8One * kTwice) &&
                  given.d < INT64_MAX / kTwice;
   int64_t rounded = is_sane ? floored(given.n * kQ8One * kTwice + given.d, given.d * kTwice) : highest + 1;

   if (rounded < lowest || rounded > highest)
   {
      refuse(where, ": ", quote(value), " is out of range");
   }

   return static_cast<int>(rounded);
}

Odds odds(const json::Value& value, const std::string& where, int64_t most)
{
   Fraction given = {0, 1};

   if (value.array() != nullptr && value.array()->size() == kPair)
   {
      given.n = integer((*value.array())[0], 0, most, where);
      given.d = integer((*value.array())[1], 1, most, where);
   }
   else
   {
      std::optional<Fraction> written = value.text() != nullptr ? written_ratio(*value.text()) : std::nullopt;
      given = written ? *written : fraction(value, where);
   }

   if (given.d > most || given.n > given.d || given.n < INT32_MIN)
   {
      refuse(where, ": odds ", quote(value), " must be at most 1 with a denominator up to ", most);
   }

   return {static_cast<int>(given.n), static_cast<int>(given.d)};
}

std::string ident(const std::string& name)
{
   std::string made;

   for (char c : name)
   {
      bool is_plain = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9');

      if (is_plain)
      {
         made += c;
      }
      else if (!made.empty() && made.back() != '_')
      {
         made += '_';
      }
   }

   if (made.ends_with('_'))
   {
      made.pop_back();
   }

   made = capitals(made);
   return made.empty() || (made.front() >= '0' && made.front() <= '9') ? "_" + made : made;
}

} // namespace jasper::battles
