/// @file
/// See audio_values.h.
#include "audio_values.h"

#include "text.h"

namespace jasper::probe
{

namespace
{

constexpr size_t kDigitsPerByte = 2;
constexpr int kHexadecimal = 16;

} // namespace

std::string hex(const Bytes& data)
{
   static constexpr const char* kDigits = "0123456789abcdef";
   std::string text;

   for (uint8_t byte : data)
   {
      text += kDigits[byte / kHexadecimal];
      text += kDigits[byte % kHexadecimal];
   }

   return text;
}

Bytes unhex(const std::string& text)
{
   Bytes data;

   for (size_t i = 0; i < text.size(); i += kDigitsPerByte)
   {
      data.push_back(static_cast<uint8_t>(*whole_number(text.substr(i, kDigitsPerByte), kHexadecimal)));
   }

   return data;
}

std::vector<int> numbers_in(const json::Array& values)
{
   std::vector<int> numbers;

   for (const json::Value& value : values)
   {
      numbers.push_back(static_cast<int>(*value.integer()));
   }

   return numbers;
}

} // namespace jasper::probe
