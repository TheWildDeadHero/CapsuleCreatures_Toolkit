import SwiftUI
import TurquoiseCore

/// The two layouts to choose from, each with a small drawing of its window.
struct LayoutChoice: View
{
   let chosen: StudioLayout
   let choose: (StudioLayout) -> Void

   var body: some View
   {
      HStack(alignment: .top, spacing: Spacing.LARGE)
      {
         ForEach(StudioLayout.allCases, id: \.self) { layout in
            LayoutCard(layout: layout, is_chosen: layout == chosen) { choose(layout) }
         }
      }
   }
}

/// One of the layouts: a picture with its name and what it is like.
private struct LayoutCard: View
{
   private static let WIDTH: CGFloat = 260
   private static let CORNER: CGFloat = 10
   private static let LINE: CGFloat = 1
   private static let CHOSEN_LINE: CGFloat = 3

   let layout: StudioLayout
   let is_chosen: Bool
   let choose: () -> Void

   private var title: String { layout == .native ? "Mac" : "Python editor" }

   private var description: String
   {
      switch layout
      {
         case .native:
            return "Like other Mac apps: every page in the sidebar, the builds in the toolbar, details in an " +
                   "inspector, and a list's actions below it, in its menu and on keys."

         case .python:
            return "Like the Python version of the Studio: the pages at the top, their parts in tabs, and buttons " +
                   "beside each list."
      }
   }

   var body: some View
   {
      let line: Color = is_chosen ? .accentColor : Color(nsColor: .separatorColor)

      Button(action: choose)
      {
         VStack(alignment: .leading, spacing: Spacing.SMALL)
         {
            LayoutDrawing(layout: layout)
            Label(title, systemImage: is_chosen ? "checkmark.circle.fill" : "circle").font(.headline)
            Text(description)
               .foregroundColor(.secondary)
               .multilineTextAlignment(.leading)
               .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
         }
         .padding(Spacing.LARGE)
         .frame(width: LayoutCard.WIDTH, alignment: .topLeading)
         .frame(maxHeight: .infinity, alignment: .topLeading)
         .contentShape(Rectangle())
         .overlay(RoundedRectangle(cornerRadius: LayoutCard.CORNER)
            .strokeBorder(line, lineWidth: is_chosen ? LayoutCard.CHOSEN_LINE : LayoutCard.LINE))
      }
      .buttonStyle(.plain)
      .accessibilityLabel("\(title). \(description)")
      .accessibilityAddTraits(is_chosen ? .isSelected : [])
   }
}

/// A small drawing of a layout's window.
private struct LayoutDrawing: View
{
   private static let HEIGHT: CGFloat = 130
   private static let GAP: CGFloat = 4
   private static let CORNER: CGFloat = 3
   private static let BAR: CGFloat = 12
   private static let ROW: CGFloat = 7
   private static let SIDEBAR: CGFloat = 56
   private static let LIST: CGFloat = 40
   private static let INSPECTOR: CGFloat = 46
   private static let ROWS = 7
   private static let TABS = 6

   let layout: StudioLayout

   var body: some View
   {
      picture
         .padding(Spacing.SMALL)
         .frame(maxWidth: .infinity)
         .frame(height: LayoutDrawing.HEIGHT)
         .background(Color(nsColor: .controlBackgroundColor))
         .clipShape(RoundedRectangle(cornerRadius: LayoutDrawing.CORNER))
         .accessibilityHidden(true)
   }

   @ViewBuilder
   private var picture: some View
   {
      switch layout
      {
         case .native:
            HStack(spacing: LayoutDrawing.GAP)
            {
               rows(chosen: 2).frame(width: LayoutDrawing.SIDEBAR)

               VStack(spacing: LayoutDrawing.GAP)
               {
                  shape().frame(height: LayoutDrawing.BAR)

                  HStack(spacing: LayoutDrawing.GAP)
                  {
                     shape()
                     shape().frame(width: LayoutDrawing.INSPECTOR)
                  }
               }
            }

         case .python:
            VStack(spacing: LayoutDrawing.GAP)
            {
               HStack(spacing: LayoutDrawing.GAP)
               {
                  ForEach(0..<LayoutDrawing.TABS, id: \.self) { shape(is_chosen: $0 == 0) }
               }
               .frame(height: LayoutDrawing.BAR)

               HStack(spacing: LayoutDrawing.GAP)
               {
                  rows(chosen: 0).frame(width: LayoutDrawing.LIST)
                  shape()
               }
            }
      }
   }

   private func rows(chosen: Int) -> some View
   {
      VStack(spacing: LayoutDrawing.GAP)
      {
         ForEach(0..<LayoutDrawing.ROWS, id: \.self) { shape(is_chosen: $0 == chosen).frame(height: LayoutDrawing.ROW) }
         Spacer(minLength: 0)
      }
   }

   private func shape(is_chosen: Bool = false) -> some View
   {
      RoundedRectangle(cornerRadius: LayoutDrawing.CORNER)
         .fill(is_chosen ? Color.accentColor : Color(nsColor: .separatorColor))
   }
}
