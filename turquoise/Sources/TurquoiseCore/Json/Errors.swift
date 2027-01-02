import Foundation

/// An error whose message is shown to the user as it is.
public protocol MessageError: Error
{
   /// What went wrong, in words.
   var message: String { get }
}

/// Text that is not JSON, or a file that does not hold what it should.
public struct JsonError: MessageError
{
   public let message: String

   public init(_ message: String)
   {
      self.message = message
   }
}

/// An edit was refused (an unknown name, a file that exists already, ...).
public struct DocumentError: MessageError
{
   public let message: String

   public init(_ message: String)
   {
      self.message = message
   }
}

/// A manifest rule was broken; the message says where and how.
public struct ManifestError: MessageError
{
   public let message: String

   public init(_ message: String)
   {
      self.message = message
   }
}

/// The words for any error: its own message, or the system's.
public func words(for error: Error) -> String
{
   return (error as? MessageError)?.message ?? error.localizedDescription
}
