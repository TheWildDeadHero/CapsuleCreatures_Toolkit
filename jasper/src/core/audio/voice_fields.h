/// @file
/// The kinds of voices: their fields, how a new one starts and what a list says about one.
#pragma once

#include <string>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

/// A field of a kind of voice.
struct VoiceField
{
   std::string name;
   int highest = 0;           ///< Its largest number, 0 for one that is no number.
   std::string names = {};    ///< The kind of key it names, or empty.

   /// Whether it is on or off.
   bool is_switch() const
   {
      return highest == 0 && names.empty();
   }
};

namespace voice_fields
{

/// The fields of a kind.
const std::vector<VoiceField>& of(const std::string& kind);

/// A new voice of a kind; what fits is taken from another voice.
/// @param like  the voice it replaces, or null
json::Object create(const Document& document, const std::string& kind, const json::Object* like = nullptr);

/// A voice in a line.
/// @param voice  it, or null for one past the bank's end
std::string summary(const json::Object* voice);

} // namespace voice_fields

} // namespace jasper::audio
