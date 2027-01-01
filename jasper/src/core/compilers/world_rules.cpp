/// @file
/// See world_rules.h.
#include "compilers/world_rules.h"

#include <algorithm>

#include "compilers/manifests.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/map_format.h"

namespace jasper
{

MapFieldRules MapFieldRules::read(const json::Object& map, const std::vector<std::string>& tags, int darkest,
                                  const std::string& where)
{
   MapFieldRules rules{};
   rules.darkness = manifests::integer(map.get("darkness", 0), 0, darkest, where + " darkness");
   json::Value given = map.get("tags", json::Array());
   bool are_tags = given.array() != nullptr && distinct(given.array()->texts()).size() == given.array()->size();

   for (size_t i = 0; are_tags && i < given.array()->size(); i++)
   {
      int tag = manifests::place_in(tags, (*given.array())[i]);
      are_tags = tag >= 0;
      rules.tags |= are_tags ? 1 << tag : 0;
   }

   if (!are_tags)
   {
      manifests::refuse(where, ": tags lists the world's map_tags (", manifests::declared(tags),
                        "), each once");
   }

   rules.is_escape_point = manifests::flag(map, "escape_point", where);
   return rules;
}

void MapFieldRules::check_kind(const json::Object& map, const std::vector<std::string>& kinds,
                               const std::string& where)
{
   const json::Value& kind = map.get("kind");

   if (!kind.is_null() && manifests::place_in(kinds, kind) < 0)
   {
      manifests::refuse(where, ": kind ", json::repr(kind), " is not one of the world's map_kinds (",
                        manifests::declared(kinds), ")");
   }
}

namespace world_rules
{

namespace
{

constexpr size_t kMaxMapKinds = 254;
constexpr size_t kMaxObjectKinds = 254;

const manifests::Keys kDarknessLevelKeys = {"lit", "brightness"};
const manifests::Keys kFadeKeys = {"from", "to", "out", "in"};

std::vector<std::string> name_list(const json::Object& world, std::string_view key, size_t most)
{
   json::Value value = world.get(key, json::Array());
   const json::Array* listed = value.array();

   if (listed == nullptr || listed->size() > most || distinct(listed->texts()).size() != listed->size() ||
       listed->contains(""))
   {
      throw ManifestError(message("world: ", key, " must be a list of at most ", most, " distinct names"));
   }

   return listed->texts();
}

/// The kind a side of a fade rule names.
int side_of(const json::Object& rule, std::string_view side, const std::vector<std::string>& kinds,
            const std::string& where)
{
   const json::Value& given = rule.get(side);

   if (given.is_null())
   {
      return FadeRule::kAnyMapKind;
   }

   int index = given.text() != nullptr ? index_of(kinds, *given.text()) : -1;

   if (index < 0)
   {
      throw ManifestError(message(where, ": ", side, " ", json::repr(given), " is not one of the world's map_kinds"));
   }

   return index + 1;
}

bool is_white(const json::Object& rule, std::string_view side, const std::string& where)
{
   json::Value given = rule.get(side, FadeRule::kColors.front());

   for (std::string_view color : FadeRule::kColors)
   {
      if (given.is(color))
      {
         return color != FadeRule::kColors.front();
      }
   }

   throw ManifestError(message(where, ": ", side, " must be one of black, white"));
}

FadeRule read_fade(const json::Value& value, const std::vector<std::string>& kinds, const std::string& where)
{
   const json::Object* rule = value.object();

   if (rule == nullptr ||
       !std::ranges::all_of(rule->keys(), [](const std::string& key) { return kFadeKeys.contains(key); }))
   {
      throw ManifestError(message(where, ": an object with ", join({kFadeKeys.begin(), kFadeKeys.end()}, ", ")));
   }

   return {side_of(*rule, "from", kinds, where), side_of(*rule, "to", kinds, where), is_white(*rule, "out", where),
           is_white(*rule, "in", where),
           message(json::words(rule->get("from", "any")), " -> ", json::words(rule->get("to", "any")))};
}

} // namespace

WorldRules read(const json::Object& world)
{
   WorldRules rules;

   for (const json::Object* behavior : world.objects("behaviors"))
   {
      rules.behaviors.push_back(behavior->text_or("name", "?"));
   }

   if (rules.behaviors.empty())
   {
      rules.behaviors.emplace_back(kDefaultBehavior);
   }

   rules.darkest = static_cast<int>(darkness_levels(world).size());
   rules.tags = map_tags(world);
   rules.kinds = map_kinds(world);
   return rules;
}

std::vector<std::string> map_kinds(const json::Object& world)
{
   return name_list(world, "map_kinds", kMaxMapKinds);
}

std::vector<std::string> map_tags(const json::Object& world)
{
   return name_list(world, "map_tags", kMaxMapTags);
}

std::vector<std::string> object_kinds(const json::Object& world)
{
   return name_list(world, "object_kinds", kMaxObjectKinds);
}

std::vector<DarknessLevel> darkness_levels(const json::Object& world)
{
   if (!world.contains("darkness_levels"))
   {
      return {kDefaultDarkness.begin(), kDefaultDarkness.end()};
   }

   const json::Array* listed = world.array("darkness_levels");

   if (listed == nullptr || listed->size() > static_cast<size_t>(kMaxDarkness))
   {
      throw ManifestError(message("world: darkness_levels must be a list of at most ", kMaxDarkness, " levels"));
   }

   std::vector<DarknessLevel> levels;

   for (const json::Value& value : *listed)
   {
      std::string at = message("world darkness level ", levels.size() + 1);
      json::Value stripped = manifests::strip(value);
      const json::Object& level = manifests::check_keys(stripped, kDarknessLevelKeys, at);
      int lit = manifests::integer(level.get("lit"), 0, kMaxLitHalf, at + " lit");
      levels.push_back({lit, manifests::integer(level.get("brightness"), 0, kMaxBrightness, at + " brightness")});
   }

   return levels;
}

std::vector<FadeRule> fade_rules(const json::Object& world)
{
   return read_fades(world.get("fade_rules", json::Array()), map_kinds(world), "world fade rule");
}

std::vector<FadeRule> read_fades(const json::Value& value, const std::vector<std::string>& kinds,
                                 const std::string& place)
{
   const json::Array* listed = value.array();

   if (listed == nullptr || listed->size() > static_cast<size_t>(FadeRule::kMaxRules))
   {
      throw ManifestError(message("world: fade_rules must be a list of at most ", FadeRule::kMaxRules, " rules"));
   }

   std::vector<FadeRule> rules;

   for (const json::Value& rule : *listed)
   {
      rules.push_back(read_fade(rule, kinds, message(place, " ", rules.size())));
   }

   return rules;
}

} // namespace world_rules

} // namespace jasper
