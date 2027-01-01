/// @file
/// See project_build.h.
#include "project/project_build.h"

#include "json/json_text.h"
#include "text.h"

namespace jasper::project_build
{

namespace
{

constexpr const char* kBuild = "build";

/// The wait states of the ROM that the VRAM queue's table of costs is made for.
constexpr std::string_view kExpectedFirst = "3";
constexpr std::string_view kExpectedSecond = "1";

/// The "build" object, empty when there is none.
json::Object build_of(const Document& project)
{
   const json::Value* build = project.data().find(kBuild);

   if (build != nullptr && build->object() == nullptr)
   {
      throw DocumentError("\"build\" must be an object; fix project.json by hand");
   }

   return build != nullptr ? *build->object() : json::Object();
}

const BuildSetting& known(const std::string& key)
{
   const BuildSetting* setting = build_settings::find(key);

   if (setting == nullptr)
   {
      throw DocumentError("unknown build setting " + json::repr(key));
   }

   return *setting;
}

/// What a field of WAITCNT chooses.
std::string chosen(const std::string& field_name, int64_t value)
{
   for (const WaitField& field : build_settings::wait_fields())
   {
      if (field_name == field.name)
      {
         return field.choices[build_settings::wait_choice(field, value)];
      }
   }

   return "";
}

} // namespace

std::vector<Row> rows(const Document& project)
{
   json::Object build = build_of(project);
   std::vector<Row> found;

   for (const BuildSetting& setting : build_settings::all())
   {
      Row row = {&setting, setting.standard, build.contains(setting.key), {}};

      try
      {
         row.value = row.is_given ? setting.parse(build.get(setting.key)) : row.value;
      }
      catch (const SettingsError& e)
      {
         row.error = e.what();
      }

      found.push_back(std::move(row));
   }

   return found;
}

Row row(const Document& project, const std::string& key)
{
   for (const Row& row : rows(project))
   {
      if (key == row.setting->key)
      {
         return row;
      }
   }

   throw DocumentError("unknown build setting " + json::repr(key));
}

std::vector<Problem> problems(const Document& project)
{
   build_settings::Values values;

   try
   {
      values = build_settings::parse(project.data().get(kBuild));
   }
   catch (const SettingsError& e)
   {
      return {{true, e.what()}};
   }

   auto given = values.find(build_settings::kWaitStates);
   int64_t waits = given != values.end() ? given->second : known(build_settings::kWaitStates).standard;
   std::string first = chosen("ws0_first", waits);
   std::string second = chosen("ws0_second", waits);
   std::vector<Problem> found;

   if (first != kExpectedFirst || second != kExpectedSecond)
   {
      found.push_back({false, message("ROM wait states are ", first, "/", second, ": the VRAM queue's cost table "
                                      "assumes 3/1, so ROM uploads may take longer than it estimates")});
   }

   if (chosen("prefetch", waits) != "on")
   {
      found.push_back({false, "the prefetch buffer is off: code in ROM runs noticeably slower"});
   }

   return found;
}

void set(Document& project, const std::string& key, const json::Value& raw)
{
   const BuildSetting& setting = known(key);
   json::Value stored = setting.stored(setting.parse(raw));

   // A "build" that is no object is refused before anything changes.
   build_of(project);
   project.edit("Set " + key, [&] { project.edit_data().child_or_new(kBuild).set(key, stored); });
}

void clear(Document& project, const std::string& key)
{
   known(key);

   if (!build_of(project).contains(key))
   {
      return;
   }

   project.edit("Use the default " + key, [&]
   {
      json::Object& build = project.edit_data().child_or_new(kBuild);
      build.remove(key);

      if (build.empty())
      {
         project.edit_data().remove(kBuild);
      }
   });
}

} // namespace jasper::project_build
