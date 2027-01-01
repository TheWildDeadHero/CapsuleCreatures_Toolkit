/// @file
/// See plugin_data.h.
#include "plugins/plugin_data.h"

#include <algorithm>
#include <map>

#include "collections.h"
#include "documents/empty_documents.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The battle data's lists and the kind of reference that names their entries.
const std::map<std::string, std::string> kBattleKinds = {
   {"species", "species"}, {"moves", "move"}, {"items", "item"}, {"parties", "party"}, {"presenters", "presenter"}};

std::optional<json::Object> block_of(const json::Value& value)
{
   return value.object() != nullptr ? std::optional(*value.object()) : std::nullopt;
}

} // namespace

Connector Connector::of(const json::Object& described)
{
   Connector made;
   made.id = described.text_or("id", "");
   made.title = described.text_or("title", "");

   if (made.title.empty())
   {
      made.title = made.id;
   }

   if (const json::Object* points = described.child("points"))
   {
      for (const auto& [point, schema] : *points)
      {
         made.points.add(point, ConnectorField(schema.object() != nullptr ? *schema.object() : json::Object()));
      }
   }

   return made;
}

PluginData::PluginData(std::shared_ptr<Document> project, std::shared_ptr<Workspace> workspace,
                       std::vector<Connector> connectors) :
   project_(std::move(project)), workspace_(std::move(workspace)), connectors_(std::move(connectors)),
   records_(*project_, [this](const std::filesystem::path& path) { return read(path); })
{
}

const std::vector<Connector>& PluginData::connectors() const
{
   return connectors_;
}

std::vector<PluginRecord> PluginData::targets(const std::string& point) const
{
   return records_.all(point);
}

PluginRecord PluginData::target(const std::string& point, const std::string& name) const
{
   return records_.find(point, name);
}

std::vector<std::string> PluginData::names(const std::string& kind) const
{
   return records_.names(kind);
}

Document& PluginData::document(const PluginRecord& record)
{
   return document(record.path);
}

const std::vector<std::shared_ptr<Document>>& PluginData::documents() const
{
   return held_;
}

void PluginData::take(const json::Object& changed, const std::string& label)
{
   for (const auto& [path, value] : changed)
   {
      Document& file = document(std::filesystem::path(path));
      file.edit(label, [&] { file.edit_data() = *value.object(); });
   }
}

json::Value PluginData::get(const std::string& plugin, const std::string& point, const std::string& name)
{
   PluginRecord record = target(point, name);
   return PluginRecords::get(document(record).data(), record, plugin);
}

std::vector<std::string> PluginData::records(const std::string& plugin, const std::string& point) const
{
   std::vector<std::string> found;

   for (const PluginRecord& record : targets(point))
   {
      std::optional<json::Object> file = read(record.path);

      if (!file)
      {
         continue;
      }

      if (point == attach_points::kCell)
      {
         append(found, mapped(PluginRecords::cells(*file, plugin), [&](const PluginRecord::Cell& cell)
         {
            return message(record.name, "@", cell.first, ",", cell.second);
         }));
      }
      else if (!PluginRecords::get(*file, record, plugin).is_null())
      {
         found.push_back(record.name);
      }
   }

   return found;
}

const ConnectorField& PluginData::schema(const std::string& plugin, const std::string& point) const
{
   auto connector = std::ranges::find(connectors_, plugin, &Connector::id);

   if (connector == connectors_.end())
   {
      std::string has = connectors_.empty() ? "none" : names_joined(connectors_, &Connector::id);
      throw DocumentError(message("the game has no plugin ", json::repr(plugin), " with a connector (it has: ", has,
                                  ")"));
   }

   const ConnectorField* found = connector->points.find(point);

   if (found == nullptr)
   {
      std::string points = names_joined(connector->points, [](const auto& entry) { return entry.first; });
      throw DocumentError(message(plugin, " does not attach at ", point, " (it attaches at ", points, ")"));
   }

   return *found;
}

std::vector<std::string> PluginData::problems(const std::string& plugin, const std::string& point,
                                              const json::Value& block) const
{
   return schema(plugin, point).check(block, message(point, " ", plugin));
}

void PluginData::set(const std::string& plugin, const BlockChange& change)
{
   schema(plugin, change.point);
   PluginRecord record = target(change.point, change.name);
   Document& file = document(record);
   std::string title = std::ranges::find(connectors_, plugin, &Connector::id)->title;
   file.edit(message(change.block ? "Set " : "Remove ", title, " on ", change.point, " ", change.name),
             [&] { PluginRecords::set(file.edit_data(), record, plugin, change.block); });
}

