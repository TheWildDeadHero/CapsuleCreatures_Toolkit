/// @file
/// See assets_page.h.
#include "pages/assets_page.h"

#include <algorithm>

#include "asset_panels/affine_panel.h"
#include "asset_panels/anim_script_panel.h"
#include "asset_panels/credits_panel.h"
#include "asset_panels/door_panel.h"
#include "asset_panels/font_panel.h"
#include "asset_panels/manifest_panel.h"
#include "asset_panels/menu_style_panel.h"
#include "asset_panels/scanline_panel.h"
#include "asset_panels/scene_viewer_panel.h"
#include "asset_panels/screen_graphics_panel.h"
#include "asset_panels/screen_plan_panel.h"
#include "asset_panels/sprite_panel.h"
#include "asset_panels/text_box_panel.h"
#include "asset_panels/text_panel.h"
#include "asset_panels/text_tables_panel.h"
#include "asset_panels/vm_extensions_panel.h"
#include "compilers/assets/asset_compiler.h"
#include "documents/document_images.h"
#include "files.h"
#include "games/json_file.h"
#include "pages/engine_folder.h"
#include "text.h"

namespace jasper
{

namespace
{

constexpr const char* kUsualName = "assets.json";

} // namespace

AssetsPage::AssetsPage(UserSettings& settings, const std::filesystem::path& shipped_engine) :
   StudioPage({"scene-editor"}), settings_(settings), shipped_engine_(shipped_engine)
{
}

AssetsPage::~AssetsPage() = default;

AssetSession* AssetsPage::session() const
{
   return session_.get();
}

std::string AssetsPage::id() const
{
   return "assets";
}

std::string AssetsPage::title() const
{
   return "Assets";
}

std::string AssetsPage::file_key() const
{
   return "assets";
}

// -- tabs -------------------------------------------------------------------------------------------------------------

std::vector<Panel*> AssetsPage::inner_panels()
{
   std::vector<Panel*> panels;
   std::ranges::transform(tabs_, std::back_inserter(panels), [](const Tab& tab) { return tab.panel.get(); });
   return panels;
}

AssetPanel* AssetsPage::panel() const
{
   auto found = std::ranges::find(tabs_, tab_, &Tab::id);
   return found != tabs_.end() ? found->panel.get() : nullptr;
}

void AssetsPage::add_tab(const std::string& id, const std::string& title, std::unique_ptr<AssetPanel> panel)
{
   panel->set_host(host());
   panel->on_change = [this] { refresh(); };
   panel->on_status = [this](const std::string& line) { say(line); };
   tabs_.push_back({id, title, std::move(panel)});
}

void AssetsPage::open_file(const std::filesystem::path& path)
{
   std::filesystem::path engine = engine_folder::find(path, shipped_engine_);
   session_ = std::make_unique<AssetSession>(path, workspace(), engine);
   session_->on_edit = [this] { documents_changed(); };

   add_tab(kSprites, "Animation", std::make_unique<SpritePanel>(*session_));
   add_tab(kScripts, "Anim scripts", std::make_unique<AnimScriptPanel>(*session_));
   add_tab(kAffine, "Affine anims", std::make_unique<AffinePanel>(*session_));
   add_tab(kScanline, "Scanline effects", std::make_unique<ScanlinePanel>(*session_));
   add_tab(kScenes, "Anim scenes", std::make_unique<SceneViewerPanel>(*session_, settings_));
   add_tab(kExtensions, "VM extensions", std::make_unique<VmExtensionsPanel>(*session_));
   add_tab(kDoors, "Doors", std::make_unique<DoorPanel>(*session_));
   add_tab(kTexts, "Text", std::make_unique<TextPanel>(*session_));
   add_tab(kCredits, "Credits", std::make_unique<CreditsPanel>(*session_));
   add_tab(kTables, "Text tables", std::make_unique<TextTablesPanel>(*session_));
   add_tab(kFonts, "Fonts", std::make_unique<FontPanel>(*session_));
   add_tab(kBoxes, "Text boxes", std::make_unique<TextBoxPanel>(*session_));
   add_tab(kMenus, "Menu styles", std::make_unique<MenuStylePanel>(*session_));
   add_tab(kGraphics, "Screen graphics", std::make_unique<ScreenGraphicsPanel>(*session_));
   add_tab(kPlans, "Screen plans", std::make_unique<ScreenPlanPanel>(*session_));
   add_tab(kManifest, "Manifest", std::make_unique<ManifestPanel>(*session_));
   documents_changed();
}

void AssetsPage::close_file()
{
   if (checking_ != nullptr)
   {
      checking_->cancel();
      checking_.reset();
   }

   tab_ = kSprites;
   tabs_.clear();
   session_.reset();
   summary_.clear();
}

void AssetsPage::show_tab(const std::string& id)
{
   if (id != tab_)
   {
      leave();
      tab_ = id;
      appear();
   }

   refresh();
}

std::string AssetsPage::front_tab() const
{
   return tab_;
}

void AssetsPage::bring_front(const std::string& id)
{
   if (std::ranges::find(tabs_, id, &Tab::id) != tabs_.end() || plugin_tabs().has(id))
   {
      show_tab(id);
   }
}

void AssetsPage::appear()
{
   if (AssetPanel* front = panel())
   {
      front->documents_changed();
   }
}

void AssetsPage::leave()
{
   if (AssetPanel* front = panel())
   {
      front->stop();
   }
}

Node AssetsPage::view()
{
   if (session_ == nullptr)
   {
      return nodes::column({nodes::label("No asset manifest is open", TextStyle::Heading),
                            nodes::label("Open a game that has one, or use Assets > New manifest.")});
   }

   std::vector<TabsNode::Tab> shown;
   std::ranges::transform(tabs_, std::back_inserter(shown),
                          [](const Tab& tab) { return TabsNode::Tab{tab.id, tab.title}; });
   std::vector<TabsNode::Tab> added = plugin_tabs().tabs();
   shown.insert(shown.end(), added.begin(), added.end());

   // A plugin's tab goes when the plugins are read again.
   if (std::ranges::find(shown, tab_, &TabsNode::Tab::id) == shown.end())
   {
      tab_ = kSprites;
   }

   AssetPanel* front = panel();
   Node content = front != nullptr ? nodes::embedded(*front) : plugin_tabs().view(tab_);
   return nodes::column({
      nodes::tabs(std::move(shown), tab_, content.with({.key = tab_, .fills = true}),
                  [this](const std::string& id) { show_tab(id); }).with({.fills = true}),
      nodes::label(summary_, TextStyle::Muted).with({.key = kSummary}),
   }).with({.fills = true});
}

// -- documents --------------------------------------------------------------------------------------------------------

Document* AssetsPage::current_document() const
{
   if (plugin_tabs().has(tab_))
   {
      return nullptr;
   }

   AssetPanel* front = panel();
   Document* own = front != nullptr ? front->own_document() : nullptr;
   return own != nullptr || session_ == nullptr ? own : &session_->manifest();
}

bool AssetsPage::dirty() const
{
   return session_ != nullptr && std::ranges::any_of(session_->documents(), &Document::dirty);
}

void AssetsPage::save()
{
   for (Document* document : session_ != nullptr ? session_->documents() : std::vector<Document*>())
   {
      if (document->dirty())
      {
         document->save();
      }
   }

   documents_changed();
}

std::optional<std::string> AssetsPage::undo_label() const
{
   Document* document = current_document();
   return document != nullptr ? document->undo_label() : std::nullopt;
}

std::optional<std::string> AssetsPage::redo_label() const
{
   Document* document = current_document();
   return document != nullptr ? document->redo_label() : std::nullopt;
}

void AssetsPage::undo()
{
   if (Document* document = current_document())
   {
      document->undo();
      documents_changed();
   }
}

void AssetsPage::redo()
{
   if (Document* document = current_document())
   {
      document->redo();
      documents_changed();
   }
}

void AssetsPage::documents_changed()
{
   appear();
   check();
   refresh();
}

// -- the check --------------------------------------------------------------------------------------------------------

void AssetsPage::check()
{
   if (!session_->checker().is_current())
   {
      session_->checker().start(session_->manifest(), session_->rules());
      go_on_checking();
   }
}

void AssetsPage::go_on_checking()
{
   static constexpr std::chrono::milliseconds kSlice(12);

   if (checking_ != nullptr)
   {
      checking_->cancel();
   }

   // Short pieces of work between what the user does, so the window never waits for the whole manifest.
   checking_ = later(0, [this]
   {
      AssetChecker& checker = session_->checker();

      if (!checker.is_current())
      {
         check();
         return;
      }

      if (!checker.step(kSlice))
      {
         go_on_checking();
         return;
      }

      const AssetReports& reports = checker.reports();
      size_t bad = reports.problems.size() + reports.errors();
      summary_ = message(reports.reports.size(), " assets \u00b7 ",
                         bad > 0 ? message(bad, " with problems") : "all compile");

      if (!reports.problems.empty())
      {
         summary_ += ": " + join(reports.problems, "; ");
      }

      appear();
      refresh();
   });
}

// -- the menu ---------------------------------------------------------------------------------------------------------

std::vector<PageMenu> AssetsPage::menus()
{
   return {{"Assets", {
      {"New manifest\u2026", [this] { ask_new_file(); }},
      {"Open manifest\u2026", [this] { ask_file(); }},
      {"Save manifest as\u2026", [this] { ask_save_as(); }, session_ != nullptr},
   }}};
}

void AssetsPage::settle_changes(std::function<void()> then)
{
   if (!dirty())
   {
      then();
      return;
   }

   confirm("Unsaved changes", "The open asset manifest has changes that are not saved. Go on without them?",
           "Discard changes", std::move(then));
}

void AssetsPage::ask_new_file()
{
   settle_changes([this]
   {
      save_file({.title = "New manifest", .extensions = {"json"}, .name = kUsualName},
                [this](const std::filesystem::path& path)
      {
         attempt("New manifest", [&]
         {
            Document(json::Object{{"schema", assets::kSchema}, {"assets", json::Array()}}, path, assets::kSchema)
               .save();
            open(path);
         });
      });
   });
}

void AssetsPage::ask_file()
{
   settle_changes([this]
   {
      Panel::open_file({"Open manifest", {"json"}}, [this](const std::filesystem::path& path)
      {
         attempt("Open manifest", [&]
         {
            // A file of another kind is only shown, and the manifest stays open.
            if (on_other_file && JsonFile::is_other(path, assets::kSchema))
            {
               on_other_file(path, "asset manifest");
               return;
            }

            // So it does when the file is refused.
            Document::open(path, assets::kSchema);
            open(path);
         });
      });
   });
}

void AssetsPage::ask_save_as()
{
   FileQuestion question = {"Save manifest", {"json"}, session_->folder(), kUsualName};
   save_file(question, [this](const std::filesystem::path& path)
   {
      attempt("Save manifest", [&] { save_as(path); });
   });
}

void AssetsPage::save_as(const std::filesystem::path& path)
{
   Document& old = session_->manifest();

   if (real_path(path) == real_path(old.path()))
   {
      save();
      return;
   }

   Document copy(old.data(), path, assets::kSchema);

   for (const auto& [name, image] : old.pending_images())
   {
      copy.add_image(name, image);
   }

   // In another folder the images the manifest names go with it.
   if (real_path(path.parent_path()) != real_path(session_->folder()))
   {
      for (const std::string& name : document_images::paths(old))
      {
         if (std::optional<PixelImage> image = document_images::read(old, name);
             image && !old.pending_images().contains(name))
         {
            copy.add_image(name, *std::move(image));
         }
      }
   }

   copy.save();
   open(path);
   say(message("Saved ", path.string()));
}

} // namespace jasper
