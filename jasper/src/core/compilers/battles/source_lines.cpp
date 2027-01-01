/// @file
/// See source_lines.h.
#include "compilers/battles/source_lines.h"

#include "collections.h"

namespace jasper::battles
{

std::string bare_hex(uint32_t number)
{
   constexpr int kBitsPerDigit = 4;
   int digits = 1;

   while (digits < kHexWordDigits && number >> (kBitsPerDigit * digits) != 0)
   {
      digits++;
   }

   return hex_text(number, digits);
}

std::string codes_joined(const Codes& codes)
{
   return names_joined(codes, hex_byte);
}

std::string codes_line(const std::string& symbol, const Codes& codes)
{
   return message("const text::Code ", symbol, "[] = {", codes_joined(codes), "};");
}

Lines rows_or(Lines rows, const std::string& missing)
{
   return rows.empty() ? Lines{missing} : std::move(rows);
}

IdentifierLines::IdentifierLines(std::string source, std::string what) :
   source_(std::move(source)), what_(std::move(what))
{
}

void IdentifierLines::add(const std::string& name, const std::string& type, const std::string& value)
{
   if (contains(seen_, name))
   {
      refuse(source_, ": two ", what_, " names give the identifier ", name);
   }

   seen_.push_back(name);
   lines.push_back(message("inline constexpr ", type, " ", name, " = ", value, ";"));
}

} // namespace jasper::battles
