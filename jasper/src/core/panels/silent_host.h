/// @file
/// A window that is not there: questions are answered from a queue, and cancelled when it is empty. Tests and the
/// command line drive panels with it.
#pragma once

#include <deque>
#include <functional>
#include <memory>
#include <string>
#include <variant>
#include <vector>

#include "panels/panel.h"

namespace jasper
{

class SilentHost : public PanelHost
{
public:
   /// Fills a form in; it is accepted unless this throws.
   using Fill = std::function<void(Panel& form)>;

   /// Agrees to a question.
   struct Yes
   {
   };

   using Answer = std::variant<Yes, std::string, Fill>;

   /// Queues an answer.
   void answer(Answer answer);

   /// What was asked and told, oldest first.
   const std::vector<std::string>& asked() const;

   /// The text on the clipboard.
   const std::string& copied() const;

   /// Runs the work that waits for its time.
   void run_waiting();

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

   /// There is no sound here.
   std::shared_ptr<WaitingWork> play_sound(const PlayableSound& sound) override;
   void open_outside(const std::filesystem::path& path) override;
   void save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) override;
   void choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then) override;
   std::shared_ptr<WaitingWork> later(double seconds, std::function<void()> work) override;

private:
   class Waiting;

   /// The next answer of a type, or null when it is another one or none.
   template <typename Kind>
   std::unique_ptr<Kind> next(const std::string& question);

   std::deque<Answer> answers_;
   std::vector<std::string> asked_;
   std::string copied_;
   std::vector<std::shared_ptr<Waiting>> waiting_;
};

} // namespace jasper
