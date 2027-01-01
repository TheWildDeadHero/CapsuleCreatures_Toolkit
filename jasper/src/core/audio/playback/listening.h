/// @file
/// Plays sounds as the console does, with the engine's audio core: no other program is needed. Everything here may run
/// on another thread. What can't be played is refused with a DocumentError that says why.
#pragma once

#include <filesystem>
#include <string>

#include "audio/playback/clip_options.h"
#include "audio/playback/preview_manifest.h"
#include "audio/playback/sound_pair.h"
#include "audio/playback/sound_render.h"

namespace jasper::audio::listening
{

/// Plays the first sound of a preview.
SoundRender play(const PreviewManifest& preview, const RenderOptions& options);

/// Plays a sound of the table as saved.
/// @param path  the manifest's file
SoundRender saved(const std::filesystem::path& path, int number, const RenderOptions& options);

/// Plays a clip.
/// @param what  what it is, for the summary
SoundRender clip(const PreviewManifest& preview, const std::string& what, const ClipOptions& clip,
                 const RenderOptions& options);

/// Plays two sounds, one some frames after the other.
/// @param preview  the two sounds (see SoundPair::preview_of)
/// @param numbers  their numbers in the table
/// @param delay    frames between them
/// @param frames   frames to play
SoundPair pair(const PreviewManifest& preview, ForBoth<int> numbers, int delay,
               int frames = SoundPair::kDefaultFrames);

} // namespace jasper::audio::listening
