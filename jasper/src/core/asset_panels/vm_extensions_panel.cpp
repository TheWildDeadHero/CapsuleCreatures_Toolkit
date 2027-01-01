/// @file
/// See vm_extensions_panel.h.
#include "asset_panels/vm_extensions_panel.h"

#include <algorithm>

#include "files.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kSideWidth = 44;
constexpr const char* kEveryTable = "(every table)";
constexpr const char* kNone = "-";

const std::vector<std::string> kColumns = {"Table", "Id", "Name", "Kind", "Owner", "Waits", "Bytes", "GBA bytes",
                                           "Uses", "Implemented", "Milestone"};

/// Any file, for records without an ending of their own.
const std::vector<std::string> kAnyFile = {};

template <typename Number>
std::string text_or_none(const std::optional<Number>& number)
{
   return number ? message(*number) : kNone;
}

std::vector<std::string> cells_of(const VmRow& row)
{
   std::string bytes = row.bytes ? message(*row.bytes)
                                 : row.owner_bytes ? message(*row.owner_bytes, " (owner)") : kNone;
   return {row.table, vm_manifest::shown(row.op.id), row.op.name, row.op.kind, row.op.owner,
           row.op.waits ? "yes" : "", text_or_none(row.op.size), bytes, text_or_none(row.uses),
           !row.is_implemented ? kNone : *row.is_implemented ? "yes" : "no", row.milestone};
}

std::vector<std::string> texts_of(const std::vector<std::filesystem::path>& paths)
{
   std::vector<std::string> texts;
   std::ranges::transform(paths, std::back_inserter(texts), [](const auto& path) { return path.string(); });
   return texts;
}

std::string name_of(const std::string& path)
{
   return std::filesystem::path(path).filename().string();
}

} // namespace

VmExtensionsPanel::VmExtensionsPanel(AssetSession& session) : AssetPanel(session)
{
}

Node VmExtensionsPanel::view()
{
   return nodes::split(true, {files_view().with({.width = kSideWidth}), ops_view().with({.fills = true}),
                              details().with({.width = kSideWidth})}).with({.fills = true});
}

void VmExtensionsPanel::load(const VmExtensions::Files& files)
{
   if (attempt("VM extensions", [&] { extensions_ = std::make_unique<VmExtensions>(files); }))
   {
      files_ = files;
      table_.clear();
      row_ = 0;
      refresh();
      say(message("Extensions: ", extensions_->rows().size(), " ops in ", files.manifests.size(), " manifests"));
   }
}

Node VmExtensionsPanel::files_view()
{
   bool is_open = extensions_ != nullptr;
   std::string engine = session().engine().string();
   std::vector<ListEntry> names;
   std::vector<std::vector<std::string>> summary;
   std::vector<std::vector<std::string>> classes;

   auto add = [&](const std::string& kind, const std::string& path)
   {
      names.push_back({.id = path, .text = message(kind, ": ", name_of(path)), .tip = path});
   };
   std::ranges::for_each(files_.manifests, [&](const std::string& path) { add("manifest", path); });
   std::ranges::for_each(files_.usage, [&](const std::string& path) { add("usage", path); });

   if (!files_.sizes.empty())
   {
      add("sizes", files_.sizes);
   }

   for (const VmSummary& one : is_open ? extensions_->summary() : std::vector<VmSummary>())
   {
      summary.push_back({one.table, message(one.ops), message(one.generic),
                         message(one.aliases, " (", one.alias_percent(), "%)"), message(one.natives),
                         message(one.proven), text_or_none(one.unused)});
   }

   for (const VmNativeClass& one : is_open ? extensions_->native_classes() : std::vector<VmNativeClass>())
   {
      classes.push_back({one.label, message(one.natives), message(one.uses)});
   }

   return nodes::column({
      nodes::row({
         nodes::button("Open manifests...", [this]
         {
            open_files({"Open VM extension manifests", {"json"}}, [this](const auto& paths)
            {
               load({texts_of(paths), {}});
            });
         }).with({.tip = "Read capsule.vm-ext/1 manifests (one game's)"}),
         nodes::button("Open game...", [this] { ask_game(); })
            .with({.tip = "A game's script natives: its import's content folder, then its build folder"}),
      }),
      nodes::row({
         nodes::button("Sample", [this, engine] { load(VmExtensions::sample(engine)); })
            .with({.tip = "The engine sandbox's manifest (simple shapes)"}),
         nodes::button("Script sample", [this, engine] { load(VmExtensions::script_sample(engine)); })
            .with({.tip = "The engine's field script VM with its natives sample (simple shapes)"}),
      }),
      nodes::row({
         nodes::button("Add usage...", [this]
         {
            open_files({"Add usage records", {"json"}}, [this](const auto& paths)
            {
               VmExtensions::Files files = files_;
               std::ranges::copy(texts_of(paths), std::back_inserter(files.usage));
               load(files);
            });
         }).with({.tip = "The banks' usage records (capsule.vm-usage/1)", .enabled = is_open}),
         nodes::button("Add GBA sizes...", [this]
         {
            open_file({"Add GBA sizes", kAnyFile}, [this](const std::filesystem::path& path)
            {
               VmExtensions::Files files = files_;
               files.sizes = path.string();
               load(files);
            });
         }).with({.tip = "An nm -S -C listing of a GBA build", .enabled = is_open}),
      }),
      nodes::list(std::move(names), "", [](const std::string&) {}).with({.key = "files", .fills = true}),
      nodes::table({"Table", "Ops", "Generic", "Aliases", "Natives", "Proven", "Unused"}, summary)
         .with({.key = "summary", .fills = true}),
      nodes::table({"Natives by class", "Natives", "Uses"}, classes).with({.key = "classes", .fills = true}),
   });
}

