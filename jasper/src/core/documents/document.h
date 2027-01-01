/// @file
/// Manifest files being edited: their JSON, undo history and unsaved state, and undo steps across several of them.
///
/// Documents belong to one thread, the one of the window that shows them.
#pragma once

#include <chrono>
#include <deque>
#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "bytes.h"
#include "compilers/images.h"
#include "json/json_text.h"
#include "json/value.h"

namespace jasper
{

class Document;
class EditGroup;

/// Imported files that are not written yet, by the paths the manifest gives them.
using PendingFiles = std::map<std::string, Bytes>;

/// One entry of a document's undo or redo history.
struct EditStep
{
   std::string label;                  ///< What the step is called.
   json::Object data;                  ///< The manifest to go back (or forward) to.
   std::shared_ptr<EditGroup> group;   ///< The group the step is part of, or null.
   int64_t id = 0;                     ///< Tells the steps of all documents apart.
};

/// One manifest file being edited. Change it inside edit(), and compare revision() to know when it changed.
class Document
{
public:
   /// Undo steps kept.
   static constexpr size_t kHistoryLimit = 200;

   /// Wraps manifest data.
   /// @param data    the parsed manifest
   /// @param path    the file it belongs to
   /// @param schema  the schema it must have
   Document(json::Object data, const std::filesystem::path& path, std::string_view schema);
   Document(const Document&) = delete;
   Document& operator=(const Document&) = delete;
   ~Document();

   /// Loads a manifest file.
   static std::unique_ptr<Document> open(const std::filesystem::path& path, std::string_view schema);

   /// Opens a manifest that is always saved in one layout.
   static std::unique_ptr<Document> open_in_layout(const std::filesystem::path& path, std::string_view schema,
                                                   const json::Layout& layout);

   /// Loads a file a tool may have written. When it has a tool's layout, it is saved in that one again.
   static std::unique_ptr<Document> open_keeping_layout(const std::filesystem::path& path, std::string_view schema);

   /// Makes a document of a file that is plain text, not JSON: its data's "text" is the file's whole content.
   static std::unique_ptr<Document> of_text(const std::filesystem::path& path, std::string_view schema,
                                            std::string text);

   /// Starts a document for a file that does not exist yet, with a schema's empty content.
   static std::unique_ptr<Document> create(const std::filesystem::path& path, std::string_view schema);

   /// Whether the file is plain text.
   bool is_text() const;

   /// What the file would hold when it is saved now.
   std::string file_text() const;

   /// The schema of the manifest.
   const std::string& schema() const;

   const json::Object& data() const;

   /// The manifest, for changing it. Only inside edit().
   json::Object& edit_data();

   /// The full path of the file.
   const std::filesystem::path& path() const;

   /// Whether there are changes since the last save.
   bool dirty() const;

   /// Grows with every change, undo, redo and save.
   int revision() const;

   /// @name The label of the step undo() would revert or redo() would apply, or nothing
   ///@{
   std::optional<std::string> undo_label() const;
   std::optional<std::string> redo_label() const;
   ///@}

   /// Marks a document that no file holds yet as unsaved.
   void mark_unsaved();

   /// @name Imported images
   /// They stay in memory until the next save writes those the manifest names.
   ///@{

   /// Keeps an image.
   /// @param relative  its path from the manifest
   void add_image(const std::string& relative, PixelImage image);
   const PendingImages& pending_images() const;
   ///@}

   /// @name Other imported files, kept like the images
   ///@{
   /// Keeps a file's bytes.
   /// @param relative  its path from the manifest
   /// @param bytes     its bytes, or nothing to forget it
   void set_file(const std::string& relative, std::optional<Bytes> bytes);

   const PendingFiles& pending_files() const;
   ///@}

   /// Tells documents apart, also from ones that are closed.
   int64_t number() const;

   /// Writes the imported images and files the manifest names, then the manifest.
   void save();

   /// The documents to save with one, so no step across several files is saved in part: it, then every unsaved document
   /// it shares a step with, and theirs in turn.
   static std::vector<Document*> unsaved_with(Document& document);

   /// Ties it to the other files of one set of data (a battle's content and structure): an edit of this document may
   /// change them too, as one step. Only a document that changed gets a step.
   void set_partners(const std::vector<std::shared_ptr<Document>>& partners);

   /// Makes an edit open a group, so edits of other documents made inside it join its step.
   void set_groups_edits(bool groups);

   /// Groups changes into one undo step. When they throw, the manifest is put back as it was. Inside EditGroup::run()
   /// the step joins the group. Changes that leave the manifest the same make no step.
   void edit(const std::string& label, const std::function<void()>& changes);

