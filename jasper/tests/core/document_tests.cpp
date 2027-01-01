/// @file
/// Tests of documents, their history and edits across several of them.
#include <memory>

#include "checks.h"
#include "documents/document.h"
#include "errors.h"
#include "text.h"

using namespace jasper;

namespace
{

std::unique_ptr<Document> make()
{
   return std::make_unique<Document>(json::Object{{"schema", "test/1"}, {"n", 0}}, "test.json", "test/1");
}

void set(Document& document, int value)
{
   document.edit(message("Set ", value), [&] { document.edit_data().set("n", value); });
}

int64_t number(const Document& document)
{
   return document.data().integer("n", -1);
}

} // namespace

TEST(undo_and_redo_go_through_the_steps)
{
   auto document = make();
   set(*document, 1);
   set(*document, 2);
   CHECK(document->undo());
   CHECK_EQUAL(1, number(*document));
   CHECK(document->redo_label() == "Set 2");
   CHECK(document->redo());
   CHECK_EQUAL(2, number(*document));
   CHECK(!document->redo());
}

TEST(a_change_that_changes_nothing_makes_no_step)
{
   auto document = make();
   set(*document, 0);
   CHECK(!document->undo_label());
   CHECK(!document->dirty());
}

TEST(an_edit_that_fails_leaves_the_document_as_it_was)
{
   auto document = make();
   CHECK(tests::throws<DocumentError>([&]
   {
      document->edit("Broken", [&]
      {
         document->edit_data().set("n", 5);
         throw DocumentError("no");
      });
   }));
   CHECK_EQUAL(0, number(*document));
   CHECK(!document->undo_label());
}

TEST(a_new_step_forgets_what_was_undone)
{
   auto document = make();
   set(*document, 1);
   document->undo();
   set(*document, 2);
   CHECK(!document->redo_label());
}

TEST(history_keeps_its_newest_steps)
{
   constexpr int kMore = 5;
   auto document = make();

   for (int i = 1; i <= static_cast<int>(Document::kHistoryLimit) + kMore; i++)
   {
      set(*document, i);
   }

   size_t undone = 0;

   while (document->undo())
   {
      undone++;
   }

   CHECK_EQUAL(Document::kHistoryLimit, undone);
   CHECK_EQUAL(kMore, number(*document));
}

TEST(a_group_is_undone_and_redone_in_every_document)
{
   auto a = make();
   auto b = make();
   EditGroup::run([&]
   {
      set(*a, 1);
      set(*b, 1);
   });
   set(*b, 2);

   // b's newer step comes off with the group: the files never disagree.
   CHECK(a->undo());
   CHECK(number(*a) == 0 && number(*b) == 0);
   CHECK(b->redo());
   CHECK(number(*a) == 1 && number(*b) == 1);
   CHECK(b->redo_label() == "Set 2");
}

TEST(a_group_that_fails_is_reverted_in_every_document)
{
   auto a = make();
   auto b = make();
   set(*a, 7);
   a->undo();
   CHECK(tests::throws<DocumentError>([&]
   {
      EditGroup::run([&]
      {
         set(*a, 1);
         set(*b, 1);
         throw DocumentError("no");
      });
   }));
   CHECK(number(*a) == 0 && number(*b) == 0);
   CHECK(!b->dirty());
   CHECK(a->redo_label() == "Set 7");
}

TEST(a_step_dropped_from_one_document_takes_its_group_along)
{
   auto a = make();
   auto b = make();
   EditGroup::run([&]
   {
      set(*a, 1);
      set(*b, 1);
   });
   a->undo();
   set(*a, 3);
   CHECK(!b->redo_label());
}

TEST(a_closed_document_leaves_its_groups)
{
   auto a = make();
   auto b = make();
   EditGroup::run([&]
   {
      set(*a, 1);
      set(*b, 1);
   });
   b.reset();
   CHECK(a->undo());
   CHECK_EQUAL(0, number(*a));
}
