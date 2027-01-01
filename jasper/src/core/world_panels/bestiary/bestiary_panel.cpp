/// @file
/// See bestiary_panel.h.
#include "world_panels/bestiary/bestiary_panel.h"

#include <algorithm>
#include <iterator>

#include "bestiaries/bestiary_edits.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "errors.h"
#include "pages/project_manifest.h"
#include "text.h"
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper
{

namespace
{

constexpr size_t kProblemsShown = 8;

/// The id of a plugin's tab, apart from the own ones.
std::string id_of(const PluginExtra& extra)
{
   return message("plugin/", extra.plugin, "/", extra.title);
}

} // namespace

BestiaryPanel::BestiaryPanel(World& world, EngineFinder engine, GamePlugins* plugins) :
   WorldPanel(world), engine_(std::move(engine)), plugins_(plugins)
{
   tabs_ = bestiary_tabs::all(*this);
   shown_ = tabs_.front()->id();
}

BestiaryPanel::~BestiaryPanel() = default;

const Bestiary* BestiaryPanel::current() const
{
   return bestiary_.get();
}

Document* BestiaryPanel::undo_target() const
{
   if (bestiary_ == nullptr)
   {
      std::optional<std::filesystem::path> project = project_manifest::find_of_world(world().file().path());
      return project ? &world().linked(*project, kProjectSchema) : &world().file();
   }

   Document& project = bestiary_->project();
   return is_new_ && (project.undo_label() || project.redo_label()) ? &project : &bestiary_->document();
}

void BestiaryPanel::leave()
{
   if (BestiaryTab* front = shown_tab())
   {
      front->stop();
   }
}

Node BestiaryPanel::view()
{
   resolve();

   if (bestiary_ == nullptr)
   {
      bool has_game = project_manifest::find_of_world(world().file().path()).has_value();
      return nodes::column({
         nodes::label(why_none_).with({.key = kHeading}),
         nodes::row({nodes::button(kNew, [this] { create(); })
                        .with({.tip = "A bestiary for this game: an entry per species, one dex, the habitat function",
                               .enabled = has_game})}),
      });
   }

   std::vector<TabsNode::Tab> tabs;

   for (const std::unique_ptr<BestiaryTab>& tab : tabs_)
   {
      tabs.push_back({tab->id(), tab->title()});
   }

   for (const PluginExtra& extra : plugin_tabs())
   {
      tabs.push_back({id_of(extra), extra.title});
   }

   // A plugin's tab goes when the plugins are read again.
   if (std::ranges::find(tabs, shown_, &TabsNode::Tab::id) == tabs.end())
   {
      shown_ = tabs_.front()->id();
   }

   std::vector<Node> buttons;
   auto add_button = [&buttons](std::optional<Node> button)
   {
      if (button)
      {
         buttons.push_back(std::move(*button));
      }
   };
   add_button(function_button(*bestiary_, bestiaries::kHabitat, "Add habitat function",
                              "The areas each entry's species appears in, from the world's encounter tables"));
   add_button(function_button(*bestiary_, bestiaries::kHeldItems, "Add held items function",
                              "Each entry's unowned held items, from its species in the battle data"));

   for (const BestiaryImporter& importer :
        plugins_ != nullptr ? plugins_->open.added().importers : std::vector<BestiaryImporter>())
   {
      buttons.push_back(import_button(importer));
   }

   return nodes::column({
      nodes::label(heading(*bestiary_)).with({.key = kHeading}),
      nodes::row(std::move(buttons)),
      nodes::tabs(std::move(tabs), shown_, shown(*bestiary_).with({.key = shown_, .fills = true}),
                  [this](const std::string& id) { show_tab(id); }).with({.key = kTabs, .fills = true}),
      problems(*bestiary_),
   }).with({.fills = true});
}

Node BestiaryPanel::shown(const Bestiary& bestiary)
{
   try
   {
      BestiaryTab* front = shown_tab();
      return front != nullptr ? front->view(bestiary) : plugin_view();
   }
   catch (const StudioError& error)
   {
      // A file written by hand may hold parts that cannot be shown.
      return nodes::label(error.what(), TextStyle::Error);
   }
}

bool BestiaryPanel::change(const std::string& label, const std::function<void(Bestiary& bestiary)>& work)
{
   resolve();

   if (bestiary_ == nullptr)
   {
      say(message(label, ": ", why_none_));
      return false;
   }

   is_new_ = false;
   return edit(label, bestiary_->document(), [&] { work(*bestiary_); });
}

void BestiaryPanel::explain_missing(const std::string& action, const std::string& missing) const
{
   say(message(action, ": no ", missing, " is chosen"));
}

void BestiaryPanel::ask(const std::string& title, const std::string& label, const std::string& start,
                        std::function<void(std::string)> then) const
{
   ask_text(title, label, start, [then = std::move(then)](const std::string& text)
   {
      if (!text.empty())
      {
         then(text);
      }
   });
}

void BestiaryPanel::ask_form(const std::string& title, std::shared_ptr<Panel> form, std::function<void()> then) const
{
   show_form(title, std::move(form), "Add", std::move(then));
}

std::shared_ptr<WaitingWork> BestiaryPanel::wait(double seconds, std::function<void()> work) const
{
   return later(seconds, std::move(work));
}

BestiaryTab* BestiaryPanel::shown_tab() const
{
   auto found = std::ranges::find(tabs_, shown_, &BestiaryTab::id);
   return found != tabs_.end() ? found->get() : nullptr;
}

void BestiaryPanel::show_tab(const std::string& id)
{
   leave();
   shown_ = id;
   refresh();
}

void BestiaryPanel::resolve()
{
   try
   {
      std::unique_ptr<Bestiary> found = Bestiary::for_world(world(), engine_);
      why_none_ = found == nullptr ? "the game names no bestiary (New bestiary... makes one)" : "";

      // The one before keeps what it compiled.
      if (found == nullptr || bestiary_ == nullptr || &found->document() != &bestiary_->document() ||
          &found->project() != &bestiary_->project())
      {
         bestiary_ = std::move(found);
      }
   }
   catch (const StudioError& error)
   {
      bestiary_.reset();
      why_none_ = error.what();
   }
}

std::string BestiaryPanel::heading(const Bestiary& bestiary)
{
   std::optional<std::filesystem::path> battle = bestiary.battle_path();
   return message(bestiary.document().path().filename().string(), ": ", bestiary.entries().size(), " entries, ",
                  bestiary.dexes().size(), " dexes, ", bestiary.parameters().size(), " parameters, ",
                  bestiary.areas().size(), " areas; species from ",
                  battle ? battle->filename().string() : "(no battle data)");
}

std::optional<Node> BestiaryPanel::function_button(const Bestiary& bestiary, const std::string& kind,
                                                   const std::string& label, const std::string& tip)
{
   if (bestiary.function(kind) != nullptr)
   {
      return std::nullopt;
   }

   return nodes::button(label, [this, kind, label]
   {
      change(label, [&](Bestiary& changed) { bestiary_edits::add_function(changed, kind, kind); });
   }).with({.tip = tip});
}

// -- what the game's plugins add --------------------------------------------------------------------------------------

std::vector<PluginExtra> BestiaryPanel::plugin_tabs() const
{
   std::vector<PluginExtra> found = plugins_ != nullptr ? plugins_->open.added().extras : std::vector<PluginExtra>();
   std::erase_if(found, [](const PluginExtra& extra) { return extra.kind != PluginExtra::kBestiaryTab; });
   return found;
}

Node BestiaryPanel::plugin_view()
{
   std::vector<PluginExtra> added = plugin_tabs();
   auto shown = std::ranges::find(added, shown_, id_of);
   return nodes::column({
      nodes::label(message("This tab belongs to the plugin ", shown->plugin, ". It is in the Python bestiary editor, "
                           "which works on the saved game.")),
      nodes::row({nodes::button("Open the Python bestiary editor",
                                [this] { plugins_->programs.open_bestiary_editor(); })}),
      plugins_->programs.log(),
   });
}

Node BestiaryPanel::import_button(const BestiaryImporter& importer)
{
   return nodes::button(importer.title, [this, importer]
   {
      std::vector<std::string> endings;

      for (const std::string& ending : importer.endings)
      {
         endings.push_back(ending.substr(1));
      }

      open_file({.title = importer.title, .extensions = std::move(endings)},
                [this, importer](const std::filesystem::path& file) { import_file(importer, file); });
   }).with({.key = importer.id, .tip = importer.description});
}

void BestiaryPanel::import_file(const BestiaryImporter& importer, const std::filesystem::path& file)
{
   if (bestiary_ == nullptr)
   {
      return;
   }

   std::shared_ptr<PluginQuestion> question;

   if (!attempt(importer.title, [&]
   {
      question = plugins_->open.question({{"import_bestiary", {
         {"world", world().file().path().string()}, {"importer", importer.id}, {"file", file.string()},
         {"options", json::Array()}}}});
   }))
   {
      return;
   }

   work_beside([question] { question->run(); },
               [this, question, importer, number = bestiary_->document().number(),
                revision = bestiary_->document().revision()]
   {
      attempt(importer.title, [&]
      {
         const PluginAnswer& answer = question->answers().front();
         answer.required();

         if (bestiary_ == nullptr || bestiary_->document().number() != number ||
             bestiary_->document().revision() != revision)
         {
            throw DocumentError("the bestiary changed meanwhile; nothing was imported");
         }

         take_import(importer, answer);
      });
   });
}

void BestiaryPanel::take_import(const BestiaryImporter& importer, const PluginAnswer& answer)
{
   PluginData* data = plugins_->open.data();
   const json::Object* given = answer.result.object();
   const json::Object* changed = given != nullptr ? given->child("changed") : nullptr;

   if (data == nullptr || changed == nullptr)
   {
      return;
   }

   is_new_ = false;
   EditGroup::run([&] { data->take(*changed, importer.title); });

   if (on_edit)
   {
      on_edit();
   }

   if (std::vector<std::string> report = given->texts("places"); !report.empty())
   {
      say(join(report, "; "));
   }
}

Node BestiaryPanel::problems(const Bestiary& bestiary)
{
   std::vector<PluginNotice> notices;

   for (const Bestiary::Notice& notice : bestiary.notices())
   {
      notices.push_back({notice.is_error ? PluginNotice::kError : "warning", notice.text});
   }

   if (plugins_ != nullptr)
   {
      std::vector<PluginNotice> more = plugins_->checks.bestiary_notices(world().file().path());
      notices.insert(notices.end(), more.begin(), more.end());
   }

   if (notices.empty())
   {
      return nodes::column({nodes::label("The bestiary compiles.")}).with({.key = kProblems});
   }

   std::vector<Node> lines;

   for (const PluginNotice& notice : notices)
   {
      if (lines.size() == kProblemsShown)
      {
         lines.push_back(nodes::label(message("... and ", notices.size() - kProblemsShown, " more")));
         break;
      }

      bool is_error = notice.level == PluginNotice::kError;
      lines.push_back(nodes::label(message(notice.level, ": ", notice.text),
                                   is_error ? TextStyle::Error : TextStyle::Warning));
   }

   return nodes::column(std::move(lines)).with({.key = kProblems});
}

void BestiaryPanel::create()
{
   bool is_made = attempt("New bestiary", [this]
   {
      bestiary_ = Bestiary::create(world(), engine_);
      is_new_ = true;
   });

   if (is_made)
   {
      if (on_edit)
      {
         on_edit();
      }

      say(message("New bestiary ", bestiary_->document().path().filename().string(),
                  " (unsaved: Save all writes it and project.json)"));
   }
}

} // namespace jasper
