/// @file
/// See object_compiler.h. The fields of one object or page are in object_fields.cpp.
#include "compilers/object_compiler.h"

#include <algorithm>
#include <set>

#include "compilers/object_fields.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

using manifests::refuse;

namespace
{

using namespace object_format;

constexpr size_t kMaxPages = 0xFFFF;
constexpr size_t kMaxObjectPages = 254;
constexpr int kMaxParallel = 4;
constexpr int kMaxSelfBits = 0xFFFE;

/// @name Elevations that meet every other
///@{
constexpr int kAnyElevation = 0;
constexpr int kEveryElevation = 15;
///@}

/// The triggers that run a script on their own; the second is the last of the list.
constexpr int kAutorun = 3;
constexpr int kParallel = 4;

const manifests::Keys kObjectKeys = {
   "name", "at", "elevation", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options",
   "script", "trigger", "flag", "self_switches", "spotter", "pages", "kind", "movement_args"};
const manifests::Keys kSpotterKeys = {"sight", "until", "pair"};
const manifests::Keys kPageKeys = {
   "when", "sprite", "facing", "movement", "range", "route", "speed", "frequency", "options", "script", "trigger",
   "hidden", "movement_args"};
const manifests::Keys kWhenKeys = {"flag", "var", "value", "equal", "self"};

/// An object as its map gives it, its names not looked up yet.
struct Source
{
   json::Object fields;
   std::string name;
   Cell cell;
   std::string place;
   bool is_stacked;
};

std::vector<Source> read_map(const std::string& name, const json::Object& map)
{
   std::string where = message("map ", json::repr(name));
   json::Array listed = manifests::list(map, "objects", where + ": objects must be a list");
   bool is_stacked = manifests::flag(map, "stacked_objects", where);

   // With an object view, objects appear near the player and more of them fit.
   bool has_view = !map.get("object_view").is_null();
   int most = has_view ? kMaxViewObjects : kMaxObjects;

   if (listed.size() > static_cast<size_t>(most))
   {
      refuse(where, ": ", listed.size(), " objects; at most ", most,
             has_view ? "" : " (sprite slots 1-15; an object_view allows 64)");
   }

   std::set<std::string> seen;
   std::vector<Source> sources;

   for (const json::Value& value : listed)
   {
      std::string place = message(where, " object ", sources.size());
      const json::Object& fields = manifests::check_keys(value, kObjectKeys, place);
      const std::string* own = fields.text("name");

      if (own == nullptr || !is_plain_identifier(*own))
      {
         refuse(place, ": needs a name that is an identifier");
      }

      if (!seen.insert(*own).second)
      {
         refuse(place, ": another object is named ", json::repr(*own));
      }

      std::string named_place = message(where, " object ", json::repr(*own));
      sources.push_back({fields, *own, event_format::read_cell(fields, named_place), named_place, is_stacked});
   }

   return sources;
}

void check_running(int trigger, int script, const std::string& place)
{
   bool runs = trigger == kAutorun || trigger == kParallel;

   if (runs && script == kNone)
   {
      refuse(place, ": ", triggers()[static_cast<size_t>(trigger)], " objects need a script");
   }
}

/// Whether an object's or page's script uses self switches.
bool uses_self(const json::Object& fields, const WorldNames& names)
{
   const std::string* script = fields.text("script");
   return script != nullptr && names.self_scripts.contains(*script);
}

/// Compiles the objects of a world's maps, one map after another.
class Compiler
{
public:
   Compiler(const WorldNames& names, const std::vector<std::string>& kinds, const std::vector<std::string>& vehicles)
      : names_(names), kinds_(kinds), vehicles_(vehicles)
   {
   }

