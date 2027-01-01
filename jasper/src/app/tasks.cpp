/// @file
/// See tasks.h.
#include "tasks.h"

#include <memory>

namespace jasper::app
{

namespace
{

constexpr const char* kTaskField = "task";

} // namespace

BMessage* new_task_message(Task task)
{
   auto* message = new BMessage(kRunTask);
   message->AddPointer(kTaskField, new Task(std::move(task)));
   return message;
}

void send_task(const BMessenger& window, Task task)
{
   std::unique_ptr<BMessage> message(new_task_message(std::move(task)));

   if (window.SendMessage(message.get()) != B_OK)
   {
      void* unsent = nullptr;
      message->FindPointer(kTaskField, &unsent);
      delete static_cast<Task*>(unsent);
   }
}

void run_task(const BMessage& message)
{
   void* carried = nullptr;

   // A pointer from another program is worthless here, and could be anything.
   if (message.IsSourceRemote() || message.FindPointer(kTaskField, &carried) != B_OK)
   {
      return;
   }

   std::unique_ptr<Task> task(static_cast<Task*>(carried));
   (*task)(message);
}

} // namespace jasper::app
