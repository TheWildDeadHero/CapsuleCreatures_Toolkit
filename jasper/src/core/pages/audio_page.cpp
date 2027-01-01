/// @file
/// See audio_page.h.
#include "pages/audio_page.h"

#include <algorithm>

#include "audio/audio_entries.h"
#include "audio_panels/instrument_panel.h"
#include "audio_panels/midi_panel.h"
#include "audio_panels/sample_panel.h"
#include "audio_panels/song_panel.h"
#include "audio_panels/sound_panel.h"
#include "collections.h"
#include "compilers/audio/audio_manifest.h"
#include "compilers/audio/audio_rules.h"
#include "errors.h"
#include "files.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kUsualName = "audio.json";
constexpr const char* kEnding = "json";
constexpr float kProblemsHeight = 4;

/// @name What the menu and its questions are called
///@{
constexpr const char* kNew = "New audio manifest";
constexpr const char* kOpen = "Open audio manifest";
constexpr const char* kSaveAs = "Save audio manifest as";
constexpr const char* kShowFolder = "Show the render folder";
///@}

constexpr const char* kPoints = "\u2026";

} // namespace

AudioPage::AudioPage()
{
   panels_.push_back(std::make_unique<SongPanel>(*this));
   panels_.push_back(std::make_unique<InstrumentPanel>(*this));
   panels_.push_back(std::make_unique<SamplePanel>(*this));
   panels_.push_back(std::make_unique<MidiPanel>(*this));
   panels_.push_back(std::make_unique<SoundPanel>(*this));

   for (const std::unique_ptr<AudioPanel>& panel : panels_)
   {
      panel->on_change = [this] { refresh(); };
      panel->on_status = [this](const std::string& line) { say(line); };
   }
}

AudioPage::~AudioPage() = default;

Document* AudioPage::document() const
{
   return document_.get();
}

const std::vector<std::string>& AudioPage::problems() const
{
   return problems_;
}

const std::string& AudioPage::tab() const
{
   return tab_;
}

std::string AudioPage::id() const
{
   return "audio";
}

std::string AudioPage::title() const
{
   return "Audio";
}

std::string AudioPage::file_key() const
{
   return "audio";
}

// -- tabs -------------------------------------------------------------------------------------------------------------

std::vector<Panel*> AudioPage::inner_panels()
{
   return mapped(panels_, [](const std::unique_ptr<AudioPanel>& panel) -> Panel* { return panel.get(); });
}

AudioPanel& AudioPage::front() const
{
   return **std::ranges::find(panels_, tab_, [](const auto& panel) { return panel->id(); });
}

void AudioPage::show_tab(const std::string& id)
{
   if (id != tab_)
   {
      front().stop();
      tab_ = id;
   }

   refresh();
}

void AudioPage::leave()
{
   front().stop();
}

Node AudioPage::view()
{
   if (document_ == nullptr)
   {
      return nodes::column({
         nodes::label("This game has no audio yet", TextStyle::Heading),
         nodes::label("An audio manifest holds the game's songs, instruments, samples and sounds. The Audio menu makes "
                      "or opens one."),
      });
   }

   // Every change of the manifest shows the page again, so a changed one is seen here.
   check();
   std::vector<TabsNode::Tab> tabs = mapped(panels_, [](const std::unique_ptr<AudioPanel>& panel)
   {
      return TabsNode::Tab{panel->id(), panel->title()};
   });
   return nodes::column({
      nodes::tabs(std::move(tabs), tab_, nodes::embedded(front()).with({.key = tab_, .fills = true}),
                  [this](const std::string& id) { show_tab(id); }).with({.fills = true}),
      problem_list(),
   }).with({.fills = true});
}

Node AudioPage::problem_list() const
{
   std::vector<Node> lines = {nodes::label("No problems: the build's audio compiler takes this manifest",
                                           TextStyle::Muted)};

   if (!problems_.empty())
   {
      lines = mapped(problems_, [](const std::string& problem) { return nodes::label(problem, TextStyle::Error); });
   }

   return nodes::scroll(nodes::column(std::move(lines)))
      .with({.key = "problems", .tip = "What the audio compiler finds in the manifest (the build refuses these)",
             .height = kProblemsHeight});
}

// -- the document -----------------------------------------------------------------------------------------------------

void AudioPage::open_file(const std::filesystem::path& path)
{
   document_ = workspace()->open(path, audio::rules::kSchema, Document::open_keeping_layout);
   checked_revision_.reset();
   forget();
}

void AudioPage::close_file()
{
   document_.reset();
   problems_.clear();
   checks_++;
   forget();
}

void AudioPage::forget()
{
   for (const std::unique_ptr<AudioPanel>& panel : panels_)
   {
      panel->manifest_opened();
   }
}

