/// @file
/// See plugin_data_panel.h.
#include "plugin_panels/plugin_data_panel.h"

#include <algorithm>

#include "collections.h"
#include "errors.h"
#include "files.h"
#include "plugin_panels/record_fields.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kFilled = "\u25cf";   ///< Before the records that have a block.
constexpr const char* kImport = "Import";
constexpr const char* kExport = "Export";
constexpr const char* kSetField = "Set field";

/// The cells that may be typed lie this far around the map's start.
constexpr int64_t kCellRange = 4096;

constexpr float kListWidth = 32;
constexpr float kFilesWidth = 40;
constexpr float kCellWidth = 6;

/// An entry by its id, or the first one.
template <typename T>
std::string kept_id(const std::vector<T>& list, const std::string& id)
{
   bool is_there = std::ranges::any_of(list, [&](const T& one) { return one.id == id; });
   return is_there ? id : list.empty() ? "" : list.front().id;
}

template <typename T>
std::optional<T> find_by_id(const std::vector<T>& list, const std::string& id)
{
   auto found = std::ranges::find(list, id, &T::id);
   return found != list.end() ? std::optional(*found) : std::nullopt;
}

/// A file ending as a question wants it: without its point.
std::string plain_ending(const std::string& suffix)
{
   return suffix.starts_with('.') ? suffix.substr(1) : suffix;
}

json::Object object_of(const json::Value& value, const json::Object& otherwise)
{
   return value.object() != nullptr ? *value.object() : otherwise;
}

} // namespace

PluginDataPanel::PluginDataPanel(Document& project, GamePlugins& plugins,
                                 std::function<std::optional<std::string>()> shown_map) :
   ProjectPanel(project), plugins_(plugins), shown_map_(std::move(shown_map))
{
}

Document* PluginDataPanel::own_document()
{
   PluginData* data = plugins_.open.data();

   if (data == nullptr || point_.empty() || record_.empty())
   {
      return nullptr;
   }

   try
   {
      return &data->document(data->target(point_, record_));
   }
   catch (const DocumentError&)
   {
      return nullptr;
   }
}

Node PluginDataPanel::view()
{
   if (!plugins_.open.is_loaded())
   {
      plugins_.open.load();
   }

   PluginData* data = plugins_.open.data();

   if (data == nullptr || data->connectors().empty())
   {
      return nodes::column({
         nodes::label(plugins_.open.is_loaded() ? "No plugin with a connector is loaded" : "Reading the plugins..."),
         problem_label(),
      });
   }

   choose_first(*data);
   json::Value block = block_of(*data);
   look(*data, block);
   return nodes::column({
      problem_label(),
      nodes::split(true, {records_view(*data, block).with({.width = kListWidth}),
                          record_view(*data, block).with({.fills = true}),
                          nodes::column({preview_view().with({.fills = true}), files_view()})
                             .with({.width = kFilesWidth})}).with({.fills = true}),
   }).with({.fills = true});
}

std::optional<Node> PluginDataPanel::problem_label() const
{
   std::vector<std::string> lines = plugins_.open.broken_connectors();

   if (!plugins_.open.problem().empty())
   {
      lines.insert(lines.begin(), plugins_.open.problem());
   }

   return lines.empty() ? std::nullopt : std::optional(nodes::label(join(lines, "\n"), TextStyle::Error));
}

// -- what is chosen ---------------------------------------------------------------------------------------------------

const Connector& PluginDataPanel::connector(const PluginData& data) const
{
   return *std::ranges::find(data.connectors(), plugin_, &Connector::id);
}

std::vector<PluginPreview> PluginDataPanel::previews() const
{
   return kept(plugins_.open.added().previews, [this](const PluginPreview& one) { return one.plugin == plugin_; });
}

std::vector<PluginFormat> PluginDataPanel::formats() const
{
   return kept(plugins_.open.added().formats, [this](const PluginFormat& one) { return one.plugin == plugin_; });
}

void PluginDataPanel::choose_first(const PluginData& data)
{
   plugin_ = kept_id(data.connectors(), plugin_);
   const OrderedMap<ConnectorField>& points = connector(data).points;

   if (!points.contains(point_))
   {
      point_ = points.empty() ? "" : points.begin()->first;
   }

   if (point_ == attach_points::kCell)
   {
      std::vector<std::string> maps = mapped(data.targets(point_), &PluginRecord::name);

      if (!contains(maps, map_))
      {
         std::string shown = shown_map_().value_or("");
         map_ = contains(maps, shown) ? shown : maps.empty() ? "" : maps.front();
      }
   }

   std::vector<std::string> names = names_of(data);
   record_ = contains(names, record_) ? record_ : names.empty() ? "" : names.front();
   preview_ = kept_id(previews(), preview_);
   format_ = kept_id(formats(), format_);
}

