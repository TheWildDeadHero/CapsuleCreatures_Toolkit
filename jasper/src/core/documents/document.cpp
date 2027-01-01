/// @file
/// See document.h.
#include "documents/document.h"

#include <algorithm>
#include <atomic>
#include <set>

#include "compilers/png_file.h"
#include "documents/document_images.h"
#include "documents/empty_documents.h"
#include "errors.h"
#include "files.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper
{

namespace
{

/// The keys of a plain text's data.
constexpr const char* kSchemaKey = "schema";
constexpr const char* kTextKey = "text";

/// The group edits join now.
thread_local std::shared_ptr<EditGroup> open_group;

/// The number of the last step made in any document.
thread_local int64_t last_step = 0;

/// The number of the last document opened.
std::atomic<int64_t> last_document = 0;

/// The groups of some steps, each once.
template <typename Iterator>
std::vector<std::shared_ptr<EditGroup>> groups_of(Iterator first, Iterator last)
{
   std::vector<std::shared_ptr<EditGroup>> found;

   for (; first != last; ++first)
   {
      if (first->group != nullptr && std::find(found.begin(), found.end(), first->group) == found.end())
      {
         found.push_back(first->group);
      }
   }

   return found;
}

template <typename T>
void add_once(std::vector<T>& list, const T& value)
{
   if (std::find(list.begin(), list.end(), value) == list.end())
   {
      list.push_back(value);
   }
}

/// Whether a text is anywhere in some data.
bool names_text(const json::Value& value, const std::string& text)
{
   if (const json::Array* list = value.array())
   {
      return std::any_of(list->begin(), list->end(), [&](const json::Value& one) { return names_text(one, text); });
   }

   if (const json::Object* entries = value.object())
   {
      return std::any_of(entries->begin(), entries->end(), [&](const json::Object::Entry& one)
      {
         return names_text(one.second, text);
      });
   }

   return value.is(text);
}

} // namespace

// -- Document ---------------------------------------------------------------------------------------------------------

Document::Document(json::Object data, const std::filesystem::path& path, std::string_view schema) :
   data_(std::move(data)), path_(full_path(path)), number_(++last_document), schema_(schema)
{
   if (!data_.get("schema").is(schema))
   {
      throw DocumentError(message("schema is ", json::repr(data_.get("schema")), ", expected ", json::repr(schema)));
   }
}

Document::~Document()
{
   // Groups shared with other documents must not reach into this one any more.
   for (const History* steps : {&undo_steps_, &redo_steps_})
   {
      for (const std::shared_ptr<EditGroup>& group : groups_of(steps->begin(), steps->end()))
      {
         group->forget(*this);
      }
   }
}

std::unique_ptr<Document> Document::open(const std::filesystem::path& path, std::string_view schema)
{
   return std::make_unique<Document>(json::load(path), path, schema);
}

std::unique_ptr<Document> Document::open_in_layout(const std::filesystem::path& path, std::string_view schema,
                                                   const json::Layout& layout)
{
   std::unique_ptr<Document> document = open(path, schema);
   document->layout_ = layout;
   return document;
}

std::unique_ptr<Document> Document::open_keeping_layout(const std::filesystem::path& path, std::string_view schema)
{
   std::unique_ptr<Document> document = open(path, schema);
   document->layout_ = json::layout_of(read_text_file(path), document->data_);
   return document;
}

std::unique_ptr<Document> Document::of_text(const std::filesystem::path& path, std::string_view schema,
                                           std::string text)
{
   json::Object data = {{kSchemaKey, schema}, {kTextKey, std::move(text)}};
   auto made = std::make_unique<Document>(std::move(data), path, schema);
   made->is_text_ = true;
   return made;
}

std::unique_ptr<Document> Document::create(const std::filesystem::path& path, std::string_view schema)
{
   auto made = std::make_unique<Document>(empty_documents::of(schema), path, schema);
   made->mark_unsaved();
   return made;
}

bool Document::is_text() const
{
   return is_text_;
}

std::string Document::file_text() const
{
   return is_text_ ? data_.text_or(kTextKey, "") : json::format(data_);
}

const std::string& Document::schema() const
{
   return schema_;
}

const json::Object& Document::data() const
{
   return data_;
}

json::Object& Document::edit_data()
{
   return data_;
}

const std::filesystem::path& Document::path() const
{
   return path_;
}

bool Document::dirty() const
{
   return dirty_;
}

int Document::revision() const
{
   return revision_;
}

std::optional<std::string> Document::undo_label() const
{
   return undo_steps_.empty() ? std::nullopt : std::optional(undo_steps_.back().label);
}

std::optional<std::string> Document::redo_label() const
{
   return redo_steps_.empty() ? std::nullopt : std::optional(redo_steps_.back().label);
}

void Document::mark_unsaved()
{
   dirty_ = true;
}

void Document::add_image(const std::string& relative, PixelImage image)
{
   pending_images_[relative] = std::move(image);
}

const PendingImages& Document::pending_images() const
{
   return pending_images_;
}

void Document::set_file(const std::string& relative, std::optional<Bytes> bytes)
{
   if (bytes)
   {
      pending_files_[relative] = std::move(*bytes);
   }
   else
   {
      pending_files_.erase(relative);
   }
}

const PendingFiles& Document::pending_files() const
{
   return pending_files_;
}

int64_t Document::number() const
{
   return number_;
}

void Document::save()
{
   std::vector<std::string> named = document_images::paths(*this);

   for (const auto& [relative, image] : pending_images_)
   {
      if (contains(named, relative))
      {
         std::filesystem::path file = path_.parent_path() / relative;
         std::error_code unwritable;
         std::filesystem::create_directories(file.parent_path(), unwritable);
         png::write(file, image);
      }
   }

   for (const auto& [relative, bytes] : pending_files_)
   {
      if (names_text(data_, relative))
      {
         std::filesystem::path file = path_.parent_path() / relative;
         std::error_code unwritable;
         std::filesystem::create_directories(file.parent_path(), unwritable);
         write_file(file, bytes);
      }
   }

   pending_images_.clear();
   pending_files_.clear();

   if (is_text_)
   {
      write_text_file(path_, file_text());
   }
   else
   {
      json::save(path_, data_, layout_);
   }

   mark_changed(false);
}

std::vector<Document*> Document::unsaved_with(Document& document)
{
   std::vector<Document*> found = {&document};

   for (size_t i = 0; i < found.size(); i++)
   {
      for (const History* steps : {&found[i]->undo_steps_, &found[i]->redo_steps_})
      {
         for (const std::shared_ptr<EditGroup>& group : groups_of(steps->begin(), steps->end()))
         {
            for (Document* member : group->members_)
            {
               if (member->dirty_)
               {
                  add_once(found, member);
               }
            }
         }
      }
   }

   return found;
}

void Document::set_partners(const std::vector<std::shared_ptr<Document>>& partners)
{
   partners_.assign(partners.begin(), partners.end());
}

void Document::set_groups_edits(bool groups)
{
   groups_edits_ = groups;
}

void Document::edit(const std::string& label, const std::function<void()>& changes)
{
   if (groups_edits_ && EditGroup::current() == nullptr)
   {
      EditGroup::run([&] { edit_all(label, changes); });
   }
   else
   {
      edit_all(label, changes);
   }
}

void Document::edit_all(const std::string& label, const std::function<void()>& changes, size_t partner)
{
   if (partner == partners_.size())
   {
      edit_alone(label, changes);
   }
   else if (std::shared_ptr<Document> other = partners_[partner].lock())
   {
      other->edit_alone(label, [&] { edit_all(label, changes, partner + 1); });
   }
   else
   {
      edit_all(label, changes, partner + 1);
   }
}

void Document::edit_alone(const std::string& label, const std::function<void()>& changes)
{
   json::Object before = data_;
   depth_++;

   try
   {
      changes();
   }
   catch (...)
   {
      depth_--;
      data_ = std::move(before);
      throw;
   }

   depth_--;

   bool is_reordered = counts_order_ && json::format_flat(data_) != json::format_flat(before);

   if (depth_ > 0 || (data_ == before && !is_reordered))
   {
      return;
   }

   std::shared_ptr<EditGroup> group = EditGroup::current();
   int64_t id = ++last_step;
   undo_steps_.push_back({label, std::move(before), group, id});

   // Inside a group the history settles when the group ends, so a group rolled back leaves it as it was.
   if (group == nullptr)
   {
      settle();
   }
   else
   {
      group->record(*this, id);
   }

   mark_changed(true);
}

void Document::edit_typed(const std::string& label, const std::function<void()>& changes)
{
   constexpr std::chrono::seconds kPause(2);
   auto now = std::chrono::steady_clock::now();
   bool goes_on = !undo_steps_.empty() && undo_steps_.back().id == typed_step_ && undo_steps_.back().label == label &&
                  redo_steps_.empty() && dirty_ && now - typed_at_ < kPause;
   int64_t newest = undo_steps_.empty() ? 0 : undo_steps_.back().id;
   edit(label, changes);

   if (undo_steps_.empty() || undo_steps_.back().id == newest)
   {
      return;
   }

   // The step before holds the text from before the first key.
   if (goes_on)
   {
      undo_steps_.pop_back();
   }

   typed_step_ = undo_steps_.back().id;
   typed_at_ = now;
}

void Document::end_typing()
{
   typed_step_ = 0;
}

void Document::set_counts_order(bool counts)
{
   counts_order_ = counts;
}

std::optional<int64_t> Document::undo_number() const
{
   return undo_steps_.empty() ? std::nullopt : std::optional(undo_steps_.back().id);
}

std::optional<int64_t> Document::redo_number() const
{
   return redo_steps_.empty() ? std::nullopt : std::optional(redo_steps_.back().id);
}

bool Document::undo()
{
   return take_step(false);
}

bool Document::redo()
{
   return take_step(true);
}

Document::History& Document::history(bool forward)
{
   return forward ? redo_steps_ : undo_steps_;
}

void Document::swap_step(bool forward)
{
   EditStep step = std::move(history(forward).back());
   history(forward).pop_back();
   std::swap(step.data, data_);
   history(!forward).push_back(std::move(step));
}

bool Document::revert_step(int64_t id)
{
   if (undo_steps_.empty() || undo_steps_.back().id != id)
   {
      return false;
   }

   data_ = std::move(undo_steps_.back().data);
   undo_steps_.pop_back();
   return true;
}

bool Document::take_step(bool forward)
{
   if (history(forward).empty())
   {
      return false;
   }

   if (std::shared_ptr<EditGroup> group = history(forward).back().group)
   {
      return group->step(forward);
   }

   swap_step(forward);
   mark_changed(true);
   return true;
}

void Document::mark_changed(bool unsaved)
{
   dirty_ = unsaved;
   revision_++;
}

void Document::settle()
{
   auto cleared = groups_of(redo_steps_.begin(), redo_steps_.end());
   redo_steps_.clear();
   EditGroup::drop_through(true, std::move(cleared));

   if (undo_steps_.size() > kHistoryLimit)
   {
      auto end = undo_steps_.begin() + static_cast<std::ptrdiff_t>(undo_steps_.size() - kHistoryLimit);
      auto trimmed = groups_of(undo_steps_.begin(), end);
      undo_steps_.erase(undo_steps_.begin(), end);
      EditGroup::drop_through(false, std::move(trimmed));
   }
}

// -- EditGroup --------------------------------------------------------------------------------------------------------

std::shared_ptr<EditGroup> EditGroup::current()
{
   return open_group;
}

void EditGroup::on_undo(std::function<void()> action)
{
   undone_.push_back(std::move(action));
}

void EditGroup::on_redo(std::function<void()> action)
{
   redone_.push_back(std::move(action));
}

void EditGroup::on_rollback(std::function<void()> action)
{
   rolled_back_.emplace_back(made_.size(), std::move(action));
}

void EditGroup::run(const std::function<void()>& changes)
{
   std::shared_ptr<EditGroup> outer = open_group;
   std::shared_ptr<EditGroup> group = outer != nullptr ? outer : std::make_shared<EditGroup>();
   size_t mark = group->made_.size();
   open_group = group;

   try
   {
      changes();
   }
   catch (...)
   {
      open_group = outer;
      group->roll_back(mark);
      throw;
   }

   open_group = outer;

   if (outer == nullptr)
   {
      group->commit();
   }
}

void EditGroup::record(Document& document, int64_t step)
{
   add_once(members_, &document);
   was_dirty_.try_emplace(&document, document.dirty());
   made_.push_back({&document, step});
}

bool EditGroup::is_newest_in(Document& member, bool forward)
{
   const Document::History& steps = member.history(forward);
   return !steps.empty() && steps.back().group.get() == this;
}

bool EditGroup::has_step_in(Document& member, bool forward)
{
   const Document::History& steps = member.history(forward);
   return std::any_of(steps.begin(), steps.end(), [&](const EditStep& s) { return s.group.get() == this; });
}

bool EditGroup::step(bool forward)
{
   // The histories hold the last references to this group while its steps move between them.
   std::shared_ptr<EditGroup> self = shared_from_this();
   std::vector<Document*> order = members_;

   for (Document* member : order)
   {
      // Steps this member made after the group's come off first: they are newer, so the walk ends.
      while (has_step_in(*member, forward) && !is_newest_in(*member, forward) && member->take_step(forward))
      {
      }
   }

   if (!forward)
   {
      std::reverse(order.begin(), order.end());
   }

   std::vector<Document*> changed;

   for (Document* member : order)
   {
      // A member may hold several steps of the group (one per edit): all of them go.
      while (is_newest_in(*member, forward))
      {
         member->swap_step(forward);
         add_once(changed, member);
      }
   }

   // An action may add others, so the list is copied.
   for (const std::function<void()>& action : std::vector(forward ? redone_ : undone_))
   {
      action();
   }

   for (Document* member : changed)
   {
      member->mark_changed(true);
   }

   return !changed.empty();
}

void EditGroup::commit()
{
   std::vector<Document*> settled;

   for (const Made& made : made_)
   {
      add_once(settled, made.document);
   }

   for (Document* member : settled)
   {
      member->settle();
   }

   was_dirty_.clear();
}

void EditGroup::roll_back(size_t mark)
{
   std::vector<Document*> reverted;

   while (made_.size() > mark)
   {
      Made last = made_.back();
      made_.pop_back();

      if (last.document->revert_step(last.step))
      {
         add_once(reverted, last.document);
      }
   }

   std::vector<std::function<void()>> actions;

   while (!rolled_back_.empty() && rolled_back_.back().first > mark)
   {
      actions.push_back(std::move(rolled_back_.back().second));
      rolled_back_.pop_back();
   }

   for (const std::function<void()>& action : actions)
   {
      action();
   }

   std::erase_if(members_, [&](const Document* member)
   {
      return std::none_of(made_.begin(), made_.end(), [&](const Made& made) { return made.document == member; });
   });

   for (Document* document : reverted)
   {
      // A document left without a step in the group is unsaved only if it was before its first one.
      bool is_member = std::find(members_.begin(), members_.end(), document) != members_.end();
      document->mark_changed(is_member || was_dirty_[document]);
   }
}

void EditGroup::forget(const Document& document)
{
   std::erase(members_, &document);
   std::erase_if(made_, [&](const Made& made) { return made.document == &document; });
}

void EditGroup::drop_through(bool forward, std::vector<std::shared_ptr<EditGroup>> pending)
{
   std::set<std::shared_ptr<EditGroup>> done;

   while (!pending.empty())
   {
      std::shared_ptr<EditGroup> group = pending.back();
      pending.pop_back();

      if (!done.insert(group).second)
      {
         continue;
      }

      for (Document* member : group->members_)
      {
         Document::History& steps = member->history(forward);
         auto last = std::find_if(steps.rbegin(), steps.rend(),
                                  [&](const EditStep& step) { return step.group == group; });
         auto dropped = groups_of(steps.begin(), last.base());
         pending.insert(pending.end(), dropped.begin(), dropped.end());
         steps.erase(steps.begin(), last.base());
      }
   }
}

} // namespace jasper
