/// @file
/// Instrument sets, voice banks and key maps. A set has voices of its own, or it is a window of 128 voices of a bank.
/// Refusals are DocumentErrors.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

/// A voice as an instrument set sees it.
struct WindowVoice
{
   int index;                   ///< Its number in the set.
   std::string container;       ///< The bank or set that has it.
   int position;                ///< Its place there, or -1 past the end.
   const json::Object* voice;   ///< It, or null past the end; the document's until its next change.
};

/// A bank and the sets that look at a part of it.
struct BankWindows
{
   struct Window
   {
      std::string set;
      int offset;          ///< The voice it starts at.
   };

   std::string key;
   int length;                     ///< The bank's voices.
   std::vector<Window> windows;    ///< From the first.
};

/// Two windows that have voices in common.
struct Overlap
{
   std::string first;
   std::string second;
   int shared;
};

/// Keys in a row with the same entry of a key map.
struct KeyRange
{
   int first;
   int last;
   int64_t value;
};

/// What a split voice plays for some keys.
struct SplitTarget
{
   KeyRange keys;
   const json::Object* voice;   ///< Null past the bank's end.
};

namespace instruments
{

/// Voices a key map's bytes and drum keys may reach from a set's first.
inline constexpr int kWindowRead = 256;

/// The voices of a set.
std::vector<WindowVoice> window(const Document& document, const std::string& set, int count);
std::vector<WindowVoice> window(const Document& document, const std::string& set);

/// One voice of a set, or null.
const json::Object* voice(const Document& document, const std::string& set, int index);

/// The sets that have a voice of a bank or set in their window.
std::vector<std::string> sets_reading(const Document& document, const std::string& container, int position);

/// What is wrong with a voice.
/// @param where  what messages call it
std::vector<std::string> problems(const Document& document, const json::Value& voice, const std::string& where);

/// Puts a voice in a set's window; right behind the last voice it is added.
void set_voice(Document& document, const std::string& set, int index, const json::Object& voice);

/// Sets a field of a voice, or takes it away (null).
void set_voice_field(Document& document, const std::string& set, int index, const std::string& name,
                     const json::Value& value);

/// Adds an instrument set: with its own voices, or a window of a bank.
/// @return its key
std::string add_set(Document& document, const std::string& name, const std::optional<std::string>& bank = std::nullopt,
                    int offset = 0);

/// Adds a bank without voices.
/// @return its key
std::string add_bank(Document& document, const std::string& name);

/// Adds a voice at the end of a bank, or of a set with its own voices.
/// @return its number
int append_voice(Document& document, const std::string& container, const json::Object& voice);

/// Moves a set's window over its bank.
void set_window_offset(Document& document, const std::string& set, int offset);

/// Every bank and its windows.
std::vector<BankWindows> bank_windows(const Document& document);

/// The windows that share voices.
std::vector<Overlap> overlaps(const BankWindows& bank);

/// The runs of keys with the same entry of a key map.
std::vector<KeyRange> keymap_ranges(const json::Array& entries);

/// Adds a key map with the same entry for every key.
/// @return its key
std::string add_keymap(Document& document, const std::string& name, int value = 0);

/// Sets the entry of some keys of a key map.
void set_keymap_range(Document& document, const std::string& key, int first, int last, int value);

/// The voices a split voice plays.
std::vector<SplitTarget> split_targets(const Document& document, const json::Object& split);

} // namespace instruments

} // namespace jasper::audio
