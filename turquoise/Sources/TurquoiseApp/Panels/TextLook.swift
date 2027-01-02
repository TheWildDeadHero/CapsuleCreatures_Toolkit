import AppKit
import SwiftUI
import TurquoiseCore

/// How the texts of a panel look.
extension TextStyle
{
   var color: NSColor
   {
      switch self
      {
         case .normal, .heading, .mono:
            return .labelColor

         case .muted:
            return .secondaryLabelColor

         case .error:
            return .systemRed

         case .warning:
            return .systemOrange
      }
   }

   var font: Font
   {
      switch self
      {
         case .heading:
            return .headline

         case .mono:
            return .system(.body, design: .monospaced)

         default:
            return .body
      }
   }
}

/// How source text looks. The system's colors follow the light and the dark appearance.
extension CodeField.SpanKind
{
   var color: NSColor
   {
      switch self
      {
         case .keyword:
            return .systemPink

         case .type:
            return .systemTeal

         case .text:
            return .systemRed

         case .number:
            return .systemBlue

         case .comment:
            return .secondaryLabelColor

         case .reference:
            return .systemPurple

         case .problem:
            return .systemOrange
      }
   }
}

extension Color8
{
   /// The color as AppKit draws it.
   var shown: NSColor
   {
      let part = { (channel: UInt8) in CGFloat(channel) / CGFloat(UInt8.max) }
      return NSColor(srgbRed: part(r), green: part(g), blue: part(b), alpha: 1)
   }
}
