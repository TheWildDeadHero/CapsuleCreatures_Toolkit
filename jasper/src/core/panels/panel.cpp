/// @file
/// See panel.h.
#include "panels/panel.h"

#include "errors.h"
#include "text.h"
#include "compilers/png_file.h"

namespace jasper
{

std::vector<Panel*> Panel::inner_panels()
{
   return {};
}

void Panel::set_host(PanelHost* host)
{
   host_ = host;

   for (Panel* inner : inner_panels())
   {
      inner->set_host(host);
   }
}

PanelHost* Panel::host() const
{
   return host_;
}

void Panel::refresh() const
{
   if (on_change)
   {
      on_change();
   }
}

void Panel::say(const std::string& line) const
{
   if (on_status)
   {
      on_status(line);
   }
}

bool Panel::attempt(const std::string& title, const std::function<void()>& change) const
{
   try
   {
      change();
   }
   catch (const StudioError& e)
   {
      // Refreshed too, so a field shows the value that stayed.
      refresh();
      tell(title, e.what());
      return false;
   }

   refresh();
   return true;
}

template <typename... Arguments>
std::function<void(Arguments...)> Panel::while_alive(std::function<void(Arguments...)> work) const
{
   return [life = std::weak_ptr<const bool>(life_), work = std::move(work)](Arguments... arguments)
   {
      if (!life.expired())
      {
         work(std::move(arguments)...);
      }
   };
}

void Panel::tell(const std::string& title, const std::string& text) const
{
   if (host_ != nullptr)
   {
      host_->tell(title, text);
   }
}

void Panel::confirm(const std::string& title, const std::string& question, const std::string& action,
                    std::function<void()> then) const
{
   if (host_ != nullptr)
   {
      host_->confirm(title, question, action, while_alive(std::move(then)));
   }
}

void Panel::ask_text(const std::string& title, const std::string& label, const std::string& start,
                     std::function<void(std::string)> then) const
{
   if (host_ != nullptr)
   {
      host_->ask_text(title, label, start, while_alive(std::function<void(std::string)>(
         [then = std::move(then)](std::string text) { then(trimmed(text)); })));
   }
}

void Panel::ask_color(const std::string& title, Rgb start, std::function<void(Rgb)> then) const
{
   if (host_ != nullptr)
   {
      host_->ask_color(title, start, while_alive(std::move(then)));
   }
}

void Panel::show_form(const std::string& title, std::shared_ptr<Panel> form, const std::string& action,
                      std::function<void()> then) const
{
   if (host_ != nullptr)
   {
      form->set_host(host_);
      host_->show_form(title, std::move(form), action, while_alive(std::move(then)));
   }
}

void Panel::open_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const
{
   if (host_ != nullptr)
   {
      host_->open_file(question, while_alive(std::move(then)));
   }
}

void Panel::open_files(const FileQuestion& question,
                       std::function<void(std::vector<std::filesystem::path>)> then) const
{
   if (host_ != nullptr)
   {
      host_->open_files(question, while_alive(std::move(then)));
   }
}

void Panel::save_file(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const
{
   if (host_ != nullptr)
   {
      host_->save_file(question, while_alive(std::move(then)));
   }
}

void Panel::choose_folder(const FileQuestion& question, std::function<void(std::filesystem::path)> then) const
{
   if (host_ != nullptr)
   {
      host_->choose_folder(question, while_alive(std::move(then)));
   }
}

std::shared_ptr<WaitingWork> Panel::later(double seconds, std::function<void()> work) const
{
   return host_ != nullptr ? host_->later(seconds, while_alive(std::move(work))) : nullptr;
}

std::shared_ptr<WaitingWork> Panel::play_sound(const PlayableSound& sound) const
{
   return host_ != nullptr ? host_->play_sound(sound) : nullptr;
}

void Panel::open_outside(const std::filesystem::path& path) const
{
   if (host_ != nullptr)
   {
      host_->open_outside(path);
   }
}

void Panel::work_beside(std::function<void()> work, std::function<void()> then) const
{
   if (host_ != nullptr)
   {
      host_->work_beside(std::move(work), while_alive(std::move(then)));
   }
   else
   {
      work();
      then();
   }
}

std::vector<std::string> PanelHost::picture_endings() const
{
   return {"png"};
}

PixelImage PanelHost::read_picture(const std::filesystem::path& path) const
{
   return png::read(path);
}

FormPanel::FormPanel(std::function<Node(const FormPanel&)> build) : build_(std::move(build))
{
}

Node FormPanel::view()
{
   return build_(*this);
}

} // namespace jasper
