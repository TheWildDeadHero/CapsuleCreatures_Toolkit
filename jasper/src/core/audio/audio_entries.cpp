/// @file
/// See audio_entries.h.
#include "audio/audio_entries.h"

#include <algorithm>
#include <array>
#include <set>

#include "collections.h"
#include "compilers/assets/asset_input.h"
#include "compilers/audio/audio_manifest.h"
#include "compilers/audio/audio_rules.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::audio::audio_entries
{

namespace
{

constexpr size_t kShownUsers = 4;
constexpr std::array<const char*, 2> kSectionsWithFiles = {"samples", "songs"};
constexpr std::array<const char*, 3> kFileFields = {"data", "asm", "midi"};
constexpr std::array<const char*, 4> kVoiceReferences = {"sample", "wave", "instruments", "keymap"};

/// The problems of the document that was checked last: the editor asks for them again and again.
struct Checked
{
   int64_t document = 0;
   int revision = 0;
   std::vector<std::string> problems;
};

thread_local Checked last_checked;

bool has_text(const json::Object& entry, const char* field, const std::string& text)
{
   return entry.get(field).is(text);
}

bool names(const json::Value& value, const std::string& key)
{
   const json::Object* voice = value.object();
   return voice != nullptr && std::ranges::any_of(kVoiceReferences, [&](const char* field)
   {
      return has_text(*voice, field, key);
   });
}

const char* section_of_key(const std::string& key)
{
   return section_of(split_once(key, ':').first);
}

/// The place of an entry in its section; throws DocumentError when there is none.
int place_of(const Document& document, const std::string& key)
{
   const char* section = section_of_key(key);

   if (section == nullptr)
   {
      std::string kinds;

      for (const rules::Section& one : rules::kSections)
      {
         kinds += (kinds.empty() ? "" : ", ") + std::string(one.kind);
      }

      throw DocumentError(message(json::repr(key), ": an audio key starts with one of ", kinds, ":"));
   }

   const json::Array* entries = document.data().array(section);
   int place = entries == nullptr ? -1 : place_of_first(*entries, [&](const json::Value& one)
   {
      return one.object() != nullptr && has_text(*one.object(), "key", key);
   });

   if (place < 0)
   {
      throw DocumentError(message("no ", key, " in the manifest"));
   }

   return place;
}

} // namespace

std::vector<std::string> validate(const Document& document)
{
   return AudioManifest::check(document.data(), document.path().parent_path(), document.pending_files()).problems;
}

std::vector<std::string> problems(const Document& document)
{
   if (last_checked.document != document.number() || last_checked.revision != document.revision())
   {
      last_checked = {document.number(), document.revision(), validate(document)};
   }

   return last_checked.problems;
}

void edit(Document& document, const std::string& label, const Change& change)
{
   std::vector<std::string> known = problems(document);
   std::vector<std::string> after;
   document.edit(label, [&]
   {
      change(document.edit_data());
      after = validate(document);
      std::vector<std::string> added = without(after, known);

      if (!added.empty())
      {
         throw DocumentError(message(label, ": ", join(added, "; ")));
      }
   });
   last_checked = {document.number(), document.revision(), std::move(after)};
}

void edit_with_file(Document& document, const std::string& label, const std::string& relative, const Bytes& bytes,
                    const Change& change)
{
   auto pending = document.pending_files().find(relative);
   std::optional<Bytes> before = pending != document.pending_files().end() ? std::optional(pending->second)
                                                                          : std::nullopt;

   // The problems there were before the file changed.
   problems(document);
   document.set_file(relative, bytes);

   try
   {
      edit(document, label, change);
   }
   catch (...)
   {
      document.set_file(relative, std::move(before));
      throw;
   }
}

std::vector<std::string> keys(const Document& document, const std::string& kind)
{
   std::vector<std::string> found;

   for (const json::Object* one : document.data().objects(section_of(kind)))
   {
      if (const std::string* key = one->text("key"))
      {
         found.push_back(*key);
      }
   }

   return found;
}

const char* section_of(const std::string& kind)
{
   auto found = std::ranges::find_if(rules::kSections, [&](const rules::Section& one) { return kind == one.kind; });
   return found != rules::kSections.end() ? found->name : nullptr;
}

const json::Object& entry(const Document& document, const std::string& key)
{
   auto place = static_cast<size_t>(place_of(document, key));
   return *(*document.data().array(section_of_key(key)))[place].object();
}

json::Object& live_entry(Document& document, const std::string& key)
{
   auto place = static_cast<size_t>(place_of(document, key));
   return *document.edit_data().edit_array(section_of_key(key))->edit(place).edit_object();
}

std::string full_key(const std::string& name, const std::string& kind)
{
   return name.starts_with(kind + ":") ? name : message(kind, ":", name);
}

std::string new_key(const Document& document, const std::string& name, const std::string& kind)
{
   std::string key = full_key(name, kind);

   if (key.size() == kind.size() + 1)
   {
      throw DocumentError(message(json::repr(key), ": the key must look like ", kind, ":NAME"));
   }

   if (contains(keys(document, kind), key))
   {
      throw DocumentError(message(key, " already exists"));
   }

   return key;
}

std::vector<std::string> references(const Document& document, const std::string& key)
{
   const json::Object& data = document.data();
   std::vector<std::string> users;

   for (const char* section : {"voice_banks", "instrument_sets"})
   {
      for (const json::Object* set : data.objects(section))
      {
         std::string name = set->text_or("key", "");
         const json::Array* voices = set->array("voices");

         if (has_text(*set, "bank", key))
         {
            users.push_back(name);
         }

         for (size_t i = 0; voices != nullptr && i < voices->size(); i++)
         {
            if (names((*voices)[i], key))
            {
               users.push_back(message(name, " voice ", i));
            }
         }
      }
   }

   for (const json::Object* song : data.objects("songs"))
   {
      if (has_text(*song, "instruments", key))
      {
         users.push_back(song->text_or("key", ""));
      }
   }

   for (const json::Object* clip : data.objects("clips"))
   {
      if (names(clip->get("voice"), key))
      {
         users.push_back(clip->text_or("key", ""));
      }

      if (has_text(*clip, "reverse_of", key))
      {
         users.push_back(clip->text_or("key", ""));
      }
   }

   const json::Array* table = data.array("song_table");

   for (size_t i = 0; table != nullptr && i < table->size(); i++)
   {
      const json::Object* sound = (*table)[i].object();

      if (sound != nullptr && has_text(*sound, "song", key))
      {
         users.push_back(message("sound ", i));
      }
   }

   return users;
}

void remove(Document& document, const std::string& key)
{
   int place = place_of(document, key);
   std::vector<std::string> users = references(document, key);

   if (!users.empty())
   {
      bool has_more = users.size() > kShownUsers;
      users.resize(std::min(users.size(), kShownUsers));
      throw DocumentError(message(key, " is used by ", join(users, ", "), has_more ? " ..." : ""));
   }

   edit(document, "Remove " + key, [&](json::Object& data)
   {
      data.edit_array(section_of_key(key))->remove_at(static_cast<size_t>(place));
   });
}

Bytes file_bytes(const Document& document, const std::string& relative)
{
   auto pending = document.pending_files().find(relative);

   if (pending != document.pending_files().end())
   {
      return pending->second;
   }

   std::filesystem::path path = document.path().parent_path() / relative;

   try
   {
      return read_file(path);
   }
   catch (const FileError& e)
   {
      throw DocumentError(message(relative, ": ", asset_input::reason_of(path, e)));
   }
}

std::vector<std::string> files(const Document& document)
{
   std::vector<std::string> found;

   for (const char* section : kSectionsWithFiles)
   {
      for (const json::Object* one : document.data().objects(section))
      {
         for (const char* field : kFileFields)
         {
            if (const std::string* file = one->text(field))
            {
               found.push_back(*file);
            }
         }
      }
   }

   return distinct(found);
}

std::string unique_file(const Document& document, const std::string& folder, const std::string& stem,
                        const std::string& suffix)
{
   std::vector<std::string> used = files(document);

   for (int n = 0;; n++)
   {
      std::string number = n == 0 ? "" : message("_", n);
      std::string relative = message(folder, "/", stem, number, suffix);

      if (!contains(used, relative) && !document.pending_files().contains(relative) &&
          !is_there(document.path().parent_path() / relative))
      {
         return relative;
      }
   }
}

std::string file_stem(const std::string& key)
{
   return replaced(key.substr(key.find(':') + 1), "/", "_");
}

void put(json::Array& entries, const std::string& key, bool replaces, const json::Object& entry)
{
   if (!replaces)
   {
      entries.add(entry);
      return;
   }

   int place = place_of_first(entries, [&](const json::Value& one)
   {
      return one.object() != nullptr && has_text(*one.object(), "key", key);
   });
   entries.edit(static_cast<size_t>(place)) = entry;
}

} // namespace jasper::audio::audio_entries