   MapObjects compile_map(const std::string& name, const std::vector<Source>& sources, const EventGround& ground)
   {
      MapObjects result;
      ObjectFields fields(names_, vehicles_, result.routes);
      int parallel = 0;

      for (const Source& source : sources)
      {
         int elevation = place_object(source, result.objects, ground);
         ObjectRecord object = compile_object(source, elevation, fields);
         object.first_page = static_cast<int>(result.pages.size());
         bool is_parallel = compile_pages(source, object, fields, result.pages) || object.trigger == kParallel;
         object.page_count = static_cast<int>(result.pages.size()) - object.first_page;
         parallel += is_parallel ? 1 : 0;

         if (parallel > kMaxParallel)
         {
            refuse(source.place, ": map ", json::repr(name), " has more than ", kMaxParallel,
                   " objects that can be parallel (overworld::kMaxParallel)");
         }

         if (result.pages.size() > kMaxPages)
         {
            refuse("map ", json::repr(name), ": ", result.pages.size(), " object pages; at most ", kMaxPages);
         }

         give_self_switches(object);
         result.objects.push_back(object);
      }

      return result;
   }

   /// Self switches given out so far, in the whole world.
   int self_bits() const
   {
      return self_bits_;
   }

private:
   /// Checks where an object stands among those before it.
   /// @return its elevation
   static int place_object(const Source& source, const std::vector<ObjectRecord>& others, const EventGround& ground)
   {
      const auto& [fields, name, cell, place, is_stacked] = source;

      if (!ground.allows(cell))
      {
         bool is_inside = std::ranges::find(ground.chunks(), chunk_of(cell)) != ground.chunks().end();
         refuse(place, ": cell ", cell.x, ",", cell.y, " is ", is_inside ? "not painted" : "outside the map's chunks");
      }

      int elevation = manifests::integer(fields.get("elevation", 0), 0, event_format::kMaxElevation,
                                         place + " elevation");

      // Levels meet when they are equal, or one of them is every level.
      auto is_everywhere = [](int level) { return level == kAnyElevation || level == kEveryElevation; };

      for (const ObjectRecord& other : others)
      {
         bool meets = other.elevation == elevation || is_everywhere(other.elevation) || is_everywhere(elevation);

         if (!is_stacked && other.cell == cell && meets)
         {
            refuse(place, ": object ", json::repr(other.name), " stands on ", cell.x, ",", cell.y,
                   " on a level that meets this one");
         }
      }

      return elevation;
   }

   ObjectRecord compile_object(const Source& source, int elevation, ObjectFields& reader) const
   {
      const json::Object& fields = source.fields;
      const std::string& place = source.place;
      ObjectRecord object;
      object.name = source.name;
      object.cell = source.cell;
      object.elevation = elevation;
      object.sprite = ObjectFields::sprite(fields.get("sprite"), place);
      object.facing = ObjectFields::facing(fields.get("facing", "down"), place + " facing");
      object.movement = reader.movement(fields, place, ObjectMovement());
      object.motion = ObjectFields::motion(fields, place);
      object.options = ObjectFields::options(fields.get("options", json::Object()), place);
      object.trigger = ObjectFields::trigger(fields.get("trigger", triggers()[0]), place + " trigger");
      object.script = fields.contains("script") ? names_.script(fields.get("script"), place + " script") : kNone;
      check_running(object.trigger, object.script, place);
      object.flag = fields.contains("flag") ? names_.flag(fields.get("flag"), place + " flag") : kNone;

      if (fields.contains("kind"))
      {
         object.kind = manifests::place_in(kinds_, fields.get("kind")) + 1;

         if (object.kind == 0)
         {
            refuse(place, ": kind must be one of the world's object_kinds (",
                   manifests::declared(kinds_), "), got ", json::repr(fields.get("kind")));
         }
      }

      if (fields.contains("spotter"))
      {
         read_spotter(fields.get("spotter"), place, object);
      }

      // A base of 0 marks that the object uses self switches; give_self_switches() puts the real one in.
      bool has_self = manifests::flag(fields, "self_switches", place);
      object.self_base = has_self || uses_self(fields, names_) ? 0 : kNoSelf;
      return object;
   }

