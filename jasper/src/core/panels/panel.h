/// @file
/// A part of the Studio without its window: its state, what it shows and what its controls do.
///
/// No question waits for its answer: a Haiku window has a thread of its own, and one that waits stops drawing. A panel
/// hands over the function that goes on with the answer. A cancelled question calls nothing.
#pragma once

#include <cstdint>
#include <filesystem>
#include <functional>
#include <memory>
#include <string>
#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"
#include "panels/node.h"

namespace jasper
{

/// What a file dialog offers.
struct FileQuestion
{
   std::string title;
   std::vector<std::string> extensions;   ///< File name endings offered, without the point, such as "json".
   std::filesystem::path folder = {};     ///< The folder it starts in (empty: the one used last).
   std::string name = {};                 ///< The name a new file starts with.
};

/// Work that waits for its time, or a sound that plays.
class WaitingWork
{
public:
   virtual ~WaitingWork() = default;

   /// Drops the work, if it has not run yet; stops the sound.
   virtual void cancel() = 0;
};

/// Holds one piece of waiting work at most: the next one, or the end of this, drops it.
class SingleWait
{
public:
   SingleWait() = default;
   SingleWait(const SingleWait&) = delete;
   SingleWait& operator=(const SingleWait&) = delete;

   ~SingleWait()
   {
      clear();
   }

   void set(std::shared_ptr<WaitingWork> work)
   {
      clear();
      work_ = std::move(work);
   }

   void clear()
   {
      if (std::shared_ptr<WaitingWork> work = std::move(work_))
      {
         work->cancel();
      }
   }

private:
   std::shared_ptr<WaitingWork> work_;
};

/// Sound to play: 16-bit samples, left and right in turn.
struct PlayableSound
{
   int rate;   ///< Samples a second.
   std::shared_ptr<const std::vector<int16_t>> samples;
};

/// What a panel asks of the window it is in.
class PanelHost
{
public:
   virtual ~PanelHost() = default;

   /// Shows a message.
   virtual void tell(const std::string& title, const std::string& message) = 0;

   /// Asks whether to go ahead.
   /// @param action  the label of the button that does
   virtual void confirm(const std::string& title, const std::string& question, const std::string& action,
                        std::function<void()> then) = 0;

   virtual void ask_text(const std::string& title, const std::string& label, const std::string& start,
                         std::function<void(std::string)> then) = 0;

   virtual void ask_color(const std::string& title, Rgb start, std::function<void(Rgb)> then) = 0;

   /// Shows a panel in a dialog.
   /// @param action  the label of the button that accepts it
   virtual void show_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                          std::function<void()> then) = 0;

   virtual void open_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) = 0;

   /// Asks for any number of files.
   virtual void open_files(const FileQuestion& question,
                           std::function<void(std::vector<std::filesystem::path>)> then) = 0;
   virtual void save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) = 0;
   virtual void choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then) = 0;

   /// Runs work some time later.
   virtual std::shared_ptr<WaitingWork> later(double seconds, std::function<void()> work) = 0;

   /// Runs work in another thread, so the window goes on meanwhile.
   /// @param work  may touch only what it holds
   /// @param then  goes on in the window's thread
   virtual void work_beside(std::function<void()> work, std::function<void()> then) = 0;

   /// Puts a text on the clipboard.
   virtual void copy_text(const std::string& text) = 0;

   /// Starts a sound; it plays to its end or until it is cancelled. Throws FileError when there is no way to play it.
   virtual std::shared_ptr<WaitingWork> play_sound(const PlayableSound& sound) = 0;

   /// Opens a file or folder with the program the system has for it; throws FileError.
   virtual void open_outside(const std::filesystem::path& path) = 0;

   /// File name endings of the pictures read_picture() knows.
   virtual std::vector<std::string> picture_endings() const;

   /// Reads a picture from any place; throws FileError or ManifestError when it is none. PNG files are read here, and a
   /// system that knows other formats adds them.
   virtual PixelImage read_picture(const std::filesystem::path& path) const;
};

/// A part of the Studio. Its window calls view() again after each change.
class Panel
{
public:
   Panel() = default;
   Panel(const Panel&) = delete;
   Panel& operator=(const Panel&) = delete;
   virtual ~Panel() = default;

   std::function<void()> on_change;                       ///< Called when what it shows may have changed.
   std::function<void(const std::string&)> on_status;     ///< Called with a line for the status bar.

   /// What the panel shows now.
   virtual Node view() = 0;

   /// The panels this one shows inside itself. They get its window.
   virtual std::vector<Panel*> inner_panels();

   /// Sets the window it is in, which must outlive it.
   void set_host(PanelHost* host);

   /// Shows the panel again.
   void refresh() const;

   /// Shows a line in the status bar.
   void say(const std::string& line) const;

protected:
   PanelHost* host() const;

   /// Runs a change; a refusal becomes a message under a title. The panel is shown again either way.
   /// @return whether it went through
   bool attempt(const std::string& title, const std::function<void()>& change) const;

   /// @name Questions
   /// An answer that comes when the panel is gone is dropped. Without a window nothing is asked.
   ///@{
   void tell(const std::string& title, const std::string& message) const;
   void confirm(const std::string& title, const std::string& question, const std::string& action,
                std::function<void()> then) const;

   /// Hands over the text without the blanks around it.
   void ask_text(const std::string& title, const std::string& label, const std::string& start,
                 std::function<void(std::string)> then) const;
   void ask_color(const std::string& title, Rgb start, std::function<void(Rgb)> then) const;
   void show_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                  std::function<void()> then) const;
   void open_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const;
   void open_files(const FileQuestion& question, std::function<void(std::vector<std::filesystem::path>)> then) const;
   void save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const;
   void choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const;
   std::shared_ptr<WaitingWork> later(double seconds, std::function<void()> work) const;
   ///@}

   /// Starts a sound (see PanelHost::play_sound()); null without a window.
   std::shared_ptr<WaitingWork> play_sound(const PlayableSound& sound) const;

   /// Opens a file or folder outside the Studio; throws FileError.
   void open_outside(const std::filesystem::path& path) const;

   /// Runs work in another thread, then goes on in the window's. Without a window both run at once.
   /// @param work  may touch only what it holds, and throws nothing
   void work_beside(std::function<void()> work, std::function<void()> then) const;

private:
   /// A function that does nothing once the panel is gone.
   template <typename... Arguments>
   std::function<void(Arguments...)> while_alive(std::function<void(Arguments...)> work) const;

   PanelHost* host_ = nullptr;

   /// Gone with the panel.
   std::shared_ptr<const bool> life_ = std::make_shared<const bool>(true);
};

/// A panel made of a function, for small forms in dialogs.
class FormPanel : public Panel
{
public:
   /// @param build  gives what it shows; it gets the panel, to show itself again after a change
   explicit FormPanel(std::function<Node(const FormPanel&)> build);

   Node view() override;

private:
   std::function<Node(const FormPanel&)> build_;
};

} // namespace jasper
