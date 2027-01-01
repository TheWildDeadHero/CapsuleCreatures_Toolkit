/// @file
/// See sprite_edits.h.
#include "assets/sprites/sprite_edits.h"

#include <algorithm>
#include <functional>
#include <numeric>
#include <set>

#include "assets/asset_list.h"
#include "assets/images/image_fit.h"
#include "compilers/assets/sprite_compiler.h"
#include "compilers/png_file.h"
#include "documents/document_images.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::sprite_edits
{

namespace
{

/// @name Keys of a sprite and of its animations
///@{
constexpr const char* kFrames = "frames";
constexpr const char* kAnimations = "animations";
constexpr const char* kPeriod = "period";
constexpr const char* kDurations = "durations";
constexpr const char* kFlips = "flips";
constexpr const char* kLoop = "loop";
constexpr const char* kStream = "stream";
constexpr const char* kStepTable = "steps";
///@}

json::Object empty_animation()
{
   return {{kFrames, json::Array()}, {kDurations, json::Array()}};
}

/// An animation that shows the first frame.
json::Object first_frame(bool has_frames, int period)
{
   return {{kFrames, has_frames ? json::Array{0} : json::Array()}, {kPeriod, period}};
}

size_t count_of(const json::Object& sprite, const char* key)
{
   const json::Array* entries = sprite.array(key);
   return entries != nullptr ? entries->size() : 0;
}

Places places_from(size_t first, size_t count)
{
   Places places(count);
   std::iota(places.begin(), places.end(), first);
   return places;
}

/// The places in order, each once; throws DocumentError when a step is missing.
Places checked(Places places, size_t steps)
{
   std::ranges::sort(places);
   places.erase(std::ranges::unique(places).begin(), places.end());

   if (places.empty() || places.back() >= steps)
   {
      throw DocumentError("the animation has no such step");
   }

   return places;
}

void check_size(SpriteSize size)
{
   if (std::ranges::find(sprite_steps::sizes(), size) == sprite_steps::sizes().end())
   {
      throw DocumentError(message(size.text(), " is not a sprite size"));
   }
}

void check_count(const std::vector<SpriteStep>& steps)
{
   if (steps.size() > sprite_steps::kMaxSteps)
   {
      throw DocumentError(message("an animation has at most ", sprite_steps::kMaxSteps, " steps"));
   }
}

json::Array list(const std::vector<SpriteStep>& steps, int64_t SpriteStep::*field)
{
   json::Array values;
   std::ranges::for_each(steps, [&](const SpriteStep& step) { values.add(step.*field); });
   return values;
}

/// An animation for changing it; a sprite without any gets an empty one.
json::Object& edit_animation(json::Object& sprite, size_t animation)
{
   json::Array& all = sprite.array_or_new(kAnimations);

   if (all.empty())
   {
      all.add(empty_animation());
   }

   json::Object* found = animation < all.size() ? all.edit(animation).edit_object() : nullptr;

   if (found == nullptr)
   {
      throw DocumentError(message("the sprite has no animation ", animation));
   }

   return *found;
}

/// Writes steps in the shortest form: one period when all stay equally long, flips only when there are any.
void write(json::Object& sprite, size_t animation, const std::vector<SpriteStep>& steps)
{
   json::Object& changed = edit_animation(sprite, animation);
   changed.set(kFrames, list(steps, &SpriteStep::frame));
   changed.remove(kPeriod);
   changed.remove(kDurations);

   if (!steps.empty() && std::ranges::all_of(steps, [&](const SpriteStep& step)
   {
      return step.duration == steps.front().duration;
   }))
   {
      changed.set(kPeriod, steps.front().duration);
   }
   else
   {
      changed.set(kDurations, list(steps, &SpriteStep::duration));
   }

   if (std::ranges::any_of(steps, [](const SpriteStep& step) { return step.flips != 0; }))
   {
      changed.set(kFlips, list(steps, &SpriteStep::flips));
   }
   else
   {
      changed.remove(kFlips);
   }
}

void change_steps(Document& manifest, const std::string& key, size_t animation, const Places& places,
                  const std::function<void(SpriteStep&)>& change)
{
   json::Object& sprite = asset_list::edit(manifest, key);
   std::vector<SpriteStep> steps = sprite_steps::steps(sprite, animation);

   for (size_t place : places.empty() ? places : checked(places, steps.size()))
   {
      change(steps[place]);
   }

   write(sprite, animation, steps);
}

void drop_unused_frames(json::Object& sprite)
{
   std::set<int64_t> used;

   for (const json::Object* animation : sprite_steps::animations(sprite))
   {
      const json::Array* shown = animation->array(kFrames);

      for (const json::Value& frame : shown != nullptr ? *shown : json::Array())
      {
         if (const int64_t* number = frame.integer())
         {
            used.insert(*number);
         }
      }
   }

   json::Array frames = sprite.array(kFrames) != nullptr ? *sprite.array(kFrames) : json::Array();
   std::vector<int64_t> order(used.begin(), used.end());
   std::vector<int64_t> all(frames.size());
   std::iota(all.begin(), all.end(), 0);

   if (order == all)
   {
      return;
   }

   json::Array kept;

   for (int64_t frame : order)
   {
      if (frame >= 0 && frame < static_cast<int64_t>(frames.size()))
      {
         kept.add(frames[static_cast<size_t>(frame)]);
      }
   }

   sprite.set(kFrames, kept);
   json::Array* animations = sprite.edit_array(kAnimations);

   for (size_t i = 0; animations != nullptr && i < animations->size(); i++)
   {
      json::Object* animation = animations->edit(i).edit_object();

      if (animation == nullptr)
      {
         continue;
      }

      const json::Array* shown = animation->array(kFrames);
      json::Array numbered;

      for (const json::Value& frame : shown != nullptr ? *shown : json::Array())
      {
         if (const int64_t* number = frame.integer())
         {
            numbered.add(static_cast<int64_t>(std::ranges::find(order, *number) - order.begin()));
         }
      }

      animation->set(kFrames, numbered);
   }
}

/// Keeps an image for the next save.
/// @return its path from the manifest
std::string store(Document& manifest, const std::string& key, const std::string& stem, const PixelImage& image)
{
   std::string path = document_images::unique_path(manifest, "frames/" + slug(key), stem);
   manifest.add_image(path, image);
   return path;
}

} // namespace

void create(Document& manifest, const std::string& key, SpriteSize size, std::optional<size_t> index)
{
   check_size(size);
   asset_list::add(manifest, {{"key", key}, {"kind", "sprite"}, {"width", size.w}, {"height", size.h},
                              {"palette", sprites::kAutoPalette}, {kFrames, json::Array()},
                              {kAnimations, json::Array{empty_animation()}}}, index);
}

Places add_images(Document& manifest, const std::string& key, const std::vector<PixelImage>& images,
                  const Adding& adding)
{
   const json::Object& before = asset_list::get(manifest.data(), key);
   SpriteSize size = sprite_steps::size_of(before);
   size_t frames = count_of(before, kFrames);
   std::vector<SpriteStep> steps;

   if (frames > 0)
   {
      steps = sprite_steps::steps(before, adding.animation);
   }

   size_t first = std::min(adding.at.value_or(steps.size()), steps.size());
   std::vector<SpriteStep> added;

   for (size_t i = 0; i < images.size(); i++)
   {
      if (SpriteSize given = {images[i].w, images[i].h}; given != size)
      {
         throw DocumentError(message("image ", i, " is ", given.text(), ", the sprite is ", size.text()));
      }

      // The path is looked for while the frames so far are in the manifest, so no name is used twice.
      std::string stem = i < adding.names.size() ? adding.names[i] : message(slug(key), "_", frames);
      std::string path = store(manifest, key, stem, images[i]);
      asset_list::edit(manifest, key).array_or_new(kFrames).add(json::Object{{"image", path}});
      added.push_back({static_cast<int64_t>(frames++), adding.duration});
   }

   steps.insert(steps.begin() + static_cast<ptrdiff_t>(first), added.begin(), added.end());
   check_count(steps);
   write(asset_list::edit(manifest, key), adding.animation, steps);
   return places_from(first, added.size());
}

void replace_image(Document& manifest, const std::string& key, size_t frame, const PixelImage& image,
                   const std::string& stem)
{
   const json::Object& sprite = asset_list::get(manifest.data(), key);

   if (SpriteSize{image.w, image.h} != sprite_steps::size_of(sprite))
   {
      throw DocumentError("image does not match the sprite size");
   }

   std::string path = store(manifest, key, stem.empty() ? message(slug(key), "_", frame) : stem, image);

   if (frame >= count_of(sprite, kFrames))
   {
      throw DocumentError(message("the sprite has no frame ", frame));
   }

   asset_list::edit(manifest, key).edit_array(kFrames)->edit(frame) = json::Object{{"image", path}};
}

void set_durations(Document& manifest, const std::string& key, const Places& places, int duration, size_t animation)
{
   if (duration < 1 || duration > sprite_steps::kMaxDuration)
   {
      throw DocumentError(message("duration must be 1-", sprite_steps::kMaxDuration));
   }

   change_steps(manifest, key, animation, places, [&](SpriteStep& step) { step.duration = duration; });
}

void set_flips(Document& manifest, const std::string& key, const Places& places, int flips, size_t animation)
{
   if (flips < 0 || flips > sprites::kMaxFlip)
   {
      throw DocumentError(message("a step's flips are 0-", sprites::kMaxFlip, " (1 horizontal, 2 vertical)"));
   }

   change_steps(manifest, key, animation, places, [&](SpriteStep& step) { step.flips = flips; });
}

Places duplicate_steps(Document& manifest, const std::string& key, Places places, size_t animation)
{
   json::Object& sprite = asset_list::edit(manifest, key);
   std::vector<SpriteStep> steps = sprite_steps::steps(sprite, animation);
   places = checked(std::move(places), steps.size());
   std::vector<SpriteStep> copies;
   std::ranges::transform(places, std::back_inserter(copies), [&](size_t place) { return steps[place]; });
   size_t at = places.back() + 1;
   steps.insert(steps.begin() + static_cast<ptrdiff_t>(at), copies.begin(), copies.end());
   check_count(steps);
   write(sprite, animation, steps);
   return places_from(at, copies.size());
}

void remove_steps(Document& manifest, const std::string& key, const Places& places, size_t animation)
{
   json::Object& sprite = asset_list::edit(manifest, key);
   std::vector<SpriteStep> steps = sprite_steps::steps(sprite, animation);
   std::vector<SpriteStep> kept;

   for (size_t i = 0; i < steps.size(); i++)
   {
      if (std::ranges::find(places, i) == places.end())
      {
         kept.push_back(steps[i]);
      }
   }

   write(sprite, animation, kept);
   drop_unused_frames(sprite);
}

Places move_steps(Document& manifest, const std::string& key, Places places, int delta, size_t animation)
{
   json::Object& sprite = asset_list::edit(manifest, key);
   std::vector<SpriteStep> steps = sprite_steps::steps(sprite, animation);
   places = checked(std::move(places), steps.size());
   std::vector<SpriteStep> moved;
   std::vector<SpriteStep> rest;

   for (size_t i = 0; i < steps.size(); i++)
   {
      (std::ranges::binary_search(places, i) ? moved : rest).push_back(steps[i]);
   }

   auto at = std::clamp<ptrdiff_t>(static_cast<ptrdiff_t>(places.front()) + delta, 0,
                                   static_cast<ptrdiff_t>(rest.size()));
   rest.insert(rest.begin() + at, moved.begin(), moved.end());
   write(sprite, animation, rest);
   return places_from(static_cast<size_t>(at), moved.size());
}

void set_loop(Document& manifest, const std::string& key, bool loops, size_t animation)
{
   json::Object& changed = edit_animation(asset_list::edit(manifest, key), animation);

   if (loops)
   {
      changed.remove(kLoop);
   }
   else
   {
      changed.set(kLoop, false);
   }
}

size_t add_animation(Document& manifest, const std::string& key, std::optional<size_t> copied)
{
   json::Object& sprite = asset_list::edit(manifest, key);
   bool has_frames = count_of(sprite, kFrames) > 0;

   // Without animations the compiler plays the first frame: that one is written out first.
   if (count_of(sprite, kAnimations) == 0)
   {
      sprite.set(kAnimations, json::Array{first_frame(has_frames, 1)});
   }

   json::Array& all = *sprite.edit_array(kAnimations);
   json::Value added = first_frame(has_frames, sprite_steps::kDefaultDuration);

   if (copied && *copied < all.size())
   {
      added = all[*copied];
   }

   all.add(added);
   return all.size() - 1;
}

void remove_animation(Document& manifest, const std::string& key, size_t animation)
{
   json::Object& sprite = asset_list::edit(manifest, key);

   if (count_of(sprite, kAnimations) <= 1)
   {
      throw DocumentError("a sprite needs at least one animation");
   }

   if (animation >= count_of(sprite, kAnimations))
   {
      throw DocumentError(message("the sprite has no animation ", animation));
   }

   sprite.edit_array(kAnimations)->remove_at(animation);
   drop_unused_frames(sprite);
}

void set_stream(Document& manifest, const std::string& key, bool is_on)
{
   json::Object& sprite = asset_list::edit(manifest, key);

   if (is_on)
   {
      sprite.set(kStream, true);
   }
   else
   {
      sprite.remove(kStream);
   }
}

void set_step_table(Document& manifest, const std::string& key, const std::optional<std::vector<int>>& table)
{
   json::Object& sprite = asset_list::edit(manifest, key);

   if (!table)
   {
      sprite.remove(kStepTable);
      return;
   }

   if (table->size() != sprites::kStepEntries || std::ranges::any_of(*table, [](int animation)
   {
      return animation < 0 || animation > sprites::kMaxAnimationFrames;
   }))
   {
      throw DocumentError(message("a step table has ", sprites::kStepEntries, " animation entries, 0-",
                                  sprites::kMaxAnimationFrames));
   }

   sprite.set(kStepTable, json::Array(std::vector<json::Value>(table->begin(), table->end())));
}

size_t sheet_frame_count(const std::filesystem::path& path, SpriteSize size)
{
   IndexedImage sheet;

   try
   {
      sheet = png::read_indices(path);
   }
   catch (const StudioError& e)
   {
      throw DocumentError(e.what());
   }

   if (sheet.w % size.w != 0 || sheet.h % size.h != 0)
   {
      throw DocumentError(message(path.filename().string(), " is ", sheet.w, "x", sheet.h, ", not a sheet of ",
                                  size.text(), " frames"));
   }

   return static_cast<size_t>(sheet.w / size.w * (sheet.h / size.h));
}

Places add_sheet_frames(Document& manifest, const std::string& key, const std::filesystem::path& source,
                        size_t animation, int duration)
{
   const json::Object& before = asset_list::get(manifest.data(), key);

   if (before.get("palette").is(sprites::kAutoPalette))
   {
      throw DocumentError("indexed frames keep their palette indices: give the sprite a palette of its own first");
   }

   size_t count = sheet_frame_count(source, sprite_steps::size_of(before));
   std::string relative = document_images::unique_path(manifest, "frames/" + slug(key), source.stem().string());
   copy_whole_file(source, manifest.path().parent_path() / relative);

   json::Object& sprite = asset_list::edit(manifest, key);
   json::Array& frames = sprite.array_or_new(kFrames);
   std::vector<SpriteStep> steps;

   if (!frames.empty())
   {
      steps = sprite_steps::steps(sprite, animation);
   }

   size_t first = steps.size();

   for (size_t i = 0; i < count; i++)
   {
      steps.push_back({static_cast<int64_t>(frames.size()), duration});
      frames.add(json::Object{{"image", relative}, {"frame", static_cast<int64_t>(i)}, {"indexed", true}});
   }

   check_count(steps);
   write(sprite, animation, steps);
   return places_from(first, count);
}

void resize(Document& manifest, const std::string& key, SpriteSize size)
{
   check_size(size);
   const json::Object& before = asset_list::get(manifest.data(), key);
   std::vector<std::string> images;

   for (const json::Object* frame : before.objects(kFrames))
   {
      if (frame->get("indexed").is_truthy())
      {
         throw DocumentError("a sprite of indexed sheet frames keeps its size (its sheet's frames are that size)");
      }
   }

   for (size_t i = 0; i < count_of(before, kFrames); i++)
   {
      const json::Object* frame = (*before.array(kFrames))[i].object();
      images.push_back(frame != nullptr ? frame->text_or("image", "") : "");
   }

   json::Object& sprite = asset_list::edit(manifest, key);
   sprite.set("width", size.w);
   sprite.set("height", size.h);

   for (size_t i = 0; i < images.size(); i++)
   {
      if (std::optional<PixelImage> image = images[i].empty() ? std::nullopt
                                                              : document_images::read(manifest, images[i]))
      {
         replace_image(manifest, key, i, image_fit::center(*image, size.w, size.h),
                       std::filesystem::path(images[i]).stem().string());
      }
   }
}

std::string slug(const std::string& key, const std::string& missing)
{
   size_t colon = key.find(':');
   std::string name = trimmed(colon == std::string::npos ? key : key.substr(colon + 1));
   std::ranges::transform(name, name.begin(), [](char c)
   {
      return c == ' ' ? '_' : c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c;
   });
   return name.empty() ? missing : name;
}

} // namespace jasper::sprite_edits