std::vector<std::string> PluginDataPanel::names_of(const PluginData& data) const
{
   if (point_.empty())
   {
      return {};
   }

   if (point_ != attach_points::kCell)
   {
      return mapped(data.targets(point_), &PluginRecord::name);
   }

   auto is_here = [start = map_ + "@"](const std::string& name) { return name.starts_with(start); };
   std::vector<std::string> names = kept(data.records(plugin_, point_), is_here);
   std::ranges::sort(names);

   if (is_here(record_) && !contains(names, record_))
   {
      names.push_back(record_);
   }

   return names;
}

json::Value PluginDataPanel::block_of(PluginData& data)
{
   if (record_.empty())
   {
      return {};
   }

   try
   {
      return data.get(plugin_, point_, record_);
   }
   catch (const DocumentError& e)
   {
      check_problem_ = e.what();
      return {};
   }
}

Node PluginDataPanel::records_view(PluginData& data, const json::Value& block)
{
   std::vector<std::string> ids = mapped(data.connectors(), &Connector::id);
   std::vector<std::string> points = mapped(connector(data).points, [](const auto& entry) { return entry.first; });
   std::vector<std::string> filled = point_.empty() ? std::vector<std::string>() : data.records(plugin_, point_);
   const std::string* where = attach_points::all().find(point_);

   std::vector<ListEntry> entries = mapped(names_of(data), [&](const std::string& name)
   {
      return ListEntry{.id = name, .text = name, .detail = contains(filled, name) ? kFilled : ""};
   });

   return nodes::column({
      nodes::choice_at("Plugin", mapped(data.connectors(), &Connector::title), index_of(ids, plugin_),
                       [this, ids](int index)
      {
         plugin_ = at(ids, index);
         refresh();
      }).with({.tip = plugin_}),
      nodes::choice("Attach point", points, point_, put(point_))
         .with({.tip = "Where the plugin's blocks go" + (where != nullptr ? ": " + *where : "")}),
      point_ == attach_points::kCell ? std::optional(cell_row(data)) : std::nullopt,
      nodes::list(std::move(entries), record_, put(record_))
         .with({.key = kRecords, .tip = message(kFilled, ": the record has the plugin's block"), .fills = true}),
      nodes::row({nodes::button("Add block", [this] { add_block(); })
                     .with({.tip = "Give the record the plugin's block",
                            .enabled = !record_.empty() && block.is_null()}),
                  nodes::button("Remove block", [this] { remove_block(); }).with({.enabled = !block.is_null()})}),
   });
}

Node PluginDataPanel::cell_row(const PluginData& data)
{
   return nodes::column({
      nodes::choice("Map", mapped(data.targets(point_), &PluginRecord::name), map_, put(map_)),
      nodes::row({nodes::number("x", x_, -kCellRange, kCellRange, [this](int64_t value) { x_ = value; })
                     .with({.width = kCellWidth}),
                  nodes::number("y", y_, -kCellRange, kCellRange, [this](int64_t value) { y_ = value; })
                     .with({.width = kCellWidth}),
                  nodes::button("Go", [this] { put(record_)(message(map_, "@", x_, ",", y_)); })
                     .with({.tip = "Show this cell's block (the list shows the cells that have one)",
                            .enabled = !map_.empty()})}),
   });
}

// -- the record -------------------------------------------------------------------------------------------------------

void PluginDataPanel::add_block()
{
   attempt("Add block", [this]
   {
      PluginData& data = *plugins_.open.data();
      data.set(plugin_, {point_, record_, data.schema(plugin_, point_).start()});
   });
}

void PluginDataPanel::remove_block()
{
   attempt("Remove block", [this] { plugins_.open.data()->set(plugin_, {point_, record_, std::nullopt}); });
}

