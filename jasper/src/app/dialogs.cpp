/// @file
/// See dialogs.h.
#include "dialogs.h"

#include <atomic>

#include <Alert.h>
#include <Button.h>
#include <CheckBox.h>
#include <ColorControl.h>
#include <GroupLayout.h>
#include <GroupView.h>
#include <Invoker.h>
#include <LayoutBuilder.h>
#include <ScrollBar.h>
#include <ScrollView.h>
#include <StringView.h>
#include <TextControl.h>

#include "choice_field.h"
#include "tasks.h"
#include "text.h"

namespace jasper::app::dialogs
{

namespace
{

constexpr uint32 kAccept = 'jAcc';

/// Field of an alert's message with the number of the button pressed.
constexpr const char* kWhich = "which";

/// The buttons of the question about unsaved changes, left to right.
enum SaveButton : int32
{
   kCancelButton,
   kDiscardButton,
   kSaveButton,
};

rgb_color to_native(Rgb color)
{
   return make_color(color.r, color.g, color.b);
}

/// A dialog around some controls, with an OK and a Cancel button. It runs in its own thread, so what it reads from its
/// controls goes to the window that asked as a task.
class FormDialog : public BWindow
{
public:
   /// Reads the controls: the work to do with the answer, or an empty function to stay open.
   using Read = std::function<std::function<void()>()>;

   FormDialog(BWindow& owner, const std::string& title, BView* content, Read read) :
      BWindow(BRect(), title.c_str(), B_TITLED_WINDOW_LOOK, B_MODAL_APP_WINDOW_FEEL,
              B_NOT_ZOOMABLE | B_NOT_RESIZABLE | B_ASYNCHRONOUS_CONTROLS | B_AUTO_UPDATE_SIZE_LIMITS |
              B_CLOSE_ON_ESCAPE),
      owner_(&owner), read_(std::move(read))
   {
      auto* accept = new BButton("accept", "OK", new BMessage(kAccept));
      auto* cancel = new BButton("cancel", "Cancel", new BMessage(B_QUIT_REQUESTED));

      BLayoutBuilder::Group<>(this, B_VERTICAL)
         .SetInsets(B_USE_WINDOW_SPACING)
         .Add(content)
         .AddGroup(B_HORIZONTAL)
            .AddGlue()
            .Add(cancel)
            .Add(accept)
         .End();

      SetDefaultButton(accept);
      CenterIn(front_frame(owner));
   }