bool AudioPage::dirty() const
{
   return document_ != nullptr && document_->dirty();
}

void AudioPage::save()
{
   if (dirty())
   {
      document_->save();
      refresh();
   }
}

std::optional<std::string> AudioPage::undo_label() const
{
   return document_ != nullptr ? document_->undo_label() : std::nullopt;
}

std::optional<std::string> AudioPage::redo_label() const
{
   return document_ != nullptr ? document_->redo_label() : std::nullopt;
}

void AudioPage::undo()
{
   if (document_ != nullptr)
   {
      document_->undo();
      refresh();
   }
}

void AudioPage::redo()
{
   if (document_ != nullptr)
   {
      document_->redo();
      refresh();
   }
}

// -- the check --------------------------------------------------------------------------------------------------------

void AudioPage::check()
{
   if (checked_revision_ == document_->revision())
   {
      return;
   }

   checked_revision_ = document_->revision();

   auto found = std::make_shared<std::vector<std::string>>();
   auto work =
      [found, data = document_->data(), folder = document_->path().parent_path(), unsaved = document_->pending_files()]
   {
      try
      {
         *found = audio::AudioManifest::check(data, folder, unsaved).problems;
      }
      catch (const std::exception& e)
      {
         // A work beside the window may not throw, whatever goes wrong.
         *found = {std::string("check failed: ") + e.what()};
      }
   };
   work_beside(work, [this, found, number = ++checks_]
   {
      // A newer check or another manifest may have come meanwhile.
      if (number == checks_ && problems_ != *found)
      {
         problems_ = *found;
         refresh();
      }
   });
}

void AudioPage::check_now()
{
   checks_++;
   problems_ = audio::audio_entries::validate(*document_);
   refresh();
   say(problems_.empty() ? "No problems" : message(problems_.size(), " problems"));
}

// -- the menu ---------------------------------------------------------------------------------------------------------

std::vector<PageMenu> AudioPage::menus()
{
   bool is_open = document_ != nullptr;
   return {{"Audio", {
      {std::string(kNew) + kPoints, [this] { ask_new_file(); }},
      {std::string(kOpen) + kPoints, [this] { ask_file(); }},
      {std::string(kSaveAs) + kPoints, [this] { ask_save_as(); }, is_open},
      {"Check manifest", [this] { check_now(); }, is_open},
      {kShowFolder, [this] { show_render_folder(); }},
   }}};
}

void AudioPage::settle_changes(std::function<void()> then)
{
   if (!dirty())
   {
      then();
      return;
   }

   confirm("Unsaved changes", "The open audio manifest has changes that are not saved. Go on without them?",
           "Discard changes", [this, then = std::move(then)]
   {
      workspace()->forget(*document_);
      then();
   });
}

void AudioPage::ask_new_file()
{
   settle_changes([this]
   {
      save_file({.title = kNew, .extensions = {kEnding}, .name = kUsualName}, [this](const std::filesystem::path& path)
      {
         attempt(kNew, [&]
         {
            Document::create(path, audio::rules::kSchema)->save();
            open(path);
         });
      });
   });
}

void AudioPage::ask_file()
{
   settle_changes([this]
   {
      Panel::open_file({kOpen, {kEnding}}, [this](const std::filesystem::path& path)
      {
         attempt(kOpen, [&]
         {
            // A file of another kind is refused before the open one is let go.
            Document::open(path, audio::rules::kSchema);
            open(path);
         });
      });
   });
}

void AudioPage::ask_save_as()
{
   FileQuestion question = {kSaveAs, {kEnding}, document_->path().parent_path(), document_->path().filename().string()};
   save_file(question, [this](const std::filesystem::path& path)
   {
      attempt(kSaveAs, [&] { save_as(path); });
   });
}

void AudioPage::save_as(const std::filesystem::path& path)
{
   std::shared_ptr<Document> old = document_;

   if (real_path(path) == real_path(old->path()))
   {
      old->save();
      return;
   }

   Document copy(old->data(), path, old->schema());
   std::filesystem::path folder = old->path().parent_path();
   bool is_moved = real_path(path.parent_path()) != real_path(folder);

   for (const std::string& name : audio::audio_entries::files(*old))
   {
      auto unsaved = old->pending_files().find(name);

      if (unsaved != old->pending_files().end())
      {
         copy.set_file(name, unsaved->second);
      }
      else if (is_moved && is_there(folder / name))
      {
         copy.set_file(name, read_file(folder / name));
      }
   }

   copy.save();
   workspace()->forget(*old);
   open(path);
   say("Saved " + path.string());
}

void AudioPage::show_render_folder()
{
   attempt(kShowFolder, [this]
   {
      std::filesystem::create_directories(RenderBar::folder());
      open_outside(RenderBar::folder());
   });
}

} // namespace jasper