   void read_spotter(const json::Value& value, const std::string& place, ObjectRecord& object) const
   {
      std::string at = place + " spotter";
      const json::Object& spotter = manifests::check_keys(value, kSpotterKeys, at);
      object.sight = manifests::integer(spotter.get("sight"), 1, kMaxSight, at + " sight");

      if (!spotter.contains("until"))
      {
         refuse(place, ": a spotter needs its until flag (its sight stays on until the flag is set, so without one it "
                       "would spot the player again and again)");
      }

      object.until = names_.flag(spotter.get("until"), at + " until");
      json::Value pair = spotter.get("pair", false);

      if (pair.flag() == nullptr)
      {
         refuse(place, ": spotter pair must be true or false");
      }

      object.is_pair = *pair.flag();

      if (object.script == kNone)
      {
         refuse(place, ": a spotter needs a script (it runs when the spotter sees the player)");
      }
   }

   void give_self_switches(ObjectRecord& object)
   {
      if (object.self_base == kNoSelf)
      {
         return;
      }

      object.self_base = self_bits_;
      self_bits_ += static_cast<int>(self_switches().size());

      if (self_bits_ > kMaxSelfBits)
      {
         refuse("too many objects with self switches in the world");
      }
   }

   // -- pages ---------------------------------------------------------------------------------------------------------

   /// Compiles an object's pages.
   /// @return whether one of them makes it parallel
   bool compile_pages(const Source& source, ObjectRecord& object, ObjectFields& reader,
                      std::vector<ObjectPage>& result) const
   {
      json::Value given = source.fields.get("pages", json::Array());

      if (given.array() == nullptr || given.array()->size() > kMaxObjectPages)
      {
         refuse(source.place, ": pages must be a list of at most ", kMaxObjectPages);
      }

      bool is_parallel = false;

      for (size_t i = 0; i < given.array()->size(); i++)
      {
         std::string place = message(source.place, " page ", i + 1);
         const json::Object& fields = manifests::check_keys((*given.array())[i], kPageKeys, place);
         ObjectPage page = compile_page(fields, place, object.movement, reader);
         bool is_hidden = page.replaces(ObjectPage::kHidden);
         result.push_back(page);

         if (page.self_mask != 0 || (!is_hidden && uses_self(fields, names_)))
         {
            object.self_base = 0;
         }

         if (!is_hidden)
         {
            check_running(page.replaces(ObjectPage::kTrigger) ? page.trigger : object.trigger,
                          page.replaces(ObjectPage::kScript) ? page.script : object.script, place);
         }

         is_parallel = is_parallel || (page.replaces(ObjectPage::kTrigger) && page.trigger == kParallel);
      }

      return is_parallel;
   }

   ObjectPage compile_page(const json::Object& fields, const std::string& place, const ObjectMovement& base,
                           ObjectFields& reader) const
   {
      ObjectPage page = read_conditions(fields.get("when"), place);

      if (manifests::flag(fields, "hidden", place))
      {
         check_hidden(fields, place);
         page.fields = ObjectPage::kHidden;
         return page;
      }

      if (fields.contains("sprite"))
      {
         page.sprite = ObjectFields::sprite(fields.get("sprite"), place);
         page.fields |= ObjectPage::kSprite;
      }

      if (fields.contains("script"))
      {
         page.script = names_.script(fields.get("script"), place + " script");
         page.fields |= ObjectPage::kScript;
      }

      read_page_movement(fields, place, base, reader, page);

      if (fields.contains("facing"))
      {
         page.facing = ObjectFields::facing(fields.get("facing"), place + " facing");
         page.fields |= ObjectPage::kFacing;
      }

      if (fields.contains("trigger"))
      {
         page.trigger = ObjectFields::trigger(fields.get("trigger"), place + " trigger");
         page.fields |= ObjectPage::kTrigger;
      }

      if (fields.contains("speed") || fields.contains("frequency"))
      {
         page.motion = ObjectFields::motion(fields, place);
         page.fields |= ObjectPage::kMotion;
      }

      if (fields.contains("options"))
      {
         page.options = ObjectFields::options(fields.get("options"), place);
         page.fields |= ObjectPage::kOptions;
      }

      if (page.fields == 0)
      {
         refuse(place, ": changes nothing (give a field to replace, or hidden)");
      }

      return page;
   }