   void MessageReceived(BMessage* message) override
   {
      if (message->what != kAccept)
      {
         BWindow::MessageReceived(message);
         return;
      }

      if (std::function<void()> answer = read_())
      {
         send_task(owner_, [answer = std::move(answer)](const BMessage&) { answer(); });
         PostMessage(B_QUIT_REQUESTED);
      }
   }

private:
   BMessenger owner_;
   Read read_;
};

/// Every window's thread may ask.
std::atomic<const BWindow*> front_window = nullptr;

} // namespace

void set_front(BWindow& window)
{
   front_window = &window;
}

BRect front_frame(const BWindow& owner)
{
   const BWindow* front = front_window;
   return front != nullptr ? front->Frame() : owner.Frame();
}

void tell(const std::string& title, const std::string& text)
{
   auto* alert = new BAlert(title.c_str(), text.c_str(), "Close");
   alert->SetFlags(alert->Flags() | B_CLOSE_ON_ESCAPE);
   alert->Go(nullptr);
}

void confirm(BWindow& owner, const std::string& title, const std::string& question, const std::string& action,
             std::function<void()> then)
{
   auto* alert = new BAlert(title.c_str(), question.c_str(), "Cancel", action.c_str(), nullptr, B_WIDTH_AS_USUAL,
                            B_WARNING_ALERT);
   alert->SetShortcut(0, B_ESCAPE);
   alert->Go(new BInvoker(new_task_message([then = std::move(then)](const BMessage& answer)
   {
      if (answer.GetInt32(kWhich, 0) != 0)
      {
         then();
      }
   }), &owner));
}

void ask_to_save(BWindow& owner, std::function<void(SaveAnswer)> then)
{
   auto* alert = new BAlert("Unsaved changes", "Save the changes to this game?", "Cancel", "Don't save", "Save",
                            B_WIDTH_AS_USUAL, B_OFFSET_SPACING, B_WARNING_ALERT);
   alert->SetShortcut(kCancelButton, B_ESCAPE);
   alert->Go(new BInvoker(new_task_message([then = std::move(then)](const BMessage& answer)
   {
      int32 which = answer.GetInt32(kWhich, kCancelButton);
      then(which == kSaveButton ? SaveAnswer::Save : which == kDiscardButton ? SaveAnswer::Discard
                                                                            : SaveAnswer::Cancel);
   }), &owner));
}

void ask_name(BWindow& owner, const std::string& title, const std::string& label, const std::string& start,
              std::function<void(std::string)> then)
{
   /// Characters the box shows at least.
   constexpr float kShownCharacters = 28;
   auto* box = new BTextControl("name", (label + ":").c_str(), start.c_str(), nullptr);
   box->TextView()->SetExplicitMinSize(BSize(be_plain_font->StringWidth("n") * kShownCharacters, B_SIZE_UNSET));

   auto* dialog = new FormDialog(owner, title, box, [box, then]() -> std::function<void()>
   {
      std::string name = trimmed(box->Text());
      return name.empty() ? std::function<void()>() : [then, name] { then(name); };
   });
   box->MakeFocus();
   box->TextView()->SelectAll();
   dialog->Show();
}

void ask_choice(BWindow& owner, const std::string& title, const std::string& label,
                const std::vector<std::string>& choices, std::function<void(int)> then)
{
   auto* field = new ChoiceField("choice", label + ":", 0);
   field->set_choices(choices);
   field->select(0);

   (new FormDialog(owner, title, field, [field, then]() -> std::function<void()>
   {
      return [then, index = field->selected()] { then(index); };
   }))->Show();
}

void ask_names(BWindow& owner, const std::string& title, const std::string& label,
               const std::vector<std::string>& names, const std::vector<std::string>& ticked,
               std::function<void(std::vector<std::string>)> then)
{
   /// Rows and characters the list shows before it scrolls.
   constexpr float kShownRows = 12;
   constexpr float kShownCharacters = 36;

   auto* list = new BGroupView(B_VERTICAL, 0);
   list->GroupLayout()->SetInsets(B_USE_SMALL_SPACING);
   std::vector<BCheckBox*> boxes;

   for (const std::string& name : names)
   {
      auto* box = new BCheckBox(name.c_str(), name.c_str(), nullptr);
      box->SetValue(contains(ticked, name) ? B_CONTROL_ON : B_CONTROL_OFF);
      list->AddChild(box);
      boxes.push_back(box);
   }

   list->GroupLayout()->AddItem(BSpaceLayoutItem::CreateGlue());
   float row = boxes.empty() ? 0 : boxes.front()->PreferredSize().Height() + 1;
   auto* scroller = new BScrollView("names", list, 0, false, true);
   scroller->SetExplicitMinSize(BSize(be_plain_font->StringWidth("n") * kShownCharacters,
                                      row * std::min(kShownRows, static_cast<float>(boxes.size() + 1))));
   scroller->ScrollBar(B_VERTICAL)->SetSteps(row, row * kShownRows);

   auto* content = new BGroupView(B_VERTICAL);
   content->AddChild(new BStringView("label", label.c_str()));
   content->AddChild(scroller);

   (new FormDialog(owner, title, content, [boxes, names, then]() -> std::function<void()>
   {
      std::vector<std::string> chosen;

      for (size_t i = 0; i < names.size(); i++)
      {
         if (boxes[i]->Value() == B_CONTROL_ON)
         {
            chosen.push_back(names[i]);
         }
      }

      return [then, chosen] { then(chosen); };
   }))->Show();
}

void ask_color(BWindow& owner, const std::string& title, Rgb start, std::function<void(Rgb)> then)
{
   /// Pixels per color cell of the control.
   constexpr float kCellSize = 6;
   auto* control = new BColorControl(B_ORIGIN, B_CELLS_32x8, kCellSize, "color");
   control->SetValue(to_native(start));

   (new FormDialog(owner, title, control, [control, then]() -> std::function<void()>
   {
      rgb_color chosen = control->ValueAsColor();
      return [then, color = Rgb{chosen.red, chosen.green, chosen.blue}] { then(color); };
   }))->Show();
}

} // namespace jasper::app::dialogs