Node PluginDataPanel::record_view(PluginData& data, const json::Value& block)
{
   if (point_.empty())
   {
      return nodes::column({nodes::label("The plugin attaches nowhere", TextStyle::Heading)});
   }

   const ConnectorField& schema = data.schema(plugin_, point_);
   auto set = [this, plugin = plugin_, point = point_, name = record_](const std::string& key,
                                                                       const std::function<json::Value()>& value)
   {
      attempt(kSetField, [&] { set_field(plugin, point, name, key, value); });
   };
   Node form = record_fields::view(schema, schema.complete(object_of(block, schema.start())),
                                   block.object() != nullptr,
                                   [&data](const std::string& kind) { return data.names(kind); }, set);
   bool has_none = block.is_null() && !record_.empty();
   return nodes::column({
      nodes::label(record_.empty() ? "Choose a record" : message(point_, " ", record_), TextStyle::Heading),
      has_none ? std::optional(nodes::label("has no block yet", TextStyle::Muted)) : std::nullopt,
      nodes::scroll(nodes::group("Fields", std::move(form)))
         .with({.key = message(plugin_, "/", point_), .fills = true}),
      nodes::column(block.is_null() ? std::vector<Node>() : problems_of(schema, block)).with({.key = kProblems}),
   });
}

void PluginDataPanel::set_field(const std::string& plugin, const std::string& point, const std::string& name,
                                const std::string& key, const std::function<json::Value()>& value)
{
   PluginData& data = *plugins_.open.data();
   json::Value block = data.get(plugin, point, name);

   if (block.object() == nullptr)
   {
      throw DocumentError("choose a record with a block (Add block first)");
   }

   json::Value wanted;

   try
   {
      wanted = value();
   }
   catch (const DocumentError& e)
   {
      throw DocumentError(message(key, ": ", e.what()));
   }

   const json::Value* before = block.object()->find(key);

   if (before == nullptr || *before != wanted)
   {
      json::Object changed = *block.object();
      changed.set(key, wanted);
      data.set(plugin, {point, name, std::move(changed)});
   }
}

std::vector<Node> PluginDataPanel::problems_of(const ConnectorField& schema, const json::Value& block) const
{
   auto label_of = [](const std::string& severity, const std::string& text)
   {
      bool is_error = severity == PluginNotice::kError;
      return nodes::label(message(severity, ": ", text), is_error ? TextStyle::Error : TextStyle::Warning);
   };

   // What the connector's own code says counts only for a block of the right form.
   std::vector<Node> lines = mapped(schema.check(block, message(point_, " ", plugin_)), [&](const std::string& text)
   {
      return label_of(PluginNotice::kError, text);
   });

   if (!lines.empty())
   {
      return lines;
   }

   for (const Problem& problem : found_)
   {
      if (problem.plugin == plugin_ && problem.point == point_ && problem.name == record_)
      {
         lines.push_back(label_of(problem.severity, problem.message));
      }
   }

   if (!check_problem_.empty())
   {
      lines.push_back(label_of(PluginNotice::kError, check_problem_));
   }

   if (lines.empty())
   {
      lines.push_back(nodes::label(is_asking_ ? "Checking..." : "No problems", TextStyle::Muted));
   }

   return lines;
}

// -- what the plugins say ---------------------------------------------------------------------------------------------

void PluginDataPanel::look(const PluginData& data, const json::Value& block)
{
   std::string wanted = join({plugin_, point_, record_, preview_}, "\n");

   for (const std::shared_ptr<Document>& document : plugins_.open.workspace().documents())
   {
      wanted += message("|", document->number(), ":", document->revision());
   }

   if (is_asking_ || asked_ == wanted)
   {
      return;
   }

   asked_ = wanted;
   std::optional<PluginPreview> shown = find_by_id(previews(), preview_);
   std::vector<PluginCall> calls = {{"check"}};

   if (shown && !record_.empty() && (shown->points.empty() || contains(shown->points, point_)))
   {
      const ConnectorField& schema = data.schema(plugin_, point_);
      calls.push_back({"preview", {{"preview", shown->id}, {"attach", point_}, {"name", record_},
                                   {"block", schema.complete(object_of(block, schema.start()))}}});
   }

   std::shared_ptr<PluginQuestion> question;

   try
   {
      question = plugins_.open.question(calls);
   }
   catch (const StudioError& e)
   {
      check_problem_ = e.what();
      return;
   }

   is_asking_ = true;
   work_beside([question] { question->run(); }, [this, question, shown, asked = &data]
   {
      is_asking_ = false;

      // The plugins may have been read again meanwhile.
      if (asked == plugins_.open.data())
      {
         take(question->answers(), shown);
      }

      refresh();
   });
}

