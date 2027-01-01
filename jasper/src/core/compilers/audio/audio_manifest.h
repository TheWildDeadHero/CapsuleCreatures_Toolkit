/// @file
/// A checked audio manifest with the bytes of its files.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "compilers/audio/song_assembler.h"
#include "json/value.h"

namespace jasper::audio
{

/// Files that are not written yet, by their manifest paths.
using UnsavedSounds = std::map<std::string, Bytes>;

struct AudioManifest
{
   json::Object data;                            ///< The manifest.
   std::vector<std::string> problems;            ///< What is wrong with it.
   std::vector<std::string> notes;               ///< What was put right.
   std::map<std::string, Bytes> sample_bytes;    ///< By key.
   std::map<std::string, AssembledSong> songs;   ///< By key.

   /// Checks a manifest and reads its files.
   /// @param folder  the folder its files are in
   static AudioManifest check(const json::Value& value, const std::filesystem::path& folder,
                              const UnsavedSounds& unsaved = {});

   /// Reads a manifest's file; throws ManifestError with every problem when something is wrong with it.
   static AudioManifest load(const std::filesystem::path& path);
};

} // namespace jasper::audio
