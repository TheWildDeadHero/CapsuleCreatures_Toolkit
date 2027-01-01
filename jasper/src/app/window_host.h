/// @file
/// The questions of the pages, asked with Haiku's dialogs. The answers come back to the window's thread.
#pragma once

#include <atomic>
#include <memory>
#include <thread>
#include <vector>

#include <FilePanel.h>
#include <Message.h>
#include <Window.h>

#include "panels/panel.h"

namespace jasper::app
{

/// Message with the file chosen in a file dialog: the window passes it to WindowHost::file_chosen().
inline constexpr uint32 kFileChosen = 'jFil';

class WindowHost : public PanelHost
{
public:
   /// @param window  the window that owns the pages, which must outlive the host
   explicit WindowHost(BWindow& window);
   ~WindowHost() override;

   void tell(const std::string& title, const std::string& message) override;
   void confirm(const std::string& title, const std::string& question, const std::string& action,
                std::function<void()> then) override;
   void ask_text(const std::string& title, const std::string& label, const std::string& start,
                 std::function<void(std::string)> then) override;
   void ask_color(const std::string& title, Rgb start, std::function<void(Rgb)> then) override;
   void show_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                  std::function<void()> then) override;
   void open_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) override;
   void open_files(const FileQuestion& question,
                   std::function<void(std::vector<std::filesystem::path>)> then) override;
   void work_beside(std::function<void()> work, std::function<void()> then) override;
   void copy_text(const std::string& text) override;
   std::shared_ptr<WaitingWork> play_sound(const PlayableSound& sound) override;
   void open_outside(const std::filesystem::path& path) override;
   std::vector<std::string> picture_endings() const override;

   /// Reads a picture with the system's translators.
   PixelImage read_picture(const std::filesystem::path& path) const override;
   void save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) override;
   void choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then) override;
   std::shared_ptr<WaitingWork> later(double seconds, std::function<void()> work) override;

   /// Goes on with the file the user chose.
   void file_chosen(const BMessage& message);

private:
   /// The file dialog shown last, with what goes on after it.
   struct FileDialog;

   /// @param kind  what can be chosen: B_FILE_NODE or B_DIRECTORY_NODE
   void ask_file(file_panel_mode mode, uint32 kind, bool is_several, const FileQuestion& question,
                 std::function<void(std::vector<std::filesystem::path>)> then);

   /// A thread that runs work beside the window's.
   struct Helper
   {
      std::thread thread;
      std::shared_ptr<std::atomic<bool>> is_done;
   };

   /// Takes the threads back that are done.
   /// @param is_last  whether to wait for the others too
   void collect_helpers(bool is_last);

   BWindow& window_;
   std::vector<Helper> helpers_;
   std::unique_ptr<FileDialog> files_;
};

} // namespace jasper::app
