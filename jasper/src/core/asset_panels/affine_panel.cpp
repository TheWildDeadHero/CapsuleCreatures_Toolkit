/// @file
/// See affine_panel.h.
#include "asset_panels/affine_panel.h"

#include <algorithm>
#include <cstdlib>

#include "assets/animation/affine_animations.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr float kFileWidth = 36;
constexpr float kCommandWidth = 58;
constexpr int kMostSteps = 2000;
constexpr int kZoom = 4;
constexpr const char* kNewName = "anim";
constexpr const char* kHeaderName = "affine_anims.h";

std::string file_name()
{
   return message("anims", affine_animations::kFileEnding);
}

std::string hex(int value)
{
   constexpr int kDigits = 4;
   std::string digits = hex_text(static_cast<uint32_t>(std::abs(value)), kDigits);
   return value < 0 ? "-" + digits : digits;
}

} // namespace

AffinePanel::AffinePanel(AssetSession& session) :
   AssetPanel(session), added_kind_(affine_animations::kinds().front()), shape_(affine_picture::shapes().front()),
   bar_([this] { return step_view(); }, "Step")
{
   adopt(bar_);
}

Document* AffinePanel::own_document()
{
   return affine_.get();
}

void AffinePanel::stop()
{
   bar_.stop();
}

void AffinePanel::documents_changed()
{
   if (affine_ == nullptr)
   {
      start_new();
   }

   simulate();
}

const json::Array& AffinePanel::animations() const
{
   static const json::Array kNone;
   const json::Array* held = affine_ != nullptr ? affine_->data().array("anims") : nullptr;
   return held != nullptr ? *held : kNone;
}

const json::Object* AffinePanel::current() const
{
   return animation_ < animations().size() ? animations()[animation_].object() : nullptr;
}

const json::Array& AffinePanel::commands() const
{
   static const json::Array kNone;
   const json::Object* shown = current();
   const json::Array* held = shown != nullptr ? shown->array("cmds") : nullptr;
   return held != nullptr ? *held : kNone;
}

void AffinePanel::simulate()
{
   steps_.clear();
   animation_ = animations().empty() ? 0 : std::min(animation_, animations().size() - 1);
   command_ = commands().empty() ? 0 : std::min(command_, commands().size() - 1);

   if (const json::Object* shown = current())
   {
      try
      {
         steps_ = affine_run::run(affine_animations::compile_all(*shown), step_count_);
      }
      catch (const StudioError& e)
      {
         say(message("Preview: ", e.what()));
      }
   }

   bar_.set_range(1, std::max(1, static_cast<int>(steps_.size())));
}