void PluginDataPanel::take(const std::vector<PluginAnswer>& answers, const std::optional<PluginPreview>& shown)
{
   enum Column : size_t { kSeverity, kPlugin, kMessage, kPoint, kName, kColumns };
   const PluginAnswer& checks = answers.front();
   check_problem_ = checks.error.value_or("");
   found_.clear();

   for (const json::Value& entry : checks.result.array() != nullptr ? *checks.result.array() : json::Array())
   {
      std::vector<std::string> row = entry.array() != nullptr ? entry.array()->texts() : std::vector<std::string>();

      if (row.size() == kColumns)
      {
         found_.push_back({row[kSeverity], row[kPlugin], row[kMessage], row[kPoint], row[kName]});
      }
   }

   if (!shown || record_.empty())
   {
      preview_text_.clear();
   }
   else if (answers.size() == 1)
   {
      preview_text_ = message(shown->title, " does not show ", point_, " records");
   }
   else
   {
      const std::string* text = answers.back().result.text();
      preview_text_ = text != nullptr ? *text : "the preview failed: " + answers.back().error.value_or("");
   }
}

// -- previews and files -----------------------------------------------------------------------------------------------

Node PluginDataPanel::preview_view()
{
   std::vector<PluginPreview> known = previews();

   if (known.empty())
   {
      return nodes::group("Preview", nodes::label("The plugin has no preview", TextStyle::Muted));
   }

   std::vector<std::string> ids = mapped(known, &PluginPreview::id);
   return nodes::group("Preview", nodes::column({
      nodes::choice_at("", mapped(known, &PluginPreview::title), index_of(ids, preview_),
                       [this, ids](int index) { put(preview_)(at(ids, index)); }).with({.key = kPreview}),
      nodes::scroll(nodes::label(preview_text_).with({.key = kPreviewText})).with({.fills = true}),
   }));
}

Node PluginDataPanel::files_view()
{
   std::vector<PluginFormat> known = formats();

   if (known.empty())
   {
      return nodes::group("Files", nodes::label("The plugin has no file format", TextStyle::Muted));
   }

   std::vector<std::string> ids = mapped(known, &PluginFormat::id);
   std::vector<std::string> titles = mapped(known, [](const PluginFormat& one)
   {
      return message(one.title, " (*", one.suffix, ")");
   });
   PluginFormat chosen = find_by_id(known, format_).value_or(known.front());
   return nodes::group("Files", nodes::column({
      nodes::choice_at("", titles, index_of(ids, format_), [this, ids](int index) { put(format_)(at(ids, index)); })
         .with({.key = kFormat}),
      nodes::row({nodes::button("Import...", [this, chosen] { import_file(chosen); })
                     .with({.tip = "Read a file into the plugin's blocks (one undo step)",
                            .enabled = chosen.can_import}),
                  nodes::button("Export...", [this, chosen] { export_file(chosen); })
                     .with({.tip = "Write the plugin's blocks to a file", .enabled = chosen.can_export})}),
   }));
}

void PluginDataPanel::export_file(const PluginFormat& to)
{
   save_file({.title = kExport, .extensions = {plain_ending(to.suffix)}}, [this, to](const std::filesystem::path& file)
   {
      std::shared_ptr<PluginQuestion> question;

      if (!attempt(kExport, [&] { question = plugins_.open.question({{"export", {{"format", to.id}}}}); }))
      {
         return;
      }

      work_beside([question] { question->run(); }, [this, question, file]
      {
         attempt(kExport, [&]
         {
            const std::string* text = question->answers().front().required().text();

            if (text == nullptr)
            {
               throw DocumentError("the format gave no text");
            }

            write_text_file(file, *text);
            say("Exported " + file.filename().string());
         });
      });
   });
}

void PluginDataPanel::import_file(const PluginFormat& from)
{
   open_file({.title = kImport, .extensions = {plain_ending(from.suffix)}},
             [this, from](const std::filesystem::path& file)
   {
      std::shared_ptr<PluginQuestion> question;

      if (!attempt(kImport, [&]
      {
         question = plugins_.open.question({{"read", {{"format", from.id}, {"text", read_text_file(file)}}}});
      }))
      {
         return;
      }

      work_beside([question] { question->run(); }, [this, question, from, name = file.filename().string()]
      {
         attempt(kImport, [&]
         {
            const json::Value& answer = question->answers().front().required();

            if (PluginData* data = plugins_.open.data())
            {
               int changed =
                  data->apply(from.plugin, data->changes_of(from.plugin, answer), message(kImport, " ", name));
               say(message("Imported ", name, ": ", changed, " record(s) changed"));
            }
         });
      });
   });
}

} // namespace jasper
