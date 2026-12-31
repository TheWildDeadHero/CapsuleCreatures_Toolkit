import AppKit
import TurquoiseCore

/// A session's metatile pictures, ready to draw into a flipped view (row 0 at the top).
@MainActor
final class MetatilePictures
{
   private static let CHANNEL_BITS = 8

   private var sheet: CGImage?
   private var atlas = MetatileAtlas([])
   private var pictures: [String: CGImage] = [:]

   /// The session and atlas revision the pictures were made for.
   private var made_for: (session: ObjectIdentifier, revision: Int)?

   /// Takes a session's atlas, when it changed.
   func use(_ session: MapSession)
   {
      let wanted = (ObjectIdentifier(session), session.atlas_revision)

      guard made_for.map({ $0 == wanted }) != true else
      {
         return
      }

      made_for = wanted
      atlas = session.atlas
      sheet = MetatilePictures.upside_down(atlas.image)
      pictures = [:]
   }

   /// Draws a metatile, or the missing metatile's picture, scaled into a rectangle.
   func draw(_ name: String?, in target: CGRect, _ context: CGContext, opacity: CGFloat = 1)
   {
      if let picture = picture(of: name)
      {
         context.setAlpha(opacity)
         context.interpolationQuality = .none
         context.draw(picture, in: target)
         context.setAlpha(1)
      }
   }

   private func picture(of name: String?) -> CGImage?
   {
      let key = name ?? ""

      if let made = pictures[key]
      {
         return made
      }

      guard let sheet else
      {
         return nil
      }

      // The sheet is upside down, so slots count from its end.
      let size = MetatileAtlas.METATILE
      let corner = atlas.corner(of: name)
      let made = sheet.cropping(to: CGRect(x: corner.x, y: sheet.height - corner.y - size, width: size, height: size))
      pictures[key] = made
      return made
   }

   /// An image with its rows in reverse: Core Graphics draws images bottom-up, which a flipped view turns over.
   private static func upside_down(_ image: PixelImage) -> CGImage?
   {
      let stride = image.w * PixelImage.RGBA_BYTES
      var bytes: [UInt8] = []
      bytes.reserveCapacity(image.rgba.count)

      for row in (0..<image.h).reversed()
      {
         bytes += image.rgba[row * stride..<(row + 1) * stride]
      }

      guard image.count > 0, let provider = CGDataProvider(data: Data(bytes) as CFData),
            let space = CGColorSpace(name: CGColorSpace.sRGB) else
      {
         return nil
      }

      return CGImage(width: image.w, height: image.h, bitsPerComponent: CHANNEL_BITS,
                     bitsPerPixel: CHANNEL_BITS * PixelImage.RGBA_BYTES, bytesPerRow: stride, space: space,
                     bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
                     decode: nil, shouldInterpolate: false, intent: .defaultIntent)
   }
}
