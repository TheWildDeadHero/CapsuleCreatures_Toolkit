/// @file
/// The edits of sprite assets: frames, animation steps, sizes. Each belongs inside the manifest's edit().
///
/// Steps are named by their places; the functions that add or move steps give the places they have afterwards.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "assets/sprites/sprite_steps.h"
#include "compilers/images.h"
#include "documents/document.h"

namespace jasper::sprite_edits
{

/// Places of steps in an animation.
using Places = std::vector<size_t>;

/// Adds a sprite without frames.
/// @param index  its place in the list, or nothing for the end
void create(Document& manifest, const std::string& key, SpriteSize size, std::optional<size_t> index = {});

/// How images are added to a sprite.
struct Adding
{
   size_t animation = 0;                       ///< The animation that gets the steps.
   std::optional<size_t> at = {};              ///< The place of the first new step, or nothing for the end.
   int duration = sprite_steps::kDefaultDuration;   ///< Display frames of each step.
   std::vector<std::string> names = {};        ///< Names for the files; empty: they are numbered.
};

/// Adds images, in the sprite's size, as frames and as steps of an animation.
Places add_images(Document& manifest, const std::string& key, const std::vector<PixelImage>& images,
                  const Adding& adding = {});

/// Gives a frame another image.
/// @param stem  the name of its file (empty: a numbered one)
void replace_image(Document& manifest, const std::string& key, size_t frame, const PixelImage& image,
                   const std::string& stem = {});

/// Sets how long steps stay.
void set_durations(Document& manifest, const std::string& key, const Places& places, int duration,
                   size_t animation = 0);

/// Sets how steps are mirrored.
void set_flips(Document& manifest, const std::string& key, const Places& places, int flips, size_t animation = 0);

/// Repeats steps after the last of them.
Places duplicate_steps(Document& manifest, const std::string& key, Places places, size_t animation = 0);

/// Removes steps; frames no animation shows any more go too.
void remove_steps(Document& manifest, const std::string& key, const Places& places, size_t animation = 0);

/// Moves steps up or down; they end up next to each other.
Places move_steps(Document& manifest, const std::string& key, Places places, int delta, size_t animation = 0);

/// Sets whether an animation starts again at its end.
void set_loop(Document& manifest, const std::string& key, bool loops, size_t animation = 0);

/// Adds an animation: a copy of another one, or one that shows the first frame.
/// @return its number
size_t add_animation(Document& manifest, const std::string& key, std::optional<size_t> copied = {});

/// Removes an animation, with the frames only it showed.
void remove_animation(Document& manifest, const std::string& key, size_t animation);

/// Sets whether only the shown frame is kept in video memory.
void set_stream(Document& manifest, const std::string& key, bool is_on);

/// Sets which animation plays for each step of a walk, or removes the table.
void set_step_table(Document& manifest, const std::string& key, const std::optional<std::vector<int>>& table);

/// How many frames a palette sheet holds; throws DocumentError when its size does not fit.
size_t sheet_frame_count(const std::filesystem::path& path, SpriteSize size);

/// Adds all frames of a palette sheet, which is copied next to the manifest as it is.
Places add_sheet_frames(Document& manifest, const std::string& key, const std::filesystem::path& source,
                        size_t animation = 0, int duration = sprite_steps::kDefaultDuration);

/// Changes a sprite's size; its images are placed in the middle of the new one.
void resize(Document& manifest, const std::string& key, SpriteSize size);

/// The part of a key that names the folder of its images.
std::string slug(const std::string& key, const std::string& missing = "sprite");

} // namespace jasper::sprite_edits
