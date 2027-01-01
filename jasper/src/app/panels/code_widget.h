/// @file
/// The widget of a source: its text beside the numbers of the lines, where problems have a mark.
#pragma once

#include <memory>
#include <optional>
#include <string>
#include <vector>

#include <GroupView.h>

#include "panels/source_view.h"
#include "panels/widget.h"

namespace jasper::app
{

/// The numbers of a source's lines.
class LineNumbers : public BView
{
public:
   explicit LineNumbers(const SourceView& source);

   void show_marks(std::vector<CodeNode::Mark> marks);

   /// Fits the width to the highest number, and draws the numbers again.
   void follow_text();

   void Draw(BRect update) override;

private:
   const SourceView& source_;
   std::vector<CodeNode::Mark> marks_;
   float width_ = 0;
};

class CodeWidget : public BGroupView, public Widget
{
public:
   explicit CodeWidget(const Dispatch& dispatch);

   BView* view() override;
   void AttachedToWindow() override;
   void MessageReceived(BMessage* message) override;
   void commit() override;

protected:
   void show_node(const Node& node) override;
   void enable(bool is_enabled) override;

private:
   /// Colors a changed text and hands it to the page.
   void take_change();

   /// Jumps to the node's target and puts its insertion in, each once.
   void follow_requests();

   SourceView* source_;
   LineNumbers* numbers_;
   CodeNode shown_;

   /// Whether the user changed the text and the page does not know yet.
   bool is_changed_ = false;

   /// Texts on their way to the page. Until they are there, the page's own is an older one.
   std::shared_ptr<int> underway_ = std::make_shared<int>(0);

   /// The numbers of the last target and insertion used.
   int target_ = 0;
   int insertion_ = 0;
};

} // namespace jasper::app