int PluginData::apply(const std::string& plugin, const std::vector<BlockChange>& changes, const std::string& label)
{
   // Every record is looked up first: a wrong name refuses the whole list.
   std::vector<PluginRecord> planned = mapped(changes, [&](const BlockChange& change)
   {
      schema(plugin, change.point);
      return target(change.point, change.name);
   });
   int changed = 0;

   EditGroup::run([&]
   {
      for (size_t i = 0; i < changes.size(); i++)
      {
         Document& file = document(planned[i]);
         const std::optional<json::Object>& block = changes[i].block;

         if (PluginRecords::get(file.data(), planned[i], plugin) != (block ? json::Value(*block) : json::Value()))
         {
            file.edit(label, [&] { PluginRecords::set(file.edit_data(), planned[i], plugin, block); });
            changed++;
         }
      }
   });

   return changed;
}

std::vector<BlockChange> PluginData::changes_of(const std::string& plugin, const json::Value& answer) const
{
   constexpr size_t kPoint = 0;
   constexpr size_t kName = 1;
   constexpr size_t kBlock = 2;
   std::vector<BlockChange> changes;
   std::vector<std::string> wrong;

   for (const json::Value& entry : answer.array() != nullptr ? *answer.array() : json::Array())
   {
      const json::Array& change = *entry.array();
      const std::string& point = *change[kPoint].text();
      const std::string& name = *change[kName].text();
      target(point, name);

      if (!change[kBlock].is_null())
      {
         append(wrong, problems(plugin, point, change[kBlock]));
      }

      changes.push_back({point, name, block_of(change[kBlock])});
   }

   if (!wrong.empty())
   {
      throw DocumentError(join(wrong, "; "));
   }

   return changes;
}

std::vector<std::string> PluginData::follow_battle_rename(const std::string& list, const std::string& old,
                                                          const std::optional<std::string>& name,
                                                          const std::string& label)
{
   auto kind = kBattleKinds.find(list);
   return kind != kBattleKinds.end() ? follow_rename(kind->second, old, name, label) : std::vector<std::string>();
}

std::vector<std::string> PluginData::follow_rename(const std::string& kind, const std::string& old,
                                                   const std::optional<std::string>& name, const std::string& label)
{
   std::vector<std::string> found;

   for (const Connector& connector : connectors_)
   {
      for (const auto& [point, schema] : connector.points)
      {
         std::vector<ConnectorField::Path> paths = schema.references(kind);

         for (const std::string& holder : paths.empty() ? std::vector<std::string>() : records(connector.id, point))
         {
            PluginRecord record = target(point, holder);
            Document& file = document(record);
            json::Value block = PluginRecords::get(file.data(), record, connector.id);
            bool is_changed = false;

            for (const ConnectorField::Path& path : paths)
            {
               if (ConnectorField::rename(block, path, old, name ? &*name : nullptr) > 0)
               {
                  found.push_back(message(connector.id, " ", point, " ", holder, ": ", join(path, ".")));
                  is_changed = name.has_value();
               }
            }

            if (is_changed)
            {
               file.edit(label,
                         [&] { PluginRecords::set(file.edit_data(), record, connector.id, block_of(block)); });
            }
         }
      }
   }

   return found;
}

Document& PluginData::document(const std::filesystem::path& path)
{
   std::shared_ptr<Document> found = workspace_->find(path);

   if (found == nullptr)
   {
      std::optional<json::Object> data = read(path);

      if (!data)
      {
         throw DocumentError(message(path.string(), ": cannot read"));
      }

      const std::string* schema = data->text("schema");

      if (schema == nullptr || !empty_documents::knows(*schema))
      {
         throw DocumentError(message(path.string(), ": the Studio does not edit ", json::repr(data->get("schema")),
                                     " files"));
      }

      found = workspace_->open(path, *schema, Document::open_keeping_layout);
   }

   if (std::ranges::find(held_, found) == held_.end())
   {
      held_.push_back(found);
   }

   return *found;
}

std::optional<json::Object> PluginData::read(const std::filesystem::path& path) const
{
   if (std::shared_ptr<Document> open = workspace_->find(path))
   {
      return open->data();
   }

   try
   {
      return json::load(path);
   }
   catch (const StudioError&)
   {
      return std::nullopt;
   }
}

} // namespace jasper
