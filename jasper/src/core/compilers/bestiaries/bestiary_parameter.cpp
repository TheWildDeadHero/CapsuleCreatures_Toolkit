/// @file
/// See bestiary_parameter.h.
#include "compilers/bestiaries/bestiary_parameter.h"

#include <algorithm>
#include <map>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "hashes.h"
#include "json/json_text.h"

namespace jasper::bestiaries
{

namespace
{

constexpr size_t kMaxParameters = 64;
constexpr size_t kMaxChoices = UINT16_MAX - 1;
constexpr size_t kMaxFlags = 32;
constexpr size_t kMaxSavedFlags = 31;
constexpr int kMaxBits = 32;
constexpr int kDefaultBits = 16;
constexpr int kMaxLength = 255;
constexpr int kBitsPerByte = 8;
constexpr size_t kByteValues = 256;
constexpr const char* kKeyPrefix = "bestiary:";

/// The bytes that hold a range of numbers.
int width(int64_t lowest, int64_t highest)
{
   for (int bytes : {int{sizeof(uint8_t)}, int{sizeof(uint16_t)}})
   {
      int64_t half = int64_t{1} << (bytes * kBitsPerByte - 1);

      if ((lowest >= 0 && highest < half + half) || (lowest >= -half && highest < half))
      {
         return bytes;
      }
   }

   return sizeof(uint32_t);
}

std::vector<std::string> names(const json::Object& from, const std::string& key, size_t most,
                               const std::string& where)
{
   const json::Array* given = from.array(key);

   if (given == nullptr || given->empty() || given->size() > most || !are_unique_texts(*given) ||
       std::ranges::any_of(given->texts(), [](const std::string& name) { return trimmed(name).empty(); }))
   {
      refuse(where, ": ", key, " lists 1 to ", most, " unique names");
   }

   return given->texts();
}

Parameter number(const json::Object& from, const std::string& where)
{
   bool states_bits = !from.get("bits").is_null();
   int64_t stated = states_bits ? integer(from.get("bits"), 1, kMaxBits, where + " bits") : 0;
   int64_t lowest = integer(from.get(kMin, 0), INT32_MIN, INT32_MAX, where + " min");
   int64_t bits = states_bits ? stated : from.contains("max") ? kMaxBits : kDefaultBits;
   bool is_signed = lowest < 0;
   int64_t top = (int64_t{1} << (is_signed ? bits - 1 : bits)) - 1;
   int64_t bottom = is_signed ? -(int64_t{1} << (bits - 1)) : 0;
   json::Value most = from.get("max", std::min<int64_t>(top, INT32_MAX));
   int64_t highest = integer(most, lowest, INT32_MAX, where + " max");

   if (lowest < bottom || highest > top)
   {
      refuse(where, ": [", lowest, ", ", highest, "] does not fit ", bits, " ", is_signed ? "signed " : "", "bits");
   }

   Parameter made;
   made.bytes = width(lowest, highest);
   made.is_signed = is_signed;
   made.lowest = lowest;
   made.highest = highest;
   return made;
}

/// A parameter of one value, or a list's item.
Parameter item(const json::Object& from, const std::string& kind, const std::string& where)
{
   Parameter made;

   if (kind == kNumber)
   {
      made = number(from, where);
   }
   else if (kind == kChoice)
   {
      made.choices = names(from, "choices", kMaxChoices, where);
      made.bytes = made.choices.size() <= kByteValues ? sizeof(uint8_t) : sizeof(uint16_t);
      made.highest = count_of(made.choices) - 1;
   }
   else if (kind == kFlags)
   {
      made.flags = names(from, "flags", kMaxFlags, where);
      int64_t all = (int64_t{1} << made.flags.size()) - 1;
      made.bytes = width(0, all);
      made.highest = std::min<int64_t>(all, INT32_MAX);
   }
   else
   {
      made.highest = kNoValue;
   }

   made.kind = kind;
   return made;
}

Parameter text(const json::Object& from, bool is_saved, const std::string& where)
{
   if (is_saved)
   {
      refuse(where, ": a text is ROM data (storage \"rom\")");
   }

   Parameter made;
   made.kind = kText;
   made.most_characters = static_cast<int>(integer(from.get("max", kMaxLength), 1, kMaxLength, where + " max"));
   return made;
}

Parameter list(const json::Object& from, bool is_saved, const std::string& where)
{
   std::string of = from.text_or(kOf, "");

   if (of == kText || !contains(item_kinds(), of))
   {
      refuse(where, ": of names the items' kind: one of ", join(without(item_kinds(), {kText}), ", "));
   }

   if (is_saved)
   {
      refuse(where, ": a list is ROM data (storage \"rom\")");
   }

   Parameter made = item(from, of, where);
   made.is_list = true;
   made.most_items = static_cast<int>(integer(from.get("length", kMaxLength), 1, kMaxLength, where + " length"));
   return made;
}

Parameter read_one(const json::Value& value, const std::string& at, const std::string& where,
                   std::set<std::string>& taken)
{
   const json::Object* from = value.object();

   if (from == nullptr)
   {
      refuse(at, ": expected an object");
   }

   std::string kind = from->text_or(kKind, "");

   if (kind != kList && !contains(item_kinds(), kind))
   {
      refuse(at, ": kind must be one of ", join(item_kinds(), ", "), ", ", kList);
   }

   check_keys(value, kind, at);
   std::string name = name_in(*from, kName, at, taken);
   std::string named = message(where, ": parameter ", json::repr(name));
   json::Value storage = from->get(kStorage, kRom);

   if (storage.text() == nullptr || !contains(storages(), *storage.text()))
   {
      refuse(named, ": storage must be one of ", join(storages(), ", "));
   }

   bool is_saved = storage.is(kSave);
   Parameter made = kind == kList   ? list(*from, is_saved, named)
                    : kind == kText ? text(*from, is_saved, named)
                                    : item(*from, kind, named);

   if (is_saved && made.flags.size() > kMaxSavedFlags)
   {
      refuse(named, ": a save parameter holds up to ", kMaxSavedFlags,
             " flags (a write keeps the value within the int32 range)");
   }

   made.name = name;
   made.is_saved = is_saved;
   made.given_default = from->get(kDefault);
   made.save_key = hashes::of(kKeyPrefix + name);
   return made;
}

} // namespace

std::vector<Parameter> Parameter::read(const json::Value& value, const std::string& where)
{
   json::Array given = list_of(value, 0, kMaxParameters,
                               message(where, ": parameters lists up to ", kMaxParameters, " parameters"));
   std::set<std::string> taken;
   std::map<uint32_t, std::string> saved;
   std::vector<Parameter> found;

   for (size_t i = 0; i < given.size(); i++)
   {
      Parameter made = read_one(given[i], message(where, ": parameters[", i, "]"), where, taken);

      if (made.is_saved)
      {
         auto [other, is_new] = saved.try_emplace(made.save_key, made.name);

         if (!is_new)
         {
            refuse(where, ": parameter ", json::repr(made.name), ": its save key equals parameter ",
                   json::repr(other->second), "'s; rename one");
         }
      }

      found.push_back(std::move(made));
   }

   return found;
}

bool Parameter::is_counter() const
{
   return is_saved && kind == kNumber && !is_list;
}

int counter_number(const std::vector<Parameter>& parameters, const json::Value& name)
{
   return place_of_first(parameters, [&](const Parameter& one) { return one.is_counter() && name.is(one.name); });
}

std::vector<std::string> counter_names(const std::vector<Parameter>& parameters)
{
   return mapped(kept(parameters, &Parameter::is_counter), &Parameter::name);
}

} // namespace jasper::bestiaries