   /// The same for a text being typed: changes with one label that follow each other quickly become one step.
   void edit_typed(const std::string& label, const std::function<void()>& changes);

   /// Makes the next typed change a step of its own.
   void end_typing();

   /// Whether a change of only the order of keys is a change too; otherwise it makes no step.
   void set_counts_order(bool counts);

   /// @name Numbers that tell in which order the steps of several documents were made; nothing without a step
   ///@{
   std::optional<int64_t> undo_number() const;
   std::optional<int64_t> redo_number() const;
   ///@}

   /// @name Reverts the last step, or applies the last reverted one again (of a group: the whole group)
   /// @return whether something changed
   ///@{
   bool undo();
   bool redo();
   ///@}

private:
   friend class EditGroup;

   using History = std::deque<EditStep>;

   /// Edits this document and, nested in it, each partner from one on.
   void edit_all(const std::string& label, const std::function<void()>& changes, size_t partner = 0);
   void edit_alone(const std::string& label, const std::function<void()>& changes);

   History& history(bool forward);

   /// Moves the newest step of one history to the other, exchanging the manifests.
   void swap_step(bool forward);

   /// Takes back a step of a group that failed, without a redo step.
   /// @return whether it was the newest step
   bool revert_step(int64_t id);

   bool take_step(bool forward);

   /// Sets the unsaved state after a change.
   void mark_changed(bool unsaved);

   /// After a new step: clears the redo history and keeps the newest steps, group members included.
   void settle();

   json::Object data_;
   std::filesystem::path path_;

   /// The layout of the file, or nothing for the manifests'.
   std::optional<json::Layout> layout_;
   PendingImages pending_images_;
   PendingFiles pending_files_;
   int64_t number_;
   std::string schema_;
   bool is_text_ = false;
   std::vector<std::weak_ptr<Document>> partners_;
   bool groups_edits_ = false;
   bool counts_order_ = false;
   History undo_steps_;
   History redo_steps_;

   /// The newest step a typed text made, and when it changed last.
   int64_t typed_step_ = 0;
   std::chrono::steady_clock::time_point typed_at_ = {};

   /// How many edit() calls are running: an inner one is part of the outermost one's step.
   int depth_ = 0;
   int revision_ = 0;
   bool dirty_ = false;
};

/// One undo step across several documents: every edit made while the group is open joins it, and undoing or redoing any
/// of its documents does so in all of them, whole.
class EditGroup : public std::enable_shared_from_this<EditGroup>
{
public:
   /// Runs changes as one undo step. A group inside another one joins it. When the changes throw, the steps they made
   /// are reverted.
   static void run(const std::function<void()>& changes);

   /// The group edits join now, or null outside run().
   static std::shared_ptr<EditGroup> current();

   /// @name What else to do each time the group is undone or redone, after its documents changed
   ///@{
   void on_undo(std::function<void()> action);
   void on_redo(std::function<void()> action);
   ///@}

   /// What to do once if the steps made so far are reverted because the group's changes failed.
   void on_rollback(std::function<void()> action);

private:
   friend class Document;

   /// A step made in the group.
   struct Made
   {
      Document* document;
      int64_t step;
   };

   /// Notes a step a document made inside the group.
   void record(Document& document, int64_t step);

   /// Undoes (or redoes) the group in every member.
   /// @return whether a document changed
   bool step(bool forward);

   /// Settles the history of every member once the outermost group ends without an error.
   void commit();

   /// Reverts the steps made since a mark, newest first, as if they had not happened.
   void roll_back(size_t mark);

   /// Takes out a document that is closed.
   void forget(const Document& document);

   bool is_newest_in(Document& member, bool forward);
   bool has_step_in(Document& member, bool forward);

   /// Drops groups from their members' histories, each whole, with every step below it: those would bring back a part
   /// of the group. The groups of the steps dropped with them go the same way.
   static void drop_through(bool forward, std::vector<std::shared_ptr<EditGroup>> groups);

   /// Steps made in the group, oldest first.
   std::vector<Made> made_;

   /// Documents with a step in the group, in the order of their first one.
   std::vector<Document*> members_;

   /// Each member's unsaved state before its first step in the group.
   std::map<const Document*, bool> was_dirty_;

   std::vector<std::function<void()>> undone_;
   std::vector<std::function<void()>> redone_;

   /// What to do when the changes fail, with the number of steps when it was noted.
   std::vector<std::pair<size_t, std::function<void()>>> rolled_back_;
};

} // namespace jasper
