/// @file
/// Work handed to a window from another thread. Every Haiku window runs in a thread of its own, and an open world
/// belongs to the main window's: a dialog never touches it, it sends the main window a task to run.
#pragma once

#include <functional>

#include <Message.h>
#include <Messenger.h>

namespace jasper::app
{

/// Message that carries a task.
inline constexpr uint32 kRunTask = 'jTsk';

/// Work to run in a window's thread. Its argument is the message that brought it, to which an alert adds its answer.
using Task = std::function<void(const BMessage& message)>;

/// A message carrying a task, for an alert or a messenger. Whoever gets it runs it once, with run_task().
BMessage* new_task_message(Task task);

/// Sends a task to a window. One that is gone by then drops it.
void send_task(const BMessenger& window, Task task);

/// Runs the task of a message.
void run_task(const BMessage& message);

} // namespace jasper::app
