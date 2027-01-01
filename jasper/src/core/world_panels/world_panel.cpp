/// @file
/// See world_panel.h.
#include "world_panels/world_panel.h"

#include "errors.h"
#include "text.h"

namespace jasper
{

WorldPanel::WorldPanel(World& world) : world_(world)
{
}

World& WorldPanel::world() const
{
   return world_;
}

const json::Object& WorldPanel::data() const
{
   return world_.file().data();
}

Document* WorldPanel::undo_target() const
{
   bool has_history = last_changed_ != nullptr && (last_changed_->undo_label() || last_changed_->redo_label());
   return has_history ? last_changed_ : &world_.file();
}

std::optional<std::string> WorldPanel::undo_label() const
{
   Document* target = undo_target();
   return target != nullptr ? target->undo_label() : std::nullopt;
}

std::optional<std::string> WorldPanel::redo_label() const
{
   Document* target = undo_target();
   return target != nullptr ? target->redo_label() : std::nullopt;
}

void WorldPanel::undo()
{
   if (Document* target = undo_target())
   {
      target->undo();
      refresh();
   }
}

void WorldPanel::redo()
{
   if (Document* target = undo_target())
   {
      target->redo();
      refresh();
   }
}

void WorldPanel::appear(const std::optional<std::string>&)
{
}

void WorldPanel::leave()
{
}

bool WorldPanel::edit(const std::string& label, Document& document, const std::function<void()>& work)
{
   last_changed_ = &document;
   bool is_done = attempt(label, work);

   if (on_edit)
   {
      on_edit();
   }

   return is_done;
}

bool WorldPanel::change(const std::string& label, Document& document, const Change& work)
{
   int revision = document.revision();
   bool is_done = edit(label, document, [&]
   {
      document.edit(label, [&] { work(document.edit_data()); });
   });

   if (is_done && document.revision() == revision)
   {
      say(message(label, ": nothing to change"));
   }

   return is_done;
}

bool WorldPanel::checked_change(const std::string& label, Document& document, const Change& work,
                                const std::function<std::optional<std::string>()>& problem)
{
   std::optional<std::string> before = problem();

   return edit(label, document, [&]
   {
      // A group that throws leaves no step behind. The check runs after the document's own edit: only then does its
      // revision tell the compilers to read it again.
      EditGroup::run([&]
      {
         document.edit(label, [&] { work(document.edit_data()); });
         std::optional<std::string> found = problem();

         if (found && found != before)
         {
            throw DocumentError(*found);
         }
      });
   });
}

bool WorldPanel::change(const std::string& label, const Change& work)
{
   return change(label, world_.file(), work);
}

} // namespace jasper
