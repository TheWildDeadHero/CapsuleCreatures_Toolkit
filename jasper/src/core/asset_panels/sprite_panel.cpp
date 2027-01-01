/// @file
/// See sprite_panel.h.
#include "asset_panels/sprite_panel.h"

#include <algorithm>
#include <array>
#include <numeric>

#include "assets/asset_list.h"
#include "assets/images/image_fit.h"
#include "assets/images/image_names.h"
#include "assets/sprites/grid_sprite.h"
#include "assets/sprites/sprite_picture.h"
#include "compilers/assets/sprite_compiler.h"
#include "documents/document_images.h"
#include "errors.h"
#include "text.h"
#include "unicode.h"

namespace jasper
{

namespace
{

constexpr const char* kSpriteKind = "sprite";

/// Widths of the panes, in characters.
constexpr float kListWidth = 28;
constexpr float kPlayerWidth = 40;

constexpr int kPlaybackZoom = 4;
constexpr int kHighestZoom = 12;

/// Pixels of a picture in the list of steps.
constexpr int kThumbnail = 48;

constexpr SpriteSize kNewSize = {32, 32};
constexpr SpriteSize kNewGridSize = {16, 32};

/// The ways a step is mirrored, by its number.
const std::vector<std::string> kFlipNames = {"none", "horizontal", "vertical", "both"};

std::shared_ptr<const PixelImage> shared(PixelImage image)
{
   return std::make_shared<const PixelImage>(std::move(image));
}

/// A picture as large as the list shows it.
PixelImage thumbnail_of(const PixelImage& picture)
{
   int zoom = std::max(1, kThumbnail / std::max({1, picture.w, picture.h}));
   return image_fit::scale_nearest(picture, picture.w * zoom, picture.h * zoom);
}

} // namespace

SpritePanel::SpritePanel(AssetSession& session) :
   AssetPanel(session),
   player_({.zoom = kPlaybackZoom, .highest_zoom = kHighestZoom,
            .half_speed_tip = "Preview the animation at half speed, as the engine plays a slow walk in place "
                              "(gfx::sprites::set_half_speed())"}),
   grid_(session)
{
   adopt(player_);
   adopt(grid_);
}

void SpritePanel::stop()
{
   player_.stop();
   grid_.stop();
}

void SpritePanel::documents_changed()
{
   key_ = kept_choice(asset_list::keys(manifest().data(), kSpriteKind), key_);
   read_sprite();
}

const json::Object* SpritePanel::sprite() const
{
   const json::Object* found = asset_list::find(manifest().data(), key_);
   return found != nullptr && found->get("kind").is(kSpriteKind) ? found : nullptr;
}

std::vector<SpriteStep> SpritePanel::steps() const
{
   const json::Object* shown = sprite();
   const json::Array* frames = shown != nullptr ? shown->array("frames") : nullptr;
   return frames != nullptr && !frames->empty() ? sprite_steps::steps(*shown, animation_) : std::vector<SpriteStep>();
}

sprite_edits::Places SpritePanel::chosen_steps() const
{
   return {chosen_.begin(), chosen_.end()};
}

// -- the view ---------------------------------------------------------------------------------------------------------

Node SpritePanel::view()
{
   const json::Object* shown = sprite();
   bool is_grid = shown != nullptr && grid_sprite::is_grid(*shown);
   return nodes::split(true, {
      sprite_list(asset_list::keys(manifest().data(), kSpriteKind)).with({.width = kListWidth}),
      is_grid ? nodes::embedded(grid_).with({.key = "grid", .fills = true})
              : frames_view().with({.key = "frames", .fills = true}),
   }).with({.fills = true});
}

Node SpritePanel::sprite_list(const std::vector<std::string>& keys)
{
   std::vector<ListEntry> entries;
   std::ranges::transform(keys, std::back_inserter(entries), [this](const std::string& key) { return entry_of(key); });
   bool is_there = sprite() != nullptr;

   return nodes::column({
      nodes::label("Sprites"),
      nodes::list(std::move(entries), key_, [this](const std::string& key)
      {
         choose(key);
         refresh();
      }).with({.key = kSprites, .fills = true}),
      nodes::row({
         nodes::button("New...", [this] { ask_new_sprite(); }).with({.tip = "Add an empty sprite"}),
         nodes::button("From images...", [this] { new_from_images(); })
            .with({.tip = "Create a sprite from picture files"}),
      }),
      nodes::button("New direction grid...", [this] { ask_new_grid(); })
         .with({.tip = "A sprite whose frames are a grid: columns down, up, left (right mirrors left), one row per "
                       "named frame"}),
      nodes::row({
         nodes::button("Rename...", [this] { ask_rename(); }).with({.enabled = is_there}),
         nodes::button("Delete", [this] { remove(); }).with({.enabled = is_there}),
      }),
   });
}

Node SpritePanel::frames_view()
{
   const json::Object* shown = sprite();
   std::vector<SpriteStep> all = steps();
   const AssetReport* report = session().report_of(key_);
   std::string error = shown == nullptr ? "No sprite. Use New... or From images..."
                                        : report != nullptr ? report->error.value_or("") : "";

   return nodes::split(true, {
      nodes::column({
         shown != nullptr ? std::optional(settings(*shown)) : std::nullopt,
         nodes::label(error, TextStyle::Error).with({.key = "error"}),
         step_list(shown, all),
         step_buttons(all.size()),
         step_fields(all),
      }).with({.fills = true}),
      nodes::embedded(player_).with({.key = "player", .width = kPlayerWidth}),
   });
}

Node SpritePanel::settings(const json::Object& shown)
{
   size_t count = std::max<size_t>(1, sprite_steps::animations(shown).size());
   std::vector<std::string> numbers;

   for (size_t i = 0; i < count; i++)
   {
      numbers.push_back(message(i));
   }

   const json::Array* frames = shown.array("frames");
   bool is_streamed = shown.get("stream") == json::Value(true);
   std::string budget = message(frames != nullptr ? frames->size() : 0, " frames, ", sprite_steps::tiles_used(shown),
                                "/", session().rules().tiles_per_slot, " tiles",
                                is_streamed ? " (streamed: one frame)" : "");

   return nodes::column({
      nodes::row({
         nodes::choice_at("Size", sprite_size_names(), place_of_size(sprite_steps::size_of(shown)), [this](int place)
         {
            SpriteSize size = sprite_steps::sizes().at(static_cast<size_t>(place));
            edit("Resize sprite", [&] { sprite_edits::resize(manifest(), key_, size); });
         }),
         nodes::choice_at("Animation", std::move(numbers), static_cast<int>(animation_), [this](int place)
         {
            choose(key_, static_cast<size_t>(place));
            refresh();
         }),
         nodes::button("+", [this] { add_animation(); }).with({.tip = "Add an animation (copy of this one)"}),
         nodes::button("-", [this] { remove_animation(); }).with({.tip = "Remove this animation"}),
         nodes::check("Loop", sprite_steps::loops(shown, animation_), [this](bool is_on)
         {
            edit("Loop", [&] { sprite_edits::set_loop(manifest(), key_, is_on, animation_); });
         }),
      }),
      nodes::row({
         nodes::label(budget).with({.key = "budget"}),
         nodes::picture(palette_strip())
            .with({.key = kPalette, .tip = "Palette entries 0 (transparent) to 15, as the GBA shows them"}),
         nodes::check("Streamed", is_streamed, [this](bool is_on)
         {
            edit("Stream", [&] { sprite_edits::set_stream(manifest(), key_, is_on); });
         }).with({.tip = "Only the frame shown is in the sprite slot's tiles (uploaded when it changes), so the frames "
                         "together may use more tiles than a slot holds; one frame must fit"}),
      }),
      step_table(shown),
   });
}

Node SpritePanel::step_table(const json::Object& shown)
{
   const json::Array* table = shown.array("steps");
   std::vector<int> values(sprites::kStepEntries, 0);

   for (size_t i = 0; table != nullptr && i < std::min(values.size(), table->size()); i++)
   {
      values[i] = static_cast<int>((*table)[i].whole().value_or(0));
   }

   auto set = [this](const std::optional<std::vector<int>>& given)
   {
      edit("Step table", [&] { sprite_edits::set_step_table(manifest(), key_, given); });
   };
   std::vector<Node> items = {nodes::check("Step table", table != nullptr, [set](bool is_on)
   {
      set(is_on ? std::optional(std::vector<int>(sprites::kStepEntries, 0)) : std::nullopt);
   }).with({.tip = "The walk animations pause on one of two standing entries between steps and a new step starts after "
                   "the other one, so the feet alternate: first stand, second stand, after the second, after the "
                   "first"})};

   for (size_t i = 0; i < values.size(); i++)
   {
      items.push_back(nodes::number("", values[i], 0, sprites::kMaxAnimationFrames, [set, values, i](int64_t number)
      {
         std::vector<int> changed = values;
         changed[i] = static_cast<int>(number);
         set(changed);
      }).with({.key = message("step entry ", i), .enabled = table != nullptr}));
   }

   return nodes::row(std::move(items));
}

Node SpritePanel::step_list(const json::Object* shown, const std::vector<SpriteStep>& all)
{
   const json::Array* frames = shown != nullptr ? shown->array("frames") : nullptr;
   std::vector<ListEntry> entries;

   for (size_t i = 0; i < all.size(); i++)
   {
      const SpriteStep& step = all[i];
      auto frame = static_cast<size_t>(step.frame);
      const json::Object* source = frames != nullptr && frame < frames->size() ? (*frames)[frame].object() : nullptr;
      std::string mirrored = step.flips > 0 && step.flips <= sprites::kMaxFlip
                                ? message(" \u00b7 mirrored ", kFlipNames[static_cast<size_t>(step.flips)]) : "";
      entries.push_back({.id = message(i), .text = message("frame ", step.frame),
                         .detail = message(step.duration, " frames \u00b7 ", sprite_steps::frames_to_ms(step.duration),
                                           " ms", mirrored),
                         .ticked = chosen_.contains(i),
                         .tip = source != nullptr ? source->text_or("image", "shapes") : "?",
                         .picture = frame < thumbnails_.size() ? thumbnails_[frame] : nullptr});
   }

   ListNode list = {std::move(entries), chosen_.size() == 1 ? message(*chosen_.begin()) : "",
                    [this](const std::string& id) { choose_steps({place_of(id)}); }, {}, {}};
   list.tick = [this](const std::string& id, bool is_on)
   {
      std::set<size_t> next = chosen_;
      is_on ? static_cast<void>(next.insert(place_of(id))) : static_cast<void>(next.erase(place_of(id)));
      choose_steps({next.begin(), next.end()});
   };
   return Node{std::move(list)}.with({.key = kSteps, .tip = "Tick several steps to change them together",
                                      .fills = true});
}

Node SpritePanel::step_buttons(size_t count)
{
   bool has = !chosen_.empty();
   bool is_there = sprite() != nullptr;
   auto move = [this](int delta)
   {
      change_steps("Move steps", [this, delta](const sprite_edits::Places& places)
      {
         return sprite_edits::move_steps(manifest(), key_, places, delta, animation_);
      });
   };

   return nodes::column({
      nodes::row({
         nodes::button("Import images...", [this] { import_images(); })
            .with({.tip = "Add picture files as new frames"}),
         nodes::button("Replace image...", [this] { replace_image(); })
            .with({.tip = "New picture for the selected step's frame", .enabled = has}),
         nodes::button("Indexed sheet...", [this] { import_sheet(); })
            .with({.tip = "Add every frame of a palette PNG of frames of the sprite's size, its palette indices used "
                          "as they are (imported sprites; the sprite needs a palette of its own)",
                   .enabled = is_there}),
      }),
      nodes::row({
         nodes::button("Duplicate", [this]
         {
            change_steps("Duplicate steps", [this](const sprite_edits::Places& places)
            {
               return sprite_edits::duplicate_steps(manifest(), key_, places, animation_);
            });
         }).with({.tip = "Repeat the selected steps (no new tiles)", .enabled = has}),
         nodes::button("Remove", [this]
         {
            change_steps("Remove steps", [this](const sprite_edits::Places& places) -> sprite_edits::Places
            {
               sprite_edits::remove_steps(manifest(), key_, places, animation_);
               return {std::max<size_t>(places.front(), 1) - 1};
            });
         }).with({.enabled = has}),
         nodes::button("Up", [move] { move(-1); }).with({.enabled = has}),
         nodes::button("Down", [move] { move(1); }).with({.enabled = has}),
         nodes::button("Select all", [this, count]
         {
            sprite_edits::Places all(count);
            std::iota(all.begin(), all.end(), size_t{0});
            choose_steps(all);
         }),
      }),
   });
}

Node SpritePanel::step_fields(const std::vector<SpriteStep>& all)
{
   bool has = !chosen_.empty() && *chosen_.begin() < all.size();
   int flips = has ? static_cast<int>(all[*chosen_.begin()].flips) : 0;

   return nodes::row({
      nodes::number("Selected steps show for (frames)", duration_, 1, sprite_steps::kMaxDuration,
                    [this](int64_t frames) { duration_ = static_cast<int>(frames); }),
      nodes::button("Apply", [this]
      {
         change_steps("Set duration", [this](const sprite_edits::Places& places)
         {
            sprite_edits::set_durations(manifest(), key_, places, duration_, animation_);
            return places;
         });
      }).with({.enabled = has}),
      nodes::choice_at("Mirrored", kFlipNames, flips, [this](int chosen)
      {
         change_steps("Mirror steps", [this, chosen](const sprite_edits::Places& places)
         {
            sprite_edits::set_flips(manifest(), key_, places, chosen, animation_);
            return places;
         });
      }).with({.enabled = has}),
   });
}

PixelImage SpritePanel::palette_strip() const
{
   constexpr int kEntries = kPaletteColors + 1;
   constexpr int kSwatch = 12;
   constexpr int kGap = 2;
   constexpr int kLast = kSwatch - kGap - 1;
   constexpr Rgb kFrame = {96, 96, 96};
   const CompiledSprite* sprite = compiled_ != nullptr ? &compiled_->sprites.front() : nullptr;
   PixelImage strip = PixelImage::blank(kEntries * kSwatch, kSwatch);

   for (int entry = 0; entry < kEntries; entry++)
   {
      bool has_color = entry > 0 && sprite != nullptr && static_cast<size_t>(entry) < sprite->palette.size();

      for (int y = 0; y <= kLast; y++)
      {
         for (int x = 0; x <= kLast; x++)
         {
            bool is_edge = x == 0 || y == 0 || x == kLast || y == kLast;
            bool is_line = entry == 0 && x == y;
            auto pixel = static_cast<size_t>(y * strip.w + entry * kSwatch + x);

            if (is_edge || is_line)
            {
               strip.set(pixel, kFrame);
            }
            else if (has_color)
            {
               strip.set(pixel, Color5::from_bgr555(sprite->palette[static_cast<size_t>(entry)]).expanded());
            }
         }
      }
   }

   return strip;
}

// -- choosing ---------------------------------------------------------------------------------------------------------

void SpritePanel::choose(const std::string& key, size_t animation)
{
   key_ = key;
   animation_ = animation;
   chosen_.clear();
   read_sprite();
}

void SpritePanel::choose_steps(const sprite_edits::Places& places)
{
   chosen_ = {places.begin(), places.end()};
   show_chosen();
   refresh();
}

void SpritePanel::read_pictures(const json::Object& shown)
{
   const json::Array* stored = shown.array("frames");
   size_t count = stored != nullptr ? stored->size() : 0;
   pictures_.clear();
   thumbnails_.clear();

   // Compiled pixels only while they match the frames: the check runs some time after an edit.
   const AssetReport* report = session().report_of(key_);
   const CompiledSprite* sprite = report != nullptr ? report->sprite() : nullptr;
   compiled_ = sprite != nullptr && sprite->frames == count ? report->compiled : nullptr;

   for (size_t frame = 0; frame < count; frame++)
   {
      std::optional<PixelImage> picture;

      if (compiled_ != nullptr)
      {
         picture = sprite_picture::frame_image(*sprite, frame);
      }
      else if (const json::Object* source = (*stored)[frame].object(); source != nullptr && source->text("image"))
      {
         picture = document_images::read(manifest(), *source->text("image"));
      }

      thumbnails_.push_back(picture ? shared(thumbnail_of(*picture)) : nullptr);
      pictures_.push_back(picture ? shared(*std::move(picture)) : nullptr);
   }
}

std::optional<PixelImage> SpritePanel::picture_of(const std::vector<Picture>& pictures, const SpriteStep& step)
{
   auto frame = static_cast<size_t>(step.frame);

   if (frame >= pictures.size() || pictures[frame] == nullptr)
   {
      return std::nullopt;
   }

   return image_fit::flip(*pictures[frame], (step.flips & sprite_picture::kFlipHorizontal) != 0,
                          (step.flips & sprite_picture::kFlipVertical) != 0);
}

void SpritePanel::read_sprite()
{
   const json::Object* shown = sprite();
   bool is_grid = shown != nullptr && grid_sprite::is_grid(*shown);
   grid_.show(is_grid ? key_ : "");

   if (shown == nullptr || is_grid)
   {
      compiled_.reset();
      player_.stop();
      player_.show_views({});
      player_.describe = nullptr;
      return;
   }

   size_t count = sprite_steps::animations(*shown).size();
   animation_ = std::min(animation_, std::max<size_t>(count, 1) - 1);
   read_pictures(*shown);

   std::vector<SpriteStep> all = steps();
   std::erase_if(chosen_, [&](size_t place) { return place >= all.size(); });

   auto timeline = std::make_shared<const std::vector<SpriteStep>>(sprite_steps::timeline(all));

   // A single run stops on its last step.
   auto place_at = [length = static_cast<int64_t>(timeline->size()), loops = sprite_steps::loops(*shown, animation_)]
      (int64_t frame)
   {
      return static_cast<size_t>(loops ? frame % length : std::min(frame, length - 1));
   };

   player_.show_views({{"", [timeline, place_at, pictures = pictures_](int64_t frame) -> std::optional<PixelImage>
   {
      return timeline->empty() ? std::nullopt : picture_of(pictures, (*timeline)[place_at(frame)]);
   }}});
   player_.describe = [timeline, place_at](int64_t frame)
   {
      if (timeline->empty())
      {
         return std::string();
      }

      size_t place = place_at(frame);
      return message("frame ", (*timeline)[place].frame, "  \u00b7  ", place + 1, "/", timeline->size(), "  (",
                     sprite_steps::frames_to_ms(static_cast<int64_t>(place)), " ms)");
   };
   show_chosen();
}

void SpritePanel::show_chosen()
{
   std::vector<SpriteStep> all = steps();
   int64_t start = 0;

   if (!chosen_.empty() && *chosen_.begin() < all.size())
   {
      duration_ = static_cast<int>(all[*chosen_.begin()].duration);

      for (size_t i = 0; i < *chosen_.begin(); i++)
      {
         start += all[i].duration;
      }
   }

   if (!player_.is_playing())
   {
      player_.show_frame(start);
   }
}

// -- edits ------------------------------------------------------------------------------------------------------------

void SpritePanel::change_steps(const std::string& label,
                               const std::function<sprite_edits::Places(const sprite_edits::Places&)>& change)
{
   if (sprite() == nullptr || chosen_.empty())
   {
      return;
   }

   sprite_edits::Places after;

   if (edit(label, [&] { after = change(chosen_steps()); }))
   {
      choose_steps(after);
   }
}

void SpritePanel::add_animation()
{
   size_t added = 0;

   if (edit("Add animation", [&] { added = sprite_edits::add_animation(manifest(), key_, animation_); }))
   {
      choose(key_, added);
      refresh();
   }
}

void SpritePanel::remove_animation()
{
   if (edit("Remove animation", [&] { sprite_edits::remove_animation(manifest(), key_, animation_); }))
   {
      choose(key_, std::max<size_t>(animation_, 1) - 1);
      refresh();
   }
}

void SpritePanel::ask_new_sprite()
{
   struct Given
   {
      std::string key = "sprite:NEW SPRITE";
      SpriteSize size = kNewSize;
   };

   auto given = std::make_shared<Given>();
   auto form = std::make_shared<FormPanel>([given](const FormPanel& panel)
   {
      return nodes::column({
         nodes::text("Key", given->key, [given](const std::string& text) { given->key = trimmed(text); }),
         nodes::choice_at("Size", sprite_size_names(), place_of_size(given->size), [given, &panel](int place)
         {
            given->size = sprite_steps::sizes().at(static_cast<size_t>(place));
            panel.refresh();
         }),
      });
   });
   show_form("New sprite", form, "Add", [this, given]
   {
      if (edit("New sprite", [&] { sprite_edits::create(manifest(), given->key, given->size); }))
      {
         choose(given->key);
         refresh();
      }
   });
}

void SpritePanel::ask_new_grid()
{
   ask_name("New direction grid", "Key", "sprite:NEW NPC", [this](const std::string& key)
   {
      if (edit("New grid sprite", [&] { GridEdits(manifest(), session().rules()).create(key, kNewGridSize); }))
      {
         choose(key);
         refresh();
      }
   });
}

void SpritePanel::ask_rename()
{
   ask_name("Rename sprite", "Key", key_, [this, old = key_](const std::string& key)
   {
      if (key != old && edit("Rename sprite", [&] { asset_list::rename(manifest(), old, key); }))
      {
         choose(key);
         refresh();
      }
   });
}

void SpritePanel::remove()
{
   edit("Delete sprite", [this] { asset_list::remove(manifest(), key_); });
}

// -- import -----------------------------------------------------------------------------------------------------------

void SpritePanel::ask_images(const std::string& title, bool is_several, std::function<void(NamedImages)> then)
{
   FileQuestion question = {title, host() != nullptr ? host()->picture_endings() : std::vector<std::string>()};
   auto read = [this, title, then = std::move(then)](std::vector<std::filesystem::path> files)
   {
      NamedImages images;
      std::ranges::stable_sort(files, image_names::is_before);

      if (attempt(title, [&]
      {
         for (const std::filesystem::path& file : files)
         {
            images.emplace_back(file.stem().string(), host()->read_picture(file));
         }
      }) && !images.empty())
      {
         then(std::move(images));
      }
   };

   if (is_several)
   {
      open_files(question, read);
   }
   else
   {
      open_file(question, [read](const std::filesystem::path& file) { read({file}); });
   }
}

void SpritePanel::ask_options(const NamedImages& images, const SpriteImportForm::Asked& asked,
                              std::function<void(const SpriteImportForm&)> then)
{
   auto form = std::make_shared<SpriteImportForm>(images.front().second, asked);
   show_form(message("Import ", images.size(), images.size() == 1 ? " image" : " images"), form, "Import",
             [form, then = std::move(then)] { then(*form); });
}

sprite_edits::Places SpritePanel::add(const std::string& key, const NamedImages& images, const SpriteImportForm& form,
                                      SpriteSize size, size_t animation, std::optional<size_t> at)
{
   std::vector<PixelImage> ready;
   sprite_edits::Adding adding = {animation, at, form.duration(), {}};

   for (const auto& [name, image] : images)
   {
      ready.push_back(form.prepare(image, size));
      adding.names.push_back(name);
   }

   return sprite_edits::add_images(manifest(), key, ready, adding);
}

void SpritePanel::new_from_images()
{
   ask_images("Images for a new sprite", true, [this](const NamedImages& images)
   {
      // "walk_01" proposes "sprite:WALK".
      std::string stem = image_names::without_number(images.front().first);
      std::ranges::replace(stem, '_', ' ');
      std::string proposed = "sprite:" + (stem.empty() ? "NEW SPRITE" : capitals(stem));

      ask_options(images, {.key = proposed}, [this, images](const SpriteImportForm& form)
      {
         if (edit("New sprite from images", [&]
         {
            sprite_edits::create(manifest(), form.key(), form.size());
            add(form.key(), images, form, form.size(), 0, std::nullopt);
         }))
         {
            choose(form.key());
            refresh();
         }
      });
   });
}

void SpritePanel::import_images()
{
   if (sprite() == nullptr)
   {
      new_from_images();
      return;
   }

   ask_images("Import frames", true, [this](const NamedImages& images)
   {
      ask_options(images, {}, [this, images](const SpriteImportForm& form)
      {
         // After the last chosen step, or at the end.
         std::optional<size_t> at = chosen_.empty() ? std::nullopt : std::optional(*chosen_.rbegin() + 1);
         sprite_edits::Places added;

         if (const json::Object* shown = sprite(); shown != nullptr && edit("Import frames", [&]
         {
            added = add(key_, images, form, sprite_steps::size_of(*shown), animation_, at);
         }))
         {
            choose_steps(added);
         }
      });
   });
}

void SpritePanel::replace_image()
{
   ask_images("Replace frame image", false, [this](const NamedImages& images)
   {
      ask_options(images, {.has_time = false}, [this, images](const SpriteImportForm& form)
      {
         const json::Object* shown = sprite();
         std::vector<SpriteStep> all = steps();

         if (shown == nullptr || chosen_.empty() || *chosen_.begin() >= all.size())
         {
            return;
         }

         const auto& [name, image] = images.front();
         auto frame = static_cast<size_t>(all[*chosen_.begin()].frame);
         PixelImage ready = form.prepare(image, sprite_steps::size_of(*shown));
         edit("Replace image", [&, &stem = name]
         {
            sprite_edits::replace_image(manifest(), key_, frame, ready, stem);
         });
      });
   });
}

void SpritePanel::import_sheet()
{
   open_file({"Indexed sheet", {"png"}}, [this](const std::filesystem::path& file)
   {
      sprite_edits::Places added;

      if (edit("Indexed sheet", [&]
      {
         added = sprite_edits::add_sheet_frames(manifest(), key_, file, animation_);
      }))
      {
         choose_steps(added);
      }
   });
}

} // namespace jasper
