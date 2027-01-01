/// @file
/// See silent_host.h.
#include "panels/silent_host.h"

#include <utility>

#include "errors.h"
#include "text.h"

namespace jasper
{

class SilentHost::Waiting : public WaitingWork
{
public:
   explicit Waiting(std::function<void()> work) : work_(std::move(work))
   {
   }

   void cancel() override
   {
      work_ = nullptr;
   }

   void run()
   {
      if (std::function<void()> work = std::exchange(work_, nullptr))
      {
         work();
      }
   }

private:
   std::function<void()> work_;
};

void SilentHost::answer(Answer answer)
{
   answers_.push_back(std::move(answer));
}

const std::vector<std::string>& SilentHost::asked() const
{
   return asked_;
}

void SilentHost::run_waiting()
{
   for (const std::shared_ptr<Waiting>& waiting : std::exchange(waiting_, {}))
   {
      waiting->run();
   }
}

template <typename Kind>
std::unique_ptr<Kind> SilentHost::next(const std::string& question)
{
   asked_.push_back(question);

   if (answers_.empty())
   {
      return nullptr;
   }

   Answer answer = std::move(answers_.front());
   answers_.pop_front();
   Kind* held = std::get_if<Kind>(&answer);
   return held != nullptr ? std::make_unique<Kind>(std::move(*held)) : nullptr;
}

void SilentHost::tell(const std::string& title, const std::string& text)
{
   asked_.push_back(message(title, ": ", text));
}

void SilentHost::confirm(const std::string& title, const std::string& question, const std::string&,
                         std::function<void()> then)
{
   if (next<Yes>(message(title, ": ", question)))
   {
      then();
   }
}

void SilentHost::ask_text(const std::string& title, const std::string& label, const std::string&,
                          std::function<void(std::string)> then)
{
   if (auto text = next<std::string>(message(title, ": ", label)))
   {
      then(*text);
   }
}

void SilentHost::ask_color(const std::string& title, Rgb, std::function<void(Rgb)> then)
{
   if (auto text = next<std::string>(title))
   {
      if (std::optional<Rgb> color = Rgb::parse(*text))
      {
         then(*color);
      }
   }
}

void SilentHost::show_form(const std::string& title, std::shared_ptr<Panel> form, const std::string&,
                           std::function<void()> then)
{
   auto fill = next<Fill>(title);

   if (fill == nullptr)
   {
      return;
   }

   try
   {
      (*fill)(*form);
   }
   catch (const StudioError& e)
   {
      asked_.push_back(e.what());
      return;
   }

   then();
}

void SilentHost::open_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then)
{
   if (auto text = next<std::string>(question.title); text != nullptr && !text->empty())
   {
      then(*text);
   }
}

void SilentHost::open_files(const FileQuestion& question,
                            std::function<void(std::vector<std::filesystem::path>)> then)
{
   open_file(question, [&](const std::filesystem::path& file) { then({file}); });
}

void SilentHost::work_beside(std::function<void()> work, std::function<void()> then)
{
   work();
   then();
}

std::shared_ptr<WaitingWork> SilentHost::play_sound(const PlayableSound&)
{
   throw FileError("no sound device");
}

void SilentHost::open_outside(const std::filesystem::path& path)
{
   asked_.push_back(message("Open: ", path.filename().string()));
}

void SilentHost::copy_text(const std::string& text)
{
   copied_ = text;
}

const std::string& SilentHost::copied() const
{
   return copied_;
}

void SilentHost::save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then)
{
   open_file(question, std::move(then));
}

void SilentHost::choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then)
{
   open_file(question, std::move(then));
}

std::shared_ptr<WaitingWork> SilentHost::later(double, std::function<void()> work)
{
   waiting_.push_back(std::make_shared<Waiting>(std::move(work)));
   return waiting_.back();
}

} // namespace jasper
