/// @file
/// Compiles the boxes that creatures outside the party are kept in.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/platform_limits.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/source_lines.h"
#include "json/value.h"

namespace jasper::battles
{

struct StorageInfo
{
   static constexpr const char* kNumber = "{n}";              ///< Stands for a box's number in a name for all.
   static constexpr const char* kDefaultNames = "Box {n}";
   static constexpr int kMaxNameCharacters = 16;

   static StorageInfo compile(const json::Value& value, const RecordLayout& layout, const PlatformLimits& limits,
                              const std::string& where, const BattleTexts& texts);

   /// The bytes that say which slots are used.
   static int used_bytes(int slots);

   int slots() const;
   int bytes() const;
   Lines write() const;
   Lines write_ids() const;

   int box_count = 0;
   int box_size = 0;                                          ///< Slots in a box.
   int record_bytes = 0;                                      ///< Bytes of a creature in a box.
   std::vector<std::string> names = {};
   std::vector<Codes> name_codes = {};
};

} // namespace jasper::battles
