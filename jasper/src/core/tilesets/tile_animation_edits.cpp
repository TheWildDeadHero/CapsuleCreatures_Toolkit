/// @file
/// See tile_animation_edits.h.
#include "tilesets/tile_animation_edits.h"

#include <algorithm>

#include "compilers/tileset_rules.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "tilesets/fixed_tileset_edits.h"
#include "tilesets/tileset_edits.h"
#include "worlds/map_format.h"

namespace jasper::tile_animations
{

namespace
{

using namespace tileset_compiler;
using tileset_edits::whole;

constexpr std::string_view kAnimations = "animations";
constexpr std::string_view kKeep = "keep";
constexpr std::string_view kTiles = "tiles";
constexpr std::string_view kAt = "at";

/// Refuses keys that are not known.
/// @param what  what has them, e.g. "target 1"
void check_keys(const json::Object& given, const manifests::Keys& keys, const std::string& what)
{
   std::vector<std::string> unknown = given.keys();
   std::erase_if(unknown, [&](const std::string& key) { return keys.contains(key); });

   if (!unknown.empty())
   {
      std::ranges::sort(unknown);
      throw DocumentError(message(what, " has no ", join(unknown, ", "), " (keys: ",
                                  join({keys.begin(), keys.end()}, ", "), ")"));
   }
}

bool names_sheet(const json::Object& tileset, const json::Value& value)
{
   return value.text() != nullptr && contains(tileset_edits::names(tileset, "sheets"), *value.text());
}

void check(const json::Object& tileset, const json::Object& animation)
{
   check_keys(animation, tile_key(tileset) == kAt ? kFixedAnimationKeys : kAnimationKeys,
              "an animation of this tileset");
   int64_t period = whole(period_of(animation), 1, kMaxAnimationPeriod, "period");
   whole(animation.get("count", 1), 1, kMaxAnimationTiles, "count");

   if (!animation.get("phase").is_null())
   {
      whole(animation.get("phase"), 0, period - 1, "phase (frames into the period)");
   }

   if (animation.contains(kAt))
   {
      whole(animation.get(kAt), 0, kMaxTiles - 1, "at (first tile, counted from the placement's)");
   }

   if (animation.get("from_sheet", false).flag() == nullptr)
   {
      throw DocumentError("from_sheet is true or false");
   }

   json::Value word = animation.get("on_shift", kKeep);

   if (std::ranges::none_of(kOnShift, [&](const ShiftRule& rule) { return word.is(rule.word); }))
   {
      std::vector<std::string> words;
      std::ranges::transform(kOnShift, std::back_inserter(words),
                             [](const ShiftRule& rule) { return std::string(rule.word); });
      throw DocumentError("on_shift is one of " + join(words, ", "));
   }

   const json::Value& frames = animation.get("frames");

   if (!frames.is_null() && !names_sheet(tileset, frames))
   {
      throw DocumentError(message("frames names a sheet of this tileset, not ", json::repr(frames)));
   }
}

void check_targets(const json::Object& tileset, const json::Object& animation, const std::vector<json::Object>& targets)
{
   constexpr size_t kMost = kMaxAnimationTargets + 1;

   if (targets.empty() || targets.size() > kMost)
   {
      throw DocumentError(message("an animation has 1-", kMost, " targets"));
   }

   std::string_view key = tile_key(tileset);
   json::Value given = period_of(animation);
   const int64_t* stated = given.integer();
   int64_t period = stated != nullptr ? *stated : kDefaultAnimationPeriod;

   for (size_t k = 0; k < targets.size(); k++)
   {
      const json::Object& target = targets[k];
      std::string what = message("target ", k);
      check_keys(target, key == kAt ? kFixedTargetKeys : kTargetKeys, what);

      if (!target.contains(key))
      {
         throw DocumentError(message(what, " names its first tile (", json::repr(key), ")"));
      }

      whole(target.get("offset", 0), 0, kMaxAnimationFrames - 1, what + " offset (a frame index)");

      if (!target.get("phase").is_null())
      {
         whole(target.get("phase"), 0, period - 1, what + " phase (frames into the period)");
      }
   }
}

size_t known_index(const json::Object& tileset, int index)
{
   if (index < 0 || index >= static_cast<int>(all(tileset).size()))
   {
      throw DocumentError(message("no animation ", index));
   }

   return static_cast<size_t>(index);
}

const json::Object& one(const json::Object& tileset, int index)
{
   return *all(tileset)[known_index(tileset, index)];
}

json::Object& edit_one(json::Object& tileset, int index)
{
   size_t known = known_index(tileset, index);
   return *tileset.edit_array(kAnimations)->edit(known).edit_object();
}

std::vector<json::Object> copies(const std::vector<const json::Object*>& targets)
{
   std::vector<json::Object> made;

   for (const json::Object* target : targets)
   {
      made.push_back(*target);
   }

   return made;
}

} // namespace

std::string_view tile_key(const json::Object& tileset)
{
   return fixed_tileset::place_of(tileset) == nullptr ? kTiles : kAt;
}

std::vector<const json::Object*> all(const json::Object& tileset)
{
   const json::Array* listed = tileset.array(kAnimations);
   return listed != nullptr ? listed->objects() : std::vector<const json::Object*>();
}

json::Value period_of(const json::Object& animation)
{
   return animation.get("period", kDefaultAnimationPeriod);
}

void add(json::Object& tileset, const std::string& name, const std::string& frames, const std::string& first)
{
   bool is_placed = tile_key(tileset) == kAt;
   json::Object made = {{"name", name}, {"frames", frames},
                        {std::string(tile_key(tileset)), is_placed ? json::Value(0) : json::Value(first)}};
   check(tileset, made);
   tileset.array_or_new(kAnimations).add(std::move(made));
}

void set(json::Object& tileset, int index, const Fields& fields)
{
   json::Object changed = one(tileset, index);

   for (const auto& [key, value] : fields)
   {
      if (value.is_null())
      {
         changed.remove(key);
      }
      else
      {
         changed.set(key, value);
      }
   }

   if (changed.get("from_sheet") == json::Value(false))
   {
      changed.remove("from_sheet");
   }

   if (changed.get("on_shift").is(kKeep))
   {
      changed.remove("on_shift");
   }

   check(tileset, changed);
   edit_one(tileset, index) = std::move(changed);
}

void remove(json::Object& tileset, int index)
{
   size_t known = known_index(tileset, index);
   json::Array& listed = tileset.array_or_new(kAnimations);
   listed.remove_at(known);

   if (listed.empty())
   {
      tileset.remove(kAnimations);
   }
}

// -- targets ----------------------------------------------------------------------------------------------------------

std::vector<const json::Object*> targets_of(const json::Object& animation)
{
   const json::Array* listed = animation.array("targets");
   return listed != nullptr ? listed->objects() : std::vector<const json::Object*>();
}

void set_targets(json::Object& tileset, int index, const std::vector<json::Object>& targets)
{
   json::Object changed = one(tileset, index);
   std::vector<json::Object> clean;

   for (const json::Object& target : targets)
   {
      json::Object kept;

      for (const auto& [key, value] : target)
      {
         if (!value.is_null() && !(key == "offset" && value == json::Value(0)))
         {
            kept.set(key, value);
         }
      }

      clean.push_back(std::move(kept));
   }

   check_targets(tileset, changed, clean);
   changed.remove(tile_key(tileset));
   changed.remove("phase");
   changed.set("targets", json::Array(std::vector<json::Value>(clean.begin(), clean.end())));
   check(tileset, changed);
   edit_one(tileset, index) = std::move(changed);
}

void drop_targets(json::Object& tileset, int index)
{
   json::Object changed = one(tileset, index);
   std::vector<json::Object> targets = copies(targets_of(changed));

   if (targets.empty())
   {
      return;
   }

   const json::Object& first = targets.front();

   if (first.integer("offset", 0) != 0)
   {
      throw DocumentError("the first target shows the frames from another offset; keep the targets form");
   }

   std::string_view key = tile_key(tileset);
   changed.remove("targets");
   changed.set(key, first.get(key));

   if (!first.get("phase").is_null())
   {
      changed.set("phase", first.get("phase"));
   }

   check(tileset, changed);
   edit_one(tileset, index) = std::move(changed);
}

void use_targets(json::Object& tileset, int index)
{
   const json::Object& animation = one(tileset, index);

   if (targets_of(animation).empty())
   {
      std::string_view key = tile_key(tileset);
      json::Value first = animation.get(key, key == kAt ? json::Value(0) : json::Value());
      json::Object target = {{std::string(key), first}, {"phase", animation.get("phase")}};
      set_targets(tileset, index, {target});
   }
}

void add_target(json::Object& tileset, int index, const json::Value& first)
{
   use_targets(tileset, index);
   std::vector<json::Object> targets = copies(targets_of(one(tileset, index)));
   targets.push_back({{std::string(tile_key(tileset)), first}});
   set_targets(tileset, index, targets);
}

void remove_target(json::Object& tileset, int index, int target)
{
   std::vector<json::Object> left = copies(targets_of(one(tileset, index)));

   if (left.size() == 1)
   {
      throw DocumentError("an animation keeps one target");
   }

   if (target < 0 || target >= static_cast<int>(left.size()))
   {
      throw DocumentError(message("no target ", target));
   }

   left.erase(left.begin() + target);
   set_targets(tileset, index, left);

   if (left.size() == 1 && left.front().integer("offset", 0) == 0)
   {
      drop_targets(tileset, index);
   }
}

json::Value next_range(const json::Object& tileset, const json::Object& animation)
{
   std::string_view key = tile_key(tileset);
   std::vector<const json::Object*> targets = targets_of(animation);
   json::Value last = targets.empty() ? animation.get(key) : targets.back()->get(key);
   auto count = static_cast<int>(animation.integer("count", 1));

   if (key == kAt)
   {
      return (last.integer() != nullptr ? *last.integer() : 0) + count;
   }

   std::optional<TileRef> ref = tileset_edits::parse(last);
   return ref ? json::Value(tileset_edits::text_of({ref->sheet, ref->index + count, 0})) : last;
}

} // namespace jasper::tile_animations
