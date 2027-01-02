import AppKit
import TurquoiseCore

extension PixelImage
{
   private static let CHANNEL_BITS = 8

   /// The image with its rows in reverse: Core Graphics draws images bottom-up, which a flipped view turns over.
   var upside_down: CGImage?
   {
      let stride = w * PixelImage.RGBA_BYTES
      var bytes: [UInt8] = []
      bytes.reserveCapacity(rgba.count)

      for row in (0..<h).reversed()
      {
         bytes += rgba[row * stride..<(row + 1) * stride]
      }

      guard count > 0, let provider = CGDataProvider(data: Data(bytes) as CFData),
            let space = CGColorSpace(name: CGColorSpace.sRGB) else
      {
         return nil
      }

      return CGImage(width: w, height: h, bitsPerComponent: PixelImage.CHANNEL_BITS,
                     bitsPerPixel: PixelImage.CHANNEL_BITS * PixelImage.RGBA_BYTES, bytesPerRow: stride, space: space,
                     bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
                     decode: nil, shouldInterpolate: false, intent: .defaultIntent)
   }

   /// An image file of any kind macOS reads, or nil.
   init?(system_file path: String)
   {
      guard let data = FileManager.default.contents(atPath: path), let bitmap = NSBitmapImageRep(data: data),
            let image = bitmap.cgImage, let space = CGColorSpace(name: CGColorSpace.sRGB) else
      {
         return nil
      }

      self.init(w: image.width, h: image.height)
      let stride = w * PixelImage.RGBA_BYTES

      // A context can only hold colors multiplied by their opacity; they are divided again below.
      let is_drawn = rgba.withUnsafeMutableBytes { bytes in
         let context = CGContext(data: bytes.baseAddress, width: w, height: h,
                                 bitsPerComponent: PixelImage.CHANNEL_BITS, bytesPerRow: stride, space: space,
                                 bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
         context?.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
         return context != nil
      }

      guard is_drawn else
      {
         return nil
      }

      for pixel in Swift.stride(from: 0, to: rgba.count, by: PixelImage.RGBA_BYTES)
      {
         let alpha = Int(rgba[pixel + PixelImage.ALPHA])

         for channel in pixel..<pixel + PixelImage.ALPHA where alpha > 0
         {
            rgba[channel] = UInt8(min(Int(UInt8.max), Int(rgba[channel]) * Int(UInt8.max) / alpha))
         }
      }
   }

   /// The image the right way up, enlarged, for a drag.
   func picture(zoom: Int) -> NSImage
   {
      let size = NSSize(width: w * zoom, height: h * zoom)
      let image = upside_down

      return NSImage(size: size, flipped: true)
      { target in
         if let image, let context = NSGraphicsContext.current?.cgContext
         {
            context.interpolationQuality = .none
            context.draw(image, in: target)
         }

         return true
      }
   }
}
