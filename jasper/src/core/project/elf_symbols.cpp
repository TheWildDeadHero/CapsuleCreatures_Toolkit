/// @file
/// See elf_symbols.h.
#include "project/elf_symbols.h"

#include <algorithm>
#include <array>
#include <fstream>
#include <span>
#include <vector>

#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper::elf_symbols
{

namespace
{

constexpr std::array<uint8_t, 4> kMagic = {0x7F, 'E', 'L', 'F'};

/// @name Places in the header of a 32-bit ELF file
///@{
constexpr size_t kClassAt = 4;
constexpr size_t kByteOrderAt = 5;
constexpr size_t kMachineAt = 18;
constexpr size_t kSectionsAt = 32;
constexpr size_t kSectionSizeAt = 46;
constexpr size_t kSectionCountAt = 48;
constexpr size_t kHeaderSize = 52;
///@}

/// What those hold in a program for ARM.
constexpr uint8_t k32Bits = 1;
constexpr uint8_t kLittleEndian = 1;
constexpr uint16_t kArm = 40;

/// @name Places in a section's header, and the type of the section with the symbols
///@{
constexpr size_t kTypeAt = 4;
constexpr size_t kOffsetAt = 16;
constexpr size_t kSizeAt = 20;
constexpr size_t kLinkAt = 24;
constexpr uint32_t kSymbolTable = 2;
///@}

/// @name Places in a symbol, and the section of one that is defined elsewhere
///@{
constexpr size_t kAddressAt = 4;
constexpr size_t kSymbolSectionAt = 14;
constexpr size_t kSymbolSize = 16;
constexpr uint16_t kUndefined = 0;
///@}

constexpr unsigned kByteBits = 8;

/// The bytes of a file; a place outside them is reported.
class Bytes
{
public:
   explicit Bytes(const std::filesystem::path& file) : name_(file.filename().string()), bytes_(read_file(file))
   {
   }

   template <typename Number>
   Number number(size_t at) const
   {
      check(at, sizeof(Number));
      Number value = 0;

      for (size_t i = 0; i < sizeof(Number); i++)
      {
         value = static_cast<Number>(value | static_cast<Number>(bytes_[at + i]) << kByteBits * i);
      }

      return value;
   }

   /// A text that ends with a zero byte.
   std::string text(size_t at) const
   {
      check(at, 1);
      auto start = bytes_.begin() + static_cast<std::ptrdiff_t>(at);
      return std::string(start, std::find(start, bytes_.end(), uint8_t{0}));
   }

   void check(size_t at, size_t size) const
   {
      if (at > bytes_.size() || size > bytes_.size() - at)
      {
         throw FileError(name_ + ": the program is damaged");
      }
   }

private:
   std::string name_;
   std::vector<uint8_t> bytes_;
};

} // namespace

bool is_arm_program(const std::filesystem::path& file)
{
   std::array<char, kMachineAt + sizeof(uint16_t)> head{};
   std::ifstream stream(file, std::ios::binary);

   if (!stream.read(head.data(), static_cast<std::streamsize>(head.size())))
   {
      return false;
   }

   auto byte = [&](size_t at) { return static_cast<uint8_t>(head.at(at)); };
   int machine = byte(kMachineAt) | byte(kMachineAt + 1) << kByteBits;
   bool is_elf = std::ranges::equal(kMagic, std::span(head).first(kMagic.size()), {}, {},
                                    [](char c) { return static_cast<uint8_t>(c); });
   return is_elf && machine == kArm;
}

std::map<std::string, uint32_t> read(const std::filesystem::path& file)
{
   Bytes bytes(file);
   bytes.check(0, kHeaderSize);

   if (bytes.number<uint8_t>(kClassAt) != k32Bits || bytes.number<uint8_t>(kByteOrderAt) != kLittleEndian)
   {
      throw FileError(file.filename().string() + ": not a program for the GBA");
   }

   size_t sections = bytes.number<uint32_t>(kSectionsAt);
   size_t section_size = bytes.number<uint16_t>(kSectionSizeAt);
   size_t count = bytes.number<uint16_t>(kSectionCountAt);
   std::map<std::string, uint32_t> found;

   for (size_t i = 0; i < count; i++)
   {
      size_t section = sections + i * section_size;

      if (bytes.number<uint32_t>(section + kTypeAt) != kSymbolTable)
      {
         continue;
      }

      // The table names the section that holds its symbols' names.
      size_t names_section = sections + bytes.number<uint32_t>(section + kLinkAt) * section_size;
      size_t names = bytes.number<uint32_t>(names_section + kOffsetAt);
      size_t start = bytes.number<uint32_t>(section + kOffsetAt);
      size_t size = bytes.number<uint32_t>(section + kSizeAt);
      bytes.check(start, size);

      for (size_t at = start; at + kSymbolSize <= start + size; at += kSymbolSize)
      {
         if (bytes.number<uint16_t>(at + kSymbolSectionAt) != kUndefined)
         {
            found[bytes.text(names + bytes.number<uint32_t>(at))] = bytes.number<uint32_t>(at + kAddressAt);
         }
      }
   }

   return found;
}

} // namespace jasper::elf_symbols
