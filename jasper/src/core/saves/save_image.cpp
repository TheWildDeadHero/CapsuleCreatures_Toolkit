/// @file
/// See save_image.h.
#include "saves/save_image.h"

#include <array>

#include "hashes.h"

namespace jasper
{

namespace
{

constexpr uint32_t kMagic = 0x56534343;
constexpr uint8_t kFormatVersion = 3;
constexpr size_t kCopyAlignment = 4;

/// @name The head's fields
///@{
constexpr size_t kHeaderBytes = 32;
constexpr size_t kVersionAt = 4;
constexpr size_t kCountAt = 6;
constexpr size_t kSequenceAt = 8;
constexpr size_t kSizeAt = 12;
constexpr size_t kChecksumAt = 16;
constexpr size_t kChecksumEnd = 20;
///@}

/// @name A section's line in the table
///@{
constexpr size_t kEntryBytes = 12;
constexpr size_t kEntryVersionAt = 1;
constexpr size_t kEntrySizeAt = 4;
constexpr size_t kEntryChecksumAt = 8;
///@}

struct SectionKind
{
   const char* name;
   uint8_t version;
};

/// The sections by their numbers.
constexpr std::array<SectionKind, 12> kKinds = {{
   {"bag", 2}, {"party", 1}, {"boxes", 1}, {"script", 1}, {"nursery", 1}, {"game", 1},
   {"clock", 2}, {"plots", 1}, {"stats", 1}, {"dex", 1}, {"bestiary", 1}, {"contacts", 1},
}};

uint32_t word_at(std::span<const uint8_t> bytes, size_t at)
{
   return bytes::number(bytes.subspan(at, sizeof(uint32_t)));
}

void put_word(std::span<uint8_t> bytes, size_t at, uint32_t value)
{
   bytes::put(bytes.subspan(at, sizeof(uint32_t)), value);
}

/// The checksum of a head and its table, which leaves out the checksum itself.
uint32_t checksum(std::span<const uint8_t> head, std::span<const uint8_t> table)
{
   uint32_t before = hashes::of(head.first(kChecksumAt));
   return hashes::of(table, hashes::of(head.subspan(kChecksumEnd, kHeaderBytes - kChecksumEnd), before));
}

} // namespace

std::optional<SaveImage> SaveImage::read(std::span<const uint8_t> bytes)
{
   if (bytes.size() < kHeaderBytes || word_at(bytes, 0) != kMagic)
   {
      return std::nullopt;
   }

   size_t count = bytes[kCountAt];
   std::span<const uint8_t> all = bytes.subspan(kHeaderBytes);

   if (all.size() < word_at(bytes, kSizeAt) || all.size() < count * kEntryBytes)
   {
      return std::nullopt;
   }

   std::span<const uint8_t> table = all.first(count * kEntryBytes);
   std::span<const uint8_t> rest = all.subspan(table.size());

   if (checksum(bytes, table) != word_at(bytes, kChecksumAt))
   {
      return std::nullopt;
   }

   SaveImage found = {.sequence = word_at(bytes, kSequenceAt)};

   for (size_t i = 0; i < count; i++)
   {
      std::span<const uint8_t> entry = table.subspan(i * kEntryBytes, kEntryBytes);
      size_t length = word_at(entry, kEntrySizeAt);

      if (entry[0] >= kKinds.size() || length > rest.size() ||
          hashes::of(rest.first(length)) != word_at(entry, kEntryChecksumAt))
      {
         return std::nullopt;
      }

      std::string name = kKinds[entry[0]].name;
      found.sections[name] = Bytes(rest.begin(), rest.begin() + static_cast<std::ptrdiff_t>(length));
      found.versions[name] = entry[kEntryVersionAt];
      rest = rest.subspan(length);
   }

   return found;
}

std::optional<SaveImage> SaveImage::newest(std::span<const uint8_t> file)
{
   std::optional<SaveImage> best;

   for (size_t at = 0; at + kHeaderBytes <= file.size(); at += kCopyAlignment)
   {
      std::optional<SaveImage> found = read(file.subspan(at));

      if (found && (!best || found->sequence > best->sequence))
      {
         best = std::move(found);
      }
   }

   return best;
}

Bytes SaveImage::bytes() const
{
   Bytes table;
   Bytes body;
   uint8_t count = 0;

   for (uint8_t i = 0; i < kKinds.size(); i++)
   {
      auto section = sections.find(kKinds[i].name);

      if (section == sections.end() || section->second.empty())
      {
         continue;
      }

      auto version = versions.find(kKinds[i].name);
      std::array<uint8_t, kEntryBytes> entry = {i, version != versions.end() ? version->second : kKinds[i].version};
      put_word(entry, kEntrySizeAt, static_cast<uint32_t>(section->second.size()));
      put_word(entry, kEntryChecksumAt, hashes::of(section->second));
      table.insert(table.end(), entry.begin(), entry.end());
      bytes::add_all(body, section->second);
      count++;
   }

   Bytes made(kHeaderBytes);
   put_word(made, 0, kMagic);
   made[kVersionAt] = kFormatVersion;
   made[kCountAt] = count;
   put_word(made, kSequenceAt, sequence);
   put_word(made, kSizeAt, static_cast<uint32_t>(table.size() + body.size()));
   put_word(made, kChecksumAt, checksum(made, table));
   bytes::add_all(made, table);
   bytes::add_all(made, body);
   return made;
}

} // namespace jasper
