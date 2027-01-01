/// @file
/// See storage_compiler.h.
#include "compilers/battles/storage_compiler.h"

#include "collections.h"

namespace jasper::battles
{

namespace
{

constexpr int kBitsPerByte = 8;

const Keys kStorageKeys = {"box_count", "box_size", "names"};

std::vector<std::string> names_of(const json::Value& given, int count, const std::string& place)
{
   std::vector<std::string> names;
   std::string number = StorageInfo::kNumber;

   for (int i = 1; given.text() != nullptr && i <= count; i++)
   {
      names.push_back(replaced(*given.text(), number, std::to_string(i)));
   }

   if (given.array() != nullptr)
   {
      names = given.array()->texts();
   }

   if (count_of(names) != count || (given.array() != nullptr && given.array()->size() != names.size()))
   {
      refuse(place, ".names: a list of ", count, " names, or one name with ", number);
   }

   for (int i = 0; i < count; i++)
   {
      const std::string& name = at(names, i);

      if (name.empty() || character_count(name) > StorageInfo::kMaxNameCharacters)
      {
         refuse(place, ".names[", i, "]: 1 to ", StorageInfo::kMaxNameCharacters, " letters, got ", quote(name));
      }
   }

   return names;
}

} // namespace

StorageInfo StorageInfo::compile(const json::Value& value, const RecordLayout& layout, const PlatformLimits& limits,
                                 const std::string& where, const BattleTexts& texts)
{
   StorageInfo found;
   found.record_bytes = layout.box_bytes;

   if (value.is_null())
   {
      return found;
   }

   std::string place = where + ": storage";
   const json::Object& given = check_keys(value, kStorageKeys, place);
   found.box_count = integer(given.get("box_count"), 1, limits.max_boxes, place + ".box_count");
   found.box_size = integer(given.get("box_size"), 1, limits.max_box_slots, place + ".box_size");

   if (found.slots() > limits.max_box_slots)
   {
      refuse(place, ": ", found.box_count, " boxes of ", found.box_size, " slots are ", found.slots(),
             " slots; this platform holds ", limits.max_box_slots, " (max_box_slots)");
   }

   if (found.bytes() > limits.max_storage_bytes)
   {
      refuse(place, ": ", found.slots(), " records of ", found.record_bytes, " bytes are ", found.bytes(),
             " bytes; this platform holds ", limits.max_storage_bytes, " (max_storage_bytes)");
   }

   found.names = names_of(given.get("names", kDefaultNames), found.box_count, place);

   for (size_t i = 0; i < found.names.size(); i++)
   {
      found.name_codes.push_back(texts.text(found.names[i], message(place, ".names[", i, "]")));
   }

   return found;
}

int StorageInfo::used_bytes(int slots)
{
   return (slots + kBitsPerByte - 1) / kBitsPerByte;
}

int StorageInfo::slots() const
{
   return box_count * box_size;
}

int StorageInfo::bytes() const
{
   return slots() * record_bytes;
}

Lines StorageInfo::write() const
{
   Lines lines = {"", "namespace capsule::storage {", "", "namespace {", ""};
   std::string all;

   for (size_t i = 0; i < names.size(); i++)
   {
      std::string symbol = message("kBoxName", i);
      lines.push_back(message(codes_line(symbol, name_codes[i]), "   // ", names[i]));
      all += (all.empty() ? "" : ", ") + symbol;
   }

   append(lines, Lines
   {
      message("const text::Code* const kBoxNames[] = {", all.empty() ? kNull : all, "};"),
      "",
      "} // namespace",
      "",
      message("const StorageData kStorage = {kBoxNames, ", box_size, ", ", box_count, ", 0};"),
      message("static_assert(", slots(), " <= kMaxBoxSlots && ", box_count, " <= kMaxBoxes);"),
      message("static_assert(", bytes(),
              " <= kMaxStorageBytes, \"more boxed record bytes than this platform's engine holds\");"),
      "",
      "} // namespace capsule::storage",
      "",
   });
   return lines;
}

Lines StorageInfo::write_ids() const
{
   return {
      message("inline constexpr int NUM_BOXES = ", box_count, ";"),
      message("inline constexpr int BOX_SIZE = ", box_size, ";"),
      "/// Record bytes of every storage slot (capsule::storage::Buffer's first size).",
      message("inline constexpr uint32_t STORAGE_BYTES = ", bytes(), ";"),
      "/// Bytes of the storage slots' used bits (capsule::storage::Buffer's second size).",
      message("inline constexpr uint32_t STORAGE_USED_BYTES = ", used_bytes(slots()), ";"),
      "",
   };
}

} // namespace jasper::battles