   static void read_page_movement(const json::Object& fields, const std::string& place, const ObjectMovement& base,
                                  ObjectFields& reader, ObjectPage& page)
   {
      bool has_movement = fields.contains("movement");

      if (!has_movement && !fields.contains("range") && !fields.contains("route") && !fields.contains("movement_args"))
      {
         return;
      }

      json::Object source = fields;

      // A route alone means the movement that follows it.
      if (fields.contains("route") && !has_movement)
      {
         source.set("movement", kCustom);
      }

      page.movement = reader.movement(source, place, base);
      page.fields |= ObjectPage::kMovement;
   }

   static void check_hidden(const json::Object& fields, const std::string& place)
   {
      std::vector<std::string> extra = fields.keys();
      std::erase_if(extra, [](const std::string& key) { return key == "when" || key == "hidden"; });
      std::ranges::sort(extra);

      if (!extra.empty())
      {
         refuse(place, ": a hidden page sets nothing else (", join(extra, ", "), ")");
      }
   }

   ObjectPage read_conditions(const json::Value& value, const std::string& place) const
   {
      if (value.is_null())
      {
         refuse(place, ": needs conditions (\"when\"); the object's own fields are the page without any");
      }

      std::string at = place + " when";
      const json::Object& when = manifests::check_keys(value, kWhenKeys, at);
      ObjectPage page;

      if (when.contains("flag"))
      {
         page.flag = names_.flag(when.get("flag"), at + " flag");
      }

      if (when.contains("var"))
      {
         read_variable(when, at, page);
      }
      else if (when.contains("value") || when.contains("equal"))
      {
         refuse(at, ": value and equal need var");
      }

      json::Value given = when.get("self", json::Array());
      json::Value letters = given.text() != nullptr ? json::Value(json::Array{given}) : given;

      for (size_t i = 0; letters.array() == nullptr || i < letters.array()->size(); i++)
      {
         int bit = letters.array() != nullptr ? manifests::place_in(self_switches(), (*letters.array())[i]) : -1;

         if (bit < 0)
         {
            refuse(at, ": self takes A, B, C or D (or a list of them)");
         }

         page.self_mask |= 1 << bit;
      }

      if (page.flag == kNone && page.variable == kNone && page.self_mask == 0)
      {
         refuse(at, ": give a flag, a var or self switches");
      }

      return page;
   }

   void read_variable(const json::Object& when, const std::string& at, ObjectPage& page) const
   {
      const WorldNames::Variable& variable = names_.variable(when.get("var"), at + " var");
      page.variable = variable.id;
      page.value = manifests::integer(when.get("value"), event_format::kLeastValue, event_format::kMostValue,
                                      at + " value");
      page.needs_equal = manifests::flag(when, "equal", at);
      bool can_equal = page.value >= variable.lowest && page.value <= variable.highest;

      if (page.needs_equal ? !can_equal : page.value > variable.highest)
      {
         refuse(at, ": ", *when.text("var"), " (", variable.lowest, "..", variable.highest, ") can never ",
                page.needs_equal ? "equal" : "reach", " ", page.value);
      }
   }

   const WorldNames& names_;
   const std::vector<std::string>& kinds_;
   const std::vector<std::string>& vehicles_;
   int self_bits_ = 0;
};

} // namespace

bool ObjectPage::replaces(int field) const
{
   return (fields & field) != 0;
}

WorldObjects compile_objects(const NamedMaps& maps, const WorldNames& names, const std::vector<std::string>& kinds,
                             const std::vector<std::string>& vehicles)
{
   std::vector<std::vector<Source>> sources;

   for (const auto& [name, map] : maps)
   {
      sources.push_back(read_map(name, map));
   }

   Compiler compiler(names, kinds, vehicles);
   WorldObjects compiled;

   for (size_t i = 0; i < maps.size(); i++)
   {
      const auto& [name, map] = maps[i];
      compiled.maps.emplace(name, compiler.compile_map(name, sources[i], EventGround(map)));
   }

   compiled.self_bits = compiler.self_bits();
   return compiled;
}

} // namespace jasper
