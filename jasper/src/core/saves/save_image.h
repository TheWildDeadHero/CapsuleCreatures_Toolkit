/// @file
/// The image a game's save is stored as: a head, a table of sections, and the sections (the engine's
/// capsule/save/save.h).
#pragma once

#include <map>
#include <optional>
#include <span>
#include <string>

#include "bytes.h"

namespace jasper
{

struct SaveImage
{
   uint32_t sequence = 1;                        ///< The newest copy has the highest.
   std::map<std::string, Bytes> sections = {};   ///< By name; empty ones are left out.
   std::map<std::string, uint8_t> versions = {}; ///< The versions of sections that aren't the usual ones.

   /// Reads an image, or gives nothing when there is no sound one.
   static std::optional<SaveImage> read(std::span<const uint8_t> bytes);

   /// The newest image in a save file, which holds several copies.
   static std::optional<SaveImage> newest(std::span<const uint8_t> file);

   Bytes bytes() const;
};

} // namespace jasper
