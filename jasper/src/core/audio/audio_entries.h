/// @file
/// The entries of an audio manifest: finding, checking and removing them, and the files they name.
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "bytes.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio::audio_entries
{

/// Changes a manifest.
using Change = std::function<void(json::Object& manifest)>;

/// What is wrong with the manifest as it is now.
std::vector<std::string> validate(const Document& document);

/// The same; the manifest is checked again only after a change.
std::vector<std::string> problems(const Document& document);

/// Makes a change that may not bring a new problem. One that would is refused with a DocumentError.
void edit(Document& document, const std::string& label, const Change& change);

/// Gives a file new bytes and changes the manifest. When that fails, the file stays as it was.
/// @param relative  the file, as the manifest names it
void edit_with_file(Document& document, const std::string& label, const std::string& relative, const Bytes& bytes,
                    const Change& change);

/// The keys of a kind, in the manifest's order.
std::vector<std::string> keys(const Document& document, const std::string& kind);

/// The section a kind of key is in, or null.
const char* section_of(const std::string& kind);

/// @name An entry; throws DocumentError when there is none
///@{
const json::Object& entry(const Document& document, const std::string& key);

/// The entry for changing it, inside edit().
json::Object& live_entry(Document& document, const std::string& key);
///@}

/// A name with its kind in front.
std::string full_key(const std::string& name, const std::string& kind);

/// The key of a new entry; throws DocumentError when the name is empty or taken.
/// @param name  its name, with or without its kind
std::string new_key(const Document& document, const std::string& name, const std::string& kind);

/// Who uses an entry, in words.
std::vector<std::string> references(const Document& document, const std::string& key);

/// Removes an entry; throws DocumentError when something uses it.
void remove(Document& document, const std::string& key);

/// The bytes of a file the manifest names, the unsaved import first; throws DocumentError when it can't be read.
Bytes file_bytes(const Document& document, const std::string& relative);

/// The files the manifest names, as it names them.
std::vector<std::string> files(const Document& document);

/// A path for a new file that nothing uses yet: "folder/stem.suffix", numbered when needed.
std::string unique_file(const Document& document, const std::string& folder, const std::string& stem,
                        const std::string& suffix);

/// The name of a file for an entry.
std::string file_stem(const std::string& key);

/// Adds an entry, or puts it in the place of the one with its key.
void put(json::Array& entries, const std::string& key, bool replaces, const json::Object& entry);

} // namespace jasper::audio::audio_entries
