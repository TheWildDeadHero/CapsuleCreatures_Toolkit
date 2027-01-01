/// @file
/// A manifest that has only the sounds of a preview, unsaved changes included. Samples no sound can reach are left
/// out, so nothing else in the manifest is read. It is made from the document at once and can be played by another
/// thread.
#pragma once

#include <filesystem>
#include <vector>

#include "audio/playback/preview_sound.h"
#include "compilers/audio/audio_manifest.h"
#include "documents/document.h"
#include "json/value.h"

namespace jasper::audio
{

struct PreviewManifest
{
   std::vector<PreviewSound> sounds;
   json::Object data;               ///< The manifest.
   UnsavedSounds files;             ///< Its songs and the samples that are not saved yet, by its names for them.
   std::filesystem::path folder;    ///< The folder of the document.

   /// Makes the manifest of a preview; throws DocumentError when a song can't be made.
   /// @param sounds       the sounds; they get the numbers 0, 1 and so on
   /// @param instruments  instrument sets the document does not have
   static PreviewManifest of(const Document& document, std::vector<PreviewSound> sounds,
                             const std::vector<json::Object>& instruments = {});

   /// The manifest of a note.
   static PreviewManifest of_note(const Document& document, const PreviewNote& note);

   /// Makes the manifest of one clip, which gets the number 0; throws DocumentError when there is no such clip.
   static PreviewManifest of_clip(const Document& document, int number);

   /// Checks it as the build does. What is wrong with it is in the result's problems.
   AudioManifest checked() const;
};

} // namespace jasper::audio
