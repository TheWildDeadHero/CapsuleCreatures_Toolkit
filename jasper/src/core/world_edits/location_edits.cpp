/// @file
/// See location_edits.h.
#include "world_edits/location_edits.h"

#include <algorithm>
#include <set>

#include "compilers/location_compiler.h"
#include "compilers/manifests.h"
#include "compilers/world_tree.h"
#include "documents/document.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "worlds/world.h"
#include "worlds/world_regions.h"

namespace jasper::location_edits
{

namespace
{

constexpr const char* kDefaultTransition = "fade";

/// The key of a map, and of the rules of the worlds tree that name a location.
constexpr const char* kLocation = "location";

constexpr const char* kFrame = "frame";
constexpr const char* kFrames = "frames";
constexpr const char* kSlide = "slide";

const std::vector<std::string> kStyleFields = {kFrame, "ink", "shadow", "fill", "border", kFrames, kSlide};

constexpr size_t kMaxLocations = 255;
constexpr size_t kMaxStyles = 254;
constexpr size_t kMaxSequences = 8;
constexpr size_t kMaxName = 28;
constexpr size_t kColorDigits = 6;

/// The names of a section's entries, for a message.
std::string listed(const json::Object& section)
{
   return section.empty() ? "none" : join(section.keys(), ", ");
}

[[noreturn]] void refuse_missing(const json::Object& world, const std::string& key)
{
   throw DocumentError(message("no location ", json::repr(key), " (locations: ", listed(locations(world)), ")"));
}

void check_location(const json::Object& world, const std::string& key)
{
   if (locations(world).child(key) == nullptr)
   {
      refuse_missing(world, key);
   }
}

/// A location, for changing it.
json::Object& location(json::Object& world, const std::string& key)
{
   check_location(world, key);
   return *world.edit_child(kLocations)->edit_child(key);
}

void check_key(const std::string& key, const char* what)
{
   if (trimmed(key).empty())
   {
      throw DocumentError(message("a ", what, " needs a key"));
   }
}

void check_style(const json::Object& world, const std::string& name)
{
   if (!styles(world).contains(name))
   {
      throw DocumentError("no banner style " + json::repr(name));
   }
}

void check_new_style(const json::Object& world, const std::string& name)
{
   if (styles(world).contains(name))
   {
      throw DocumentError(message("there is a banner style ", json::repr(name), " already"));
   }
}

void check_new_location(const json::Object& world, const std::string& key)
{
   if (locations(world).contains(key))
   {
      throw DocumentError(message("there is a location ", json::repr(key), " already"));
   }
}

const std::string& checked_name(const std::string& name)
{
   if (trimmed(name).empty())
   {
      throw DocumentError("a location needs a name (the banner's text)");
   }

   if (size_t length = character_count(name); length > kMaxName)
   {
      throw DocumentError(message(json::repr(name), " is ", length, " characters; a banner fits ", kMaxName));
   }

   return name;
}

const std::string& checked_banner(const json::Object& world, const std::string& banner)
{
   if (!styles(world).contains(banner))
   {
      throw DocumentError(message("no banner style ", json::repr(banner), " (styles: ", listed(styles(world)), ")"));
   }

   return banner;
}

json::Array checked_when(const json::Object& world, const std::vector<std::string>& when)
{
   std::vector<std::string> known = known_conditions(world);
   auto bad = std::ranges::find_if(when, [&](const std::string& name) { return !contains(known, name); });

   if (bad != when.end())
   {
      throw DocumentError(message("no encounter condition ", json::repr(*bad), " (the world's: ",
                                  known.empty() ? "none" : join(known, ", "), ")"));
   }

   return json::Array::of(when);
}

void drop_empty(json::Object& world, const char* key)
{
   if (const json::Object* section = world.child(key); section != nullptr && section->empty())
   {
      world.remove(key);
   }
}

/// The locations with a banner style.
std::vector<std::string> users_of_style(const json::Object& world, const std::string& style)
{
   std::vector<std::string> users;

   for (const auto& [key, value] : locations(world))
   {
      if (value.object() != nullptr && value.object()->get("banner").is(style))
      {
         users.push_back(key);
      }
   }

   return users;
}

/// The maps that name a location.
std::vector<std::string> maps_in(World& world, const std::string& key)
{
   std::vector<std::string> maps = world.map_names();
   std::erase_if(maps, [&](const std::string& map) { return location_of(world, map) != key; });
   return maps;
}

} // namespace

// -- reading ----------------------------------------------------------------------------------------------------------

const json::Object& style_defaults()
{
   static const json::Object kDefaults = {{"ink", "#f8f8f8"}, {"shadow", "#303030"}, {"fill", "#284878"},
                                          {"border", "#f8f8f8"}, {kFrames, 120}, {kSlide, 8}};
   return kDefaults;
}

std::string transition(const json::Object& world)
{
   return world.text_or(kTransition, kDefaultTransition);
}

json::Object styles(const json::Object& world)
{
   const json::Object* found = world.child(kStyles);
   return found != nullptr ? *found : json::Object();
}

json::Object locations(const json::Object& world)
{
   const json::Object* found = world.child(kLocations);
   return found != nullptr ? *found : json::Object();
}

json::Array sequences(const json::Object& world, const std::string& key)
{
   json::Object all = locations(world);
   const json::Object* found = all.child(key);
   const json::Object* preview = found != nullptr ? found->child("preview") : nullptr;
   const json::Array* entries = preview != nullptr ? preview->array("sequences") : nullptr;
   return entries != nullptr ? *entries : json::Array();
}

std::string location_of(World& world, const std::string& map)
{
   return world.map_problem(map) ? "" : world.map(map).data().text_or(kLocation, "");
}

std::vector<std::string> conditions(const json::Value& value)
{
   if (value.text() != nullptr)
   {
      return {*value.text()};
   }

   return value.array() != nullptr ? value.array()->texts() : std::vector<std::string>();
}

std::vector<std::string> known_conditions(const json::Object& world)
{
   std::vector<std::string> known;
   const json::Array* given = world.array("encounter_conditions");

   for (const json::Value& condition : given != nullptr ? *given : json::Array())
   {
      const json::Value& name = condition.object() != nullptr ? condition.object()->get("name") : condition;

      if (name.text() != nullptr)
      {
         known.push_back(*name.text());
      }
   }

   return known;
}

std::string describe_style(const json::Value& style)
{
   const json::Object* fields = style.object();

   if (fields == nullptr)
   {
      return "?";
   }

   auto shown = [&](const char* key) { return json::words(fields->get(key, style_defaults().get(key))); };
   std::string look = fields->contains(kFrame) ? "frame " + json::words(fields->get(kFrame)) : "plain box";
   return message(look, "; ink ", shown("ink"), ", fill ", shown("fill"), "; ", shown(kFrames), " frames, slide ",
                  shown(kSlide));
}

std::string describe_sequence(const json::Value& entry)
{
   json::Object fields = entry.object() != nullptr ? *entry.object() : json::Object();
   std::vector<std::string> when = conditions(fields.get("when"));
   std::string file = json::words(fields.get("sequence", "?"));
   return when.empty() ? file : message(file, " when ", join(when, " and "));
}

std::string describe(const json::Value& location)
{
   const json::Object* fields = location.object();

   if (fields == nullptr)
   {
      return "?";
   }

   std::vector<std::string> parts = {
      json::repr(fields->get("name", "?")),
      fields->contains("banner") ? "banner " + json::words(fields->get("banner")) : "no banner",
   };

   if (const json::Object* preview = fields->child("preview"))
   {
      const json::Array* entries = preview->array("sequences");
      parts.push_back(message("preview (", json::words(preview->get("show", kAlways)), ", ",
                              entries != nullptr ? entries->size() : 0, " sequence(s))"));
   }

   return join(parts, "; ");
}

// -- the world's transition -------------------------------------------------------------------------------------------

void set_transition(json::Object& world, const std::optional<std::string>& name)
{
   std::vector<std::string> known(kTransitions.begin(), kTransitions.end());

   if (!name)
   {
      world.remove(kTransition);
   }
   else if (contains(known, *name))
   {
      world.set(kTransition, *name);
   }
   else
   {
      throw DocumentError("transition is one of " + join(known, ", "));
   }
}

// -- banner styles ----------------------------------------------------------------------------------------------------

namespace
{

json::Value checked_number(const std::string& field, const json::Value& value, int most, const char* what)
{
   if (value.integer() == nullptr || *value.integer() < 1 || *value.integer() > most)
   {
      throw DocumentError(message(field, " (", what, ") is 1-", most));
   }

   return value;
}

json::Value checked_color(const std::string& field, const json::Value& value)
{
   const std::string* color = value.text();
   auto is_digit = [](char c) { return std::string_view("0123456789abcdefABCDEF").find(c) != std::string_view::npos; };
   bool is_color = color != nullptr && color->size() == kColorDigits + 1 && color->front() == '#' &&
                   std::all_of(color->begin() + 1, color->end(), is_digit);

   if (!is_color)
   {
      throw DocumentError(message(field, " is a #rrggbb color, got ", json::repr(value)));
   }

   std::string lower = *color;
   std::ranges::transform(lower, lower.begin(), [](char c) { return c >= 'A' && c <= 'F' ? c - 'A' + 'a' : c; });
   return lower;
}

json::Value checked_field(const std::string& field, const json::Value& value)
{
   if (field == kFrames)
   {
      return checked_number(field, value, kMaxFrames, "how long the banner stays");
   }

   if (field == kSlide)
   {
      return checked_number(field, value, kMaxSlide, "frames to slide in");
   }

   if (field != kFrame)
   {
      return checked_color(field, value);
   }

   if (value.text() == nullptr || value.text()->empty())
   {
      throw DocumentError("frame is a 24x24 PNG");
   }

   return value;
}

/// Sets fields of a style; null takes one away.
void set_fields(json::Object& style, const json::Object& fields)
{
   std::vector<std::string> unknown = fields.keys();
   std::erase_if(unknown, [](const std::string& field) { return contains(kStyleFields, field); });
   std::ranges::sort(unknown);

   if (!unknown.empty())
   {
      throw DocumentError(message("a banner style has no field(s) ", join(unknown, ", "), " (known: ",
                                  join(kStyleFields, ", "), ")"));
   }

   for (const auto& [field, value] : fields)
   {
      if (value.is_null())
      {
         style.remove(field);
      }
      else
      {
         style.set(field, checked_field(field, value));
      }
   }
}

} // namespace

void add_style(json::Object& world, const std::string& name, const json::Object& fields)
{
   check_key(name, "banner style");
   check_new_style(world, name);

   if (styles(world).size() >= kMaxStyles)
   {
      throw DocumentError(message("a world has up to ", kMaxStyles, " banner styles"));
   }

   json::Object style;
   set_fields(style, fields);
   world.child_or_new(kStyles).set(name, style);
}

void set_style(json::Object& world, const std::string& name, const json::Object& fields)
{
   check_style(world, name);
   set_fields(world.edit_child(kStyles)->child_or_new(name), fields);
}

void rename_style(json::Object& world, const std::string& old_name, const std::string& name)
{
   check_style(world, old_name);
   check_key(name, "banner style");
   check_new_style(world, name);
   world.edit_child(kStyles)->rename(old_name, name);

   for (const std::string& user : users_of_style(world, old_name))
   {
      location(world, user).set("banner", name);
   }
}

void remove_style(json::Object& world, const std::string& name)
{
   check_style(world, name);
   std::vector<std::string> users = users_of_style(world, name);

   if (!users.empty())
   {
      throw DocumentError(message("banner style ", json::repr(name), " is used by ", join(users, ", "),
                                  "; give them another first"));
   }

   world.edit_child(kStyles)->remove(name);
   drop_empty(world, kStyles);
}

// -- locations --------------------------------------------------------------------------------------------------------

void add(json::Object& world, const std::string& key, const std::string& name,
         const std::optional<std::string>& banner)
{
   check_key(key, "location");
   check_new_location(world, key);

   if (locations(world).size() >= kMaxLocations)
   {
      throw DocumentError(message("a world has up to ", kMaxLocations, " locations"));
   }

   json::Object made = {{"name", checked_name(name)}};

   if (banner)
   {
      made.set("banner", checked_banner(world, *banner));
   }

   world.child_or_new(kLocations).set(key, made);
}

void set_name(json::Object& world, const std::string& key, const std::string& name)
{
   location(world, key).set("name", checked_name(name));
}

void set_banner(json::Object& world, const std::string& key, const std::optional<std::string>& banner)
{
   check_location(world, key);

   if (banner)
   {
      std::string style = checked_banner(world, *banner);
      location(world, key).set("banner", style);
   }
   else
   {
      location(world, key).remove("banner");
   }
}

void rename(World& world, const std::string& old_key, const std::string& key)
{
   constexpr const char* kLabel = "Rename location";
   Document& file = world.file();

   if (!locations(file.data()).contains(old_key))
   {
      throw DocumentError("no location " + json::repr(old_key));
   }

   check_key(key, "location");
   check_new_location(file.data(), key);
   std::vector<std::string> users = maps_in(world, old_key);

   EditGroup::run([&]
   {
      file.edit(kLabel, [&]
      {
         file.edit_data().edit_child(kLocations)->rename(old_key, key);
         world_regions::rename_in_rules(file.edit_data(), {kLocation}, old_key, key);
      });

      for (const std::string& name : users)
      {
         Document& map = world.map(name);
         map.edit(kLabel, [&] { map.edit_data().set(kLocation, key); });
      }
   });
}

void remove(World& world, const std::string& key)
{
   constexpr const char* kLabel = "Remove location";
   Document& file = world.file();
   check_location(file.data(), key);
   std::vector<std::string> levels = world_regions::users_of(file.data(), {kLocation}, key);

   if (!levels.empty())
   {
      throw DocumentError(message("location ", json::repr(key), " is named by ", join(levels, ", "),
                                  ": clear those rules first"));
   }

   std::vector<std::string> users = maps_in(world, key);

   EditGroup::run([&]
   {
      file.edit(kLabel, [&]
      {
         file.edit_data().edit_child(kLocations)->remove(key);
         drop_empty(file.edit_data(), kLocations);
      });

      for (const std::string& name : users)
      {
         Document& map = world.map(name);
         map.edit(kLabel, [&] { map.edit_data().remove(kLocation); });
      }
   });
}

void set_location(json::Object& map, const json::Object& world, const std::optional<std::string>& key)
{
   if (key)
   {
      check_location(world, *key);
      map.set(kLocation, *key);
   }
   else
   {
      map.remove(kLocation);
   }
}

// -- previews ---------------------------------------------------------------------------------------------------------

namespace
{

/// A location's preview entry, or a refusal.
/// @return its place in the list
size_t known_sequence(const json::Object& world, const std::string& key, int index)
{
   check_location(world, key);

   if (index < 0 || static_cast<size_t>(index) >= sequences(world, key).size())
   {
      throw DocumentError(message("location ", json::repr(key), " has no preview entry ", index));
   }

   return static_cast<size_t>(index);
}

json::Array& edit_sequences(json::Object& world, const std::string& key)
{
   return location(world, key).child_or_new("preview").array_or_new("sequences");
}

} // namespace

void set_preview(json::Object& world, const std::string& key, const std::optional<std::string>& show)
{
   json::Object& changed = location(world, key);

   if (!show)
   {
      changed.remove("preview");
      return;
   }

   if (*show != kAlways && *show != kFirst)
   {
      throw DocumentError(message("a preview shows ", kAlways, " or ", kFirst));
   }

   if (changed.child("preview") == nullptr)
   {
      changed.set("preview", json::Object{{"sequences", json::Array()}});
   }

   json::Object& preview = *changed.edit_child("preview");

   // The default isn't written.
   if (*show == kAlways)
   {
      preview.remove("show");
   }
   else
   {
      preview.set("show", *show);
   }
}

void add_sequence(json::Object& world, const std::string& key, const std::string& file,
                  const std::vector<std::string>& when)
{
   check_location(world, key);

   if (sequences(world, key).size() >= kMaxSequences)
   {
      throw DocumentError(message("a preview has up to ", kMaxSequences, " sequences"));
   }

   if (file.empty())
   {
      throw DocumentError("a preview entry needs a sequence file");
   }

   json::Object entry;

   if (!when.empty())
   {
      entry.set("when", checked_when(world, when));
   }

   entry.set("sequence", file);
   edit_sequences(world, key).add(entry);
}

void set_sequence(json::Object& world, const std::string& key, int index, const std::optional<std::string>& file,
                  const std::optional<std::vector<std::string>>& when)
{
   size_t place = known_sequence(world, key, index);

   if (sequences(world, key)[place].object() == nullptr)
   {
      throw DocumentError(message("preview entry ", index, " is damaged"));
   }

   json::Array names = when ? checked_when(world, *when) : json::Array();
   json::Object& entry = *edit_sequences(world, key).edit(place).edit_object();

   if (file)
   {
      entry.set("sequence", *file);
   }

   if (when && when->empty())
   {
      entry.remove("when");
   }
   else if (when)
   {
      entry.set("when", names);
   }
}

void remove_sequence(json::Object& world, const std::string& key, int index)
{
   size_t place = known_sequence(world, key, index);
   json::Array& entries = edit_sequences(world, key);
   entries.remove_at(place);

   if (entries.empty())
   {
      location(world, key).remove("preview");
   }
}

// -- problems ---------------------------------------------------------------------------------------------------------

std::vector<std::string> problems(World& world, const std::function<CodePage()>& page)
{
   const json::Object& data = world.file().data();
   std::shared_ptr<const WorldTree> tree;

   try
   {
      tree = world.tree();
   }
   catch (const StudioError&)
   {
      // The Regions tab says what is wrong with the tree.
   }

   std::vector<std::string> found;
   std::vector<std::string> nowhere;
   std::set<std::string> used;
   LocationCompiler::Maps maps;

   for (const std::string& name : world.map_names())
   {
      // A level of the worlds tree may give its maps a location.
      std::string own = location_of(world, name);
      std::string place = own.empty() && tree ? tree->location_of(name) : own;
      maps.emplace_back(name, place.empty() ? json::Object() : json::Object{{kLocation, place}});

      if (place.empty())
      {
         nowhere.push_back(message("info: map ", name, ": in no location (no banner or preview on entering it)"));
      }
      else
      {
         used.insert(place);
      }
   }

   try
   {
      json::Value stripped = manifests::strip(data);
      CodePage letters = page();
      ManifestSources sources;
      LocationCompiler compiled(*stripped.object(), maps, {world.file().path().parent_path(), known_conditions(data),
                                                           letters, nullptr, sources});
   }
   catch (const StudioError& e)
   {
      found.push_back(message("error: ", e.what()));
   }

   for (const std::string& key : locations(data).keys())
   {
      if (!used.contains(key))
      {
         found.push_back(message("info: location ", json::repr(key), " has no maps"));
      }
   }

   if (!locations(data).empty())
   {
      found.insert(found.end(), nowhere.begin(), nowhere.end());
   }

   return found;
}

} // namespace jasper::location_edits
