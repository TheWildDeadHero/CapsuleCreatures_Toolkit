/// @file
/// See plugin_checks.h.
#include "plugin_panels/plugin_checks.h"

#include <array>
#include <map>

#include "collections.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

namespace
{

/// @name The questions; see plugin_host.py
///@{
constexpr const char* kCheck = "check";
constexpr const char* kValidate = "validate";
constexpr const char* kValidateBestiary = "validate_bestiary";
///@}

/// The attach points on a map, and what follows the map's name in a record's (none: nothing does).
const std::map<std::string, std::string> kMapEnds = {
   {attach_points::kMap, ""}, {attach_points::kLayer, "/"}, {attach_points::kCell, "@"}};

/// The places of the values in a row of an answer.
enum Column : size_t
{
   kLevel,
   kSecond,
   kThird,
   kFourth,
   kFifth,
   kColumns,
};

std::string text_at(const json::Array& row, size_t place)
{
   const std::string* text = row[place].text();
   return text != nullptr ? *text : "";
}

/// A problem of a plugin's data, or nothing when its record is on no map.
std::optional<PluginNotice> connector_notice(const json::Array& row)
{
   std::string point = text_at(row, kFourth);
   std::string name = text_at(row, kFifth);
   PluginNotice notice = {text_at(row, kLevel), text_at(row, kThird)};

   if (auto end = kMapEnds.find(point); end != kMapEnds.end())
   {
      notice.map = end->second.empty() ? name : name.substr(0, name.find(end->second));
      return notice;
   }

   bool is_of_world = point == attach_points::kProject || point == attach_points::kWorld;
   return is_of_world ? std::optional(notice) : std::nullopt;
}

} // namespace

PluginChecks::PluginChecks(OpenPlugins& plugins) : plugins_(plugins)
{
}

Node PluginChecks::view()
{
   return nodes::column(std::vector<Node>());
}

void PluginChecks::forget()
{
   of_world_ = {};
   of_bestiary_ = {};
}

std::vector<PluginNotice> PluginChecks::world_notices(const std::filesystem::path& world, const std::string& map)
{
   std::vector<PluginCall> calls;
   const PluginData* data = plugins_.data();

   if (data != nullptr && !data->connectors().empty())
   {
      calls.push_back({kCheck});
   }

   if (plugins_.added().checks_worlds)
   {
      calls.push_back({kValidate, {{"world", world.string()}, {"map", map}}});
   }

   ask(of_world_, map, calls);
   return kept(of_world_.notices, [&](const PluginNotice& notice)
   {
      return notice.level != PluginNotice::kInfo && (!notice.map || *notice.map == map);
   });
}

std::vector<PluginNotice> PluginChecks::bestiary_notices(const std::filesystem::path& world)
{
   std::vector<PluginCall> calls;

   if (plugins_.added().checks_bestiaries)
   {
      calls.push_back({kValidateBestiary, {{"world", world.string()}}});
   }

   ask(of_bestiary_, "", calls);
   return of_bestiary_.notices;
}

void PluginChecks::ask(Answer& answer, const std::string& about, const std::vector<PluginCall>& calls)
{
   if (plugins_.project() == nullptr || calls.empty())
   {
      answer = {};
      return;
   }

   std::string key = about;

   for (const std::shared_ptr<Document>& document : plugins_.workspace().documents())
   {
      key += message("|", document->number(), ":", document->revision());
   }

   if (answer.is_asking || answer.key == key)
   {
      return;
   }

   answer.key = key;
   std::shared_ptr<PluginQuestion> asked;

   try
   {
      asked = plugins_.question(calls);
   }
   catch (const StudioError& e)
   {
      answer.notices = {{PluginNotice::kError, e.what()}};
      return;
   }

   answer.is_asking = true;
   work_beside([asked] { asked->run(); }, [this, &answer, asked, key, calls]
   {
      // The plugins were read again meanwhile.
      if (answer.key != key)
      {
         return;
      }

      answer.is_asking = false;
      answer.notices.clear();

      for (size_t i = 0; i < calls.size(); i++)
      {
         append(answer.notices, read(asked->answers()[i], calls[i].name));
      }

      refresh();
   });
}

std::vector<PluginNotice> PluginChecks::read(const PluginAnswer& answer, const std::string& call)
{
   const json::Array* rows = answer.result.array();

   if (rows == nullptr)
   {
      return {{PluginNotice::kError, answer.error.value_or("")}};
   }

   Notices found;

   for (const json::Value& entry : *rows)
   {
      const json::Array* row = entry.array();

      if (row == nullptr || row->size() < kColumns)
      {
         continue;
      }

      if (call == kCheck)
      {
         if (std::optional<PluginNotice> notice = connector_notice(*row))
         {
            found.push_back(*notice);
         }
      }
      else if (call == kValidateBestiary)
      {
         found.push_back({text_at(*row, kLevel), message(text_at(*row, kSecond), " [", text_at(*row, kFifth), "]")});
      }
      else
      {
         const std::string* map = (*row)[kThird].text();
         found.push_back({text_at(*row, kLevel), text_at(*row, kSecond),
                          map != nullptr ? std::optional(*map) : std::nullopt});
      }
   }

   return found;
}

} // namespace jasper
