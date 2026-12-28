using Jade.Core.Documents;
using Jade.Core.Json;
using Xunit;

namespace Jade.Core.Tests;

public class DocumentTests
{
   private static Document make() => new(new JsonObject { ["schema"] = "test/1", ["n"] = 0L }, "test.json", "test/1");

   private static void set(Document document, long value)
   {
      document.edit($"Set {value}", () => document.data["n"] = value);
   }

   [Fact]
   public void undo_and_redo_go_through_the_steps()
   {
      Document document = make();
      set(document, 1);
      set(document, 2);
      Assert.True(document.undo());
      Assert.Equal(1L, document.data["n"]);
      Assert.Equal("Set 2", document.redo_label);
      Assert.True(document.redo());
      Assert.Equal(2L, document.data["n"]);
      Assert.False(document.redo());
   }

   [Fact]
   public void a_change_that_changes_nothing_makes_no_step()
   {
      Document document = make();
      set(document, 0);
      Assert.Null(document.undo_label);
      Assert.False(document.dirty);
   }

   [Fact]
   public void an_edit_that_fails_leaves_the_document_as_it_was()
   {
      Document document = make();
      Assert.Throws<DocumentError>(() => document.edit("Broken", () =>
      {
         document.data["n"] = 5L;
         throw new DocumentError("no");
      }));
      Assert.Equal(0L, document.data["n"]);
      Assert.Null(document.undo_label);
   }

   [Fact]
   public void a_new_step_forgets_what_was_undone()
   {
      Document document = make();
      set(document, 1);
      document.undo();
      set(document, 2);
      Assert.Null(document.redo_label);
   }

   [Fact]
   public void history_keeps_its_newest_steps()
   {
      Document document = make();

      for (long i = 1; i <= Document.HISTORY_LIMIT + 5; i++)
      {
         set(document, i);
      }

      int undone = 0;

      while (document.undo())
      {
         undone++;
      }

      Assert.Equal(Document.HISTORY_LIMIT, undone);
      Assert.Equal(5L, document.data["n"]);
   }

   [Fact]
   public void a_group_is_undone_and_redone_in_every_document()
   {
      (Document a, Document b) = (make(), make());
      EditGroup.run("Both", () =>
      {
         set(a, 1);
         set(b, 1);
      });
      set(b, 2);

      // b's newer step comes off with the group: the files never disagree.
      Assert.True(a.undo());
      Assert.Equal((0L, 0L), (a.data["n"], b.data["n"]));
      Assert.True(b.redo());
      Assert.Equal((1L, 1L), (a.data["n"], b.data["n"]));
      Assert.Equal("Set 2", b.redo_label);
   }

   [Fact]
   public void a_group_that_fails_is_reverted_in_every_document()
   {
      (Document a, Document b) = (make(), make());
      set(a, 7);
      a.undo();
      Assert.Throws<DocumentError>(() => EditGroup.run("Both", () =>
      {
         set(a, 1);
         set(b, 1);
         throw new DocumentError("no");
      }));
      Assert.Equal((0L, 0L), (a.data["n"], b.data["n"]));
      Assert.False(b.dirty);
      Assert.Equal("Set 7", a.redo_label);
   }

   [Fact]
   public void a_step_dropped_from_one_document_takes_its_group_along()
   {
      (Document a, Document b) = (make(), make());
      EditGroup.run("Both", () =>
      {
         set(a, 1);
         set(b, 1);
      });
      a.undo();
      set(a, 3);
      Assert.Null(b.redo_label);
   }
}