void AffinePanel::choose(size_t animation, size_t command)
{
   animation_ = animation;
   command_ = command;
   simulate();
   refresh();
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node AffinePanel::view()
{
   return nodes::split(true, {file_view().with({.width = kFileWidth}), command_view().with({.width = kCommandWidth}),
                              preview().with({.fills = true})}).with({.fills = true});
}

Node AffinePanel::file_view()
{
   std::vector<ListEntry> entries;

   for (const json::Value& one : animations())
   {
      entries.push_back({.id = std::to_string(entries.size()),
                         .text = one.object() != nullptr ? one.object()->text_or("name", "") : ""});
   }

   const json::Object* shown = current();
   bool has_animation = shown != nullptr;

   return nodes::column({
      nodes::label(affine_ == nullptr || is_new_ ? "New file (not saved yet)" : affine_->path().filename().string())
         .with({.key = "file"}),
      nodes::row({
         nodes::button("New", [this] { use(nullptr); }).with({.tip = "A new file with the sample animations"}),
         nodes::button("Open...", [this] { ask_file(); }),
      }),
      nodes::row({
         nodes::button("Save as...", [this] { ask_save(); })
            .with({.tip = "Name the file: the editor saves it with the manifest from then on"}),
         nodes::button("Export C++...", [this] { ask_export(); }).with({.tip = "af::Cmd arrays and their tables"}),
      }),
      nodes::list(std::move(entries), std::to_string(animation_),
                  [this](const std::string& chosen) { choose(place_of(chosen), 0); })
         .with({.key = kAnimations, .fills = true}),
      nodes::text("Name", has_animation ? shown->text_or("name", "") : "",
                  [this](const std::string& name) { rename(trimmed(name)); })
         .with({.key = kName, .enabled = has_animation}),
      nodes::row({
         nodes::button("Add", [this] { add_animation(); }).with({.key = "add animation"}),
         nodes::button("Remove", [this]
         {
            change("Remove affine animation", [this](std::vector<json::Value>& all)
            {
               all.erase(all.begin() + static_cast<std::ptrdiff_t>(animation_));
            });
         }).with({.key = "remove animation", .enabled = has_animation}),
      }),
   });
}

Node AffinePanel::command_view()
{
   std::vector<std::string> problems = affine_ != nullptr ? affine_animations::check(affine_->data())
                                                          : std::vector<std::string>();
   bool has_command = !commands().empty();

   return nodes::column({
      command_table().with({.key = kCommands, .fills = true}),
      nodes::row({
         nodes::choice("", affine_animations::kinds(), added_kind_, [this](const std::string& kind)
         {
            added_kind_ = kind;
            refresh();
         }).with({.key = "kind"}),
         nodes::button("Add", [this] { add_command(); })
            .with({.key = "add command", .tip = "After the chosen command", .enabled = current() != nullptr}),
         nodes::button("Remove", [this]
         {
            change_commands("Remove command", [this](std::vector<json::Value>& all)
            {
               all.erase(all.begin() + static_cast<std::ptrdiff_t>(command_));
            });
         }).with({.key = "remove command", .enabled = has_command}),
         nodes::button("Up", [this] { move_command(-1); }).with({.enabled = has_command}),
         nodes::button("Down", [this] { move_command(1); }).with({.enabled = has_command}),
      }),
      nodes::label(problems.empty() ? "No problems: the C++ export is ready." : join(problems, "\n"),
                   style_of(!problems.empty())).with({.key = kProblems}),
   });
}

Node AffinePanel::command_table()
{
   TableNode table = {};
   table.columns = {{.title = "Kind", .options = affine_animations::kinds()},
                    {.title = "X scale / count / target", .is_text = true},
                    {.title = "Y scale", .is_text = true},
                    {.title = "Rotation", .is_text = true},
                    {.title = "Duration", .is_text = true}};
   table.selected = commands().empty() ? -1 : static_cast<int>(command_);

   for (const json::Value& value : commands())
   {
      const json::Object* entry = value.object();
      std::string kind = entry != nullptr ? entry->text_or("op", "") : "";
      const std::vector<std::string>& fields = affine_animations::fields_of(kind);
      std::vector<TableNode::Cell>& row = table.rows.emplace_back();
      row.push_back({kind});

      for (size_t i = 0; i + 1 < table.columns.size(); i++)
      {
         TableNode::Cell& cell = row.emplace_back();
         cell.is_fixed = i >= fields.size();

         if (!cell.is_fixed && entry->contains(fields[i]))
         {
            cell.text = json::words(entry->get(fields[i]));
         }
      }
   }

   table.select = [this](int row) { choose(animation_, static_cast<size_t>(row)); };
   table.commit = [this](int row, int column, const std::string& text)
   {
      set_cell(static_cast<size_t>(row), static_cast<size_t>(column), text);
   };
   return {std::move(table)};
}

Node AffinePanel::preview()
{
   return nodes::column({
      nodes::row({
         nodes::choice("Shape", affine_picture::shapes(), shape_, [this](const std::string& shape)
         {
            shape_ = shape;
            refresh();
         }),
         nodes::check("Double size", is_double_, [this](bool is_on)
         {
            is_double_ = is_on;
            refresh();
         }),
         nodes::number("Steps", step_count_, 1, kMostSteps, [this](int64_t steps)
         {
            step_count_ = static_cast<int>(steps);
            simulate();
            refresh();
         }),
      }),
      nodes::embedded(bar_).with({.fills = true}),
   });
}

Node AffinePanel::step_view()
{
   if (steps_.empty())
   {
      return nodes::label("No steps to show.");
   }

   auto place = static_cast<size_t>(bar_.frame() - 1);
   const AffineStep& shown = steps_.at(std::min(place, steps_.size() - 1));
   std::vector<std::vector<std::string>> rows;

   for (const AffineStep& step : steps_)
   {
      rows.push_back({std::to_string(step.number), std::to_string(step.command), std::to_string(step.delay),
                      std::to_string(step.loop), hex(step.x_scale), hex(step.y_scale), hex(step.rotation),
                      std::to_string(step.matrix.pa), std::to_string(step.matrix.pb), std::to_string(step.matrix.pc),
                      std::to_string(step.matrix.pd),
                      !step.problem.empty() ? step.problem : step.is_ended ? "ended" : ""});
   }

   Node table = nodes::table({"Step", "Cmd", "Left", "Loop", "X scale", "Y scale", "Rotation", "pa", "pb", "pc", "pd",
                              "Note"}, rows);
   auto& held = std::get<TableNode>(table.kind);
   held.selected = static_cast<int>(place);
   held.select = [this](int row) { bar_.go_to(row + 1); };

   return nodes::split(false, {
      nodes::scroll(nodes::picture(affine_picture::draw(shown.matrix, shape_, is_double_), kZoom)
                       .with({.key = kPicture})).with({.fills = true}),
      table.with({.key = kSteps, .fills = true}),
   }).with({.fills = true});
}

// -- the file ---------------------------------------------------------------------------------------------------------

void AffinePanel::start_new()
{
   affine_ = std::make_shared<Document>(affine_animations::sample(), session().folder() / file_name(),
                                        affine_animations::kSchema);
   is_new_ = true;
   animation_ = 0;
   command_ = 0;
}

void AffinePanel::use(const std::shared_ptr<Document>& opened)
{
   if (opened == nullptr)
   {
      start_new();
   }
   else
   {
      affine_ = opened;
      is_new_ = false;
      animation_ = 0;
      command_ = 0;
   }

   simulate();
   refresh();
}

void AffinePanel::ask_file()
{
   open_file({"Open affine animations", {"json"}}, [this](const std::filesystem::path& path)
   {
      attempt("Open affine animations", [&] { use(session().other_file(path, affine_animations::kSchema)); });
   });
}

void AffinePanel::ask_save()
{
   FileQuestion question = {.title = "Save affine animations", .extensions = {"json"},
                            .folder = affine_->path().parent_path(), .name = file_name()};
   save_file(question, [this](const std::filesystem::path& path)
   {
      if (attempt("Save affine animations", [&] { save_to(path); }))
      {
         say(message("Saved ", path.filename().string()));
      }
   });
}

void AffinePanel::save_to(const std::filesystem::path& path)
{
   if (!is_new_ && real_path(path) == real_path(affine_->path()))
   {
      affine_->save();
      return;
   }

   auto copy = std::make_shared<Document>(affine_->data(), path, affine_animations::kSchema);
   session().add_saved(copy);
   copy->save();
   affine_ = copy;
   is_new_ = false;
}

void AffinePanel::ask_export()
{
   FileQuestion question = {.title = "Export affine animations", .extensions = {"h", "hpp"},
                            .folder = affine_->path().parent_path(), .name = kHeaderName};
   save_file(question, [this](const std::filesystem::path& path)
   {
      attempt("Export affine animations", [&]
      {
         std::string source = is_new_ ? "" : relative_path(affine_->path(), full_path(path).parent_path());
         bool is_written = affine_animations::write_if_changed(
            path, affine_animations::export_header(affine_->data(), source));
         std::string name = path.filename().string();
         say(is_written ? message("Wrote ", name) : message(name, " is up to date"));
      });
   });
}

// -- edits ------------------------------------------------------------------------------------------------------------

bool AffinePanel::change(const std::string& label,
                         const std::function<void(std::vector<json::Value>& all)>& edits) const
{
   return edit_in(*affine_, label, [&] { edits(affine_->edit_data().array_or_new("anims").edit_all()); });
}

bool AffinePanel::change_commands(const std::string& label,
                                  const std::function<void(std::vector<json::Value>& all)>& edits) const
{
   return change(label, [&](std::vector<json::Value>& all)
   {
      edits(all.at(animation_).edit_object()->array_or_new("cmds").edit_all());
   });
}

void AffinePanel::add_animation()
{
   std::vector<std::string> taken;
   std::ranges::transform(animations().objects(), std::back_inserter(taken),
                          [](const json::Object* one) { return one->text_or("name", ""); });
   std::string name = kNewName;

   for (int number = kSecondNumber; contains(taken, name); number++)
   {
      name = message(kNewName, number);
   }

   size_t at = std::min(animation_ + 1, animations().size());

   if (change("Add affine animation", [&](std::vector<json::Value>& all)
       {
          json::Object added = {{"name", name},
                                {"cmds", json::Array{affine_animations::new_command(affine_animations::kEnd)}}};
          all.insert(all.begin() + static_cast<std::ptrdiff_t>(at), std::move(added));
       }))
   {
      choose(at, 0);
   }
}

void AffinePanel::rename(const std::string& name) const
{
   const json::Object* shown = current();

   if (shown == nullptr || name == shown->text_or("name", ""))
   {
      return;
   }

   change("Rename affine animation", [&](std::vector<json::Value>& all)
   {
      for (const json::Value& one : all)
      {
         if (one.object() != nullptr && one.object()->text_or("name", "") == name)
         {
            throw DocumentError(message("an animation is called ", json::repr(name), " already"));
         }
      }

      all.at(animation_).edit_object()->set("name", name);
   });
}

void AffinePanel::add_command()
{
   size_t at = std::min(command_ + 1, commands().size());

   if (change_commands(message("Add ", added_kind_), [&](std::vector<json::Value>& all)
       {
          all.insert(all.begin() + static_cast<std::ptrdiff_t>(at), affine_animations::new_command(added_kind_));
       }))
   {
      choose(animation_, at);
   }
}

void AffinePanel::move_command(int by)
{
   auto to = static_cast<int64_t>(command_) + by;

   if (to < 0 || to >= static_cast<int64_t>(commands().size()))
   {
      return;
   }

   auto place = static_cast<size_t>(to);

   if (change_commands("Move command", [&](std::vector<json::Value>& all) { std::swap(all[command_], all[place]); }))
   {
      choose(animation_, place);
   }
}

void AffinePanel::set_cell(size_t row, size_t column, const std::string& text) const
{
   const json::Object* entry = commands()[row].object();
   std::string kind = entry != nullptr ? entry->text_or("op", "") : "";

   if (column == 0)
   {
      if (text != kind)
      {
         change_commands(message("Make command ", text), [&](std::vector<json::Value>& all)
         {
            all.at(row) = affine_animations::new_command(text);
         });
      }

      return;
   }

   const std::string& field = affine_animations::fields_of(kind).at(column - 1);
   std::optional<int64_t> number = written_number(trimmed(text));

   if (!number)
   {
      refresh();
      say(message(field, ": ", json::repr(text), " is not a number"));
      return;
   }

   change_commands(message("Set ", field), [&](std::vector<json::Value>& all)
   {
      json::Object changed = *all.at(row).object();
      changed.set(field, *number);
      affine_animations::compile(changed);
      all[row] = std::move(changed);
   });
}

} // namespace jasper
