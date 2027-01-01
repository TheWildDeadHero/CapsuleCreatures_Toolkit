/// @file
/// See choice_field.h.
#include "choice_field.h"

#include <MenuItem.h>
#include <PopUpMenu.h>

namespace jasper::app
{

ChoiceField::ChoiceField(const char* name, const std::string& label, uint32 command) :
   BMenuField(name, label.c_str(), new BPopUpMenu("")), command_(command)
{
}

void ChoiceField::set_target(BHandler* target)
{
   target_ = target;
   Menu()->SetTargetForItems(target);
}

void ChoiceField::set_choices(const std::vector<std::string>& choices)
{
   if (choices == choices_)
   {
      return;
   }

   choices_ = choices;
   Menu()->RemoveItems(0, Menu()->CountItems(), true);

   for (const std::string& choice : choices)
   {
      Menu()->AddItem(new BMenuItem(choice.c_str(), command_ != 0 ? new BMessage(command_) : nullptr));
   }

   if (target_ != nullptr)
   {
      Menu()->SetTargetForItems(target_);
   }
}

void ChoiceField::select(int index)
{
   if (BMenuItem* item = Menu()->ItemAt(index))
   {
      item->SetMarked(true);
   }
   else if (BMenuItem* marked = Menu()->FindMarked())
   {
      marked->SetMarked(false);
   }
}

int ChoiceField::selected() const
{
   BMenuItem* marked = Menu()->FindMarked();
   return marked != nullptr ? Menu()->IndexOf(marked) : -1;
}

} // namespace jasper::app