std::vector<const VmRow*> VmExtensionsPanel::shown_rows() const
{
   return extensions_ != nullptr ? extensions_->filtered(table_, VmExtensions::filters()[filter_].second, search_)
                                 : std::vector<const VmRow*>();
}

void VmExtensionsPanel::pick(const std::function<void()>& change)
{
   change();
   row_ = 0;
   refresh();
}

Node VmExtensionsPanel::ops_view()
{
   std::vector<std::string> tables = {kEveryTable};
   std::vector<std::string> filters;
   std::vector<std::vector<std::string>> cells;

   if (extensions_ != nullptr)
   {
      std::ranges::copy(extensions_->tables(), std::back_inserter(tables));
   }

   std::ranges::transform(VmExtensions::filters(), std::back_inserter(filters), &VmExtensions::Filter::first);
   std::ranges::transform(shown_rows(), std::back_inserter(cells), [](const VmRow* row) { return cells_of(*row); });

   Node table = nodes::table(kColumns, cells);
   auto& rows = std::get<TableNode>(table.kind);
   rows.selected = cells.empty() ? -1 : static_cast<int>(std::min(row_, cells.size() - 1));
   rows.select = [this](int row)
   {
      row_ = static_cast<size_t>(std::max(row, 0));
      refresh();
   };

   return nodes::column({
      nodes::row({
         nodes::choice("", tables, table_.empty() ? kEveryTable : table_, [this](const std::string& name)
         {
            pick([&] { table_ = name == kEveryTable ? "" : name; });
         }).with({.key = "table"}),
         nodes::choice_at("", std::move(filters), static_cast<int>(filter_), [this](int place)
         {
            pick([&] { filter_ = static_cast<size_t>(place); });
         }).with({.key = "kind"}),
         nodes::text("Name or reason", search_, [this](const std::string& text) { pick([&] { search_ = text; }); })
            .with({.key = "search", .fills = true}),
      }),
      table.with({.key = kOps, .fills = true}),
   });
}

Node VmExtensionsPanel::details()
{
   std::vector<const VmRow*> rows = shown_rows();
   std::vector<Node> checks;

   if (extensions_ != nullptr)
   {
      for (const std::string& error : extensions_->errors())
      {
         checks.push_back(nodes::label(message("error: ", error), TextStyle::Error));
      }

      for (const std::string& warning : extensions_->warnings())
      {
         checks.push_back(nodes::label(message("warning: ", warning), TextStyle::Warning));
      }

      if (checks.empty())
      {
         checks.push_back(nodes::label("Checks: no errors, no warnings."));
      }
   }

   std::string op = row_ < rows.size() ? join(rows[row_]->lines(), "\n") : "";
   return nodes::column({
      nodes::scroll(nodes::label(op).with({.key = "op"})).with({.fills = true}),
      nodes::scroll(nodes::column(std::move(checks))).with({.fills = true}),
      nodes::button("Copy report", [this]
      {
         if (host() != nullptr)
         {
            host()->copy_text(extensions_->report());
            say("Extensions: the natives' report is on the clipboard");
         }
      }).with({.tip = "The natives with their reasons, owners and sizes", .enabled = extensions_ != nullptr}),
   });
}

void VmExtensionsPanel::ask_game()
{
   FileQuestion content_question = {.title = "The game's imported content", .extensions = {}};
   choose_folder(content_question, [this](const std::filesystem::path& content)
   {
      // Its build folder adds the uses; without one the natives alone are shown.
      open_game({content.string()});
      FileQuestion build_question = {.title = "The game's build folder (Cancel: none)", .extensions = {}};
      choose_folder(build_question, [this, content](const std::filesystem::path& build)
      {
         open_game({content.string(), build.string()});
      });
   });
}

void VmExtensionsPanel::open_game(const std::vector<std::string>& folders)
{
   VmExtensions::Files files = VmExtensions::of_game(session().engine().string(), folders);

   if (files.manifests.size() > 1)
   {
      load(files);
   }
   else
   {
      say(message("Open game: no ", VmExtensions::kNativesFile, " under ", join(folders, ", ")));
   }
}

} // namespace jasper
