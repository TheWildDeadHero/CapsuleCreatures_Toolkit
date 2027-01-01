/// A JSON value. Objects and arrays are shared by reference, so code that changes a manifest can hold on to a part of
/// it; everything else is a plain value.
public enum Json
{
   case null
   case bool(Bool)
   case int(Int)

   /// A whole number too large for `int`, kept as its digits.
   case big(String)

   case double(Double)
   case string(String)
   case array(JsonArray)
   case object(JsonObject)

   /// The text, or nil when it is something else.
   public var text: String?
   {
      if case .string(let value) = self { return value }
      return nil
   }

   /// The whole number, or nil when it is something else.
   public var integer: Int?
   {
      if case .int(let value) = self { return value }
      return nil
   }

   /// The truth value, or nil when it is something else.
   public var flag: Bool?
   {
      if case .bool(let value) = self { return value }
      return nil
   }

   /// The array, or nil when it is something else.
   public var array: JsonArray?
   {
      if case .array(let value) = self { return value }
      return nil
   }

   /// The object, or nil when it is something else.
   public var object: JsonObject?
   {
      if case .object(let value) = self { return value }
      return nil
   }

   /// A number without a part after its point, however it is written, or nil.
   public var whole: Int?
   {
      if case .double(let value) = self { return Int(exactly: value) }
      return integer
   }

   /// Whether the engine's tools, written in Python, take it as true: everything but null, false, 0 and what is empty.
   var is_truthy: Bool
   {
      switch self
      {
         case .null:
            return false

         case .bool(let value):
            return value

         case .int(let value):
            return value != 0

         case .big:
            return true

         case .double(let value):
            return value != 0

         case .string(let value):
            return !value.isEmpty

         case .array(let value):
            return value.count > 0

         case .object(let value):
            return value.count > 0
      }
   }

   /// The value for a message: a text as it is, others as JSON's source shows them.
   var words: String { text ?? JsonText.repr(self) }

   /// Whether it is null.
   public var is_null: Bool
   {
      if case .null = self { return true }
      return false
   }

   /// A copy sharing no container with the original.
   public func copy() -> Json
   {
      switch self
      {
         case .array(let value):
            return .array(value.copy())

         case .object(let value):
            return .object(value.copy())

         default:
            return self
      }
   }

   /// A whole number, or null for nil.
   public static func optional(_ value: Int?) -> Json { value.map(Json.int) ?? .null }

   /// Text, or null for nil.
   public static func optional(_ value: String?) -> Json { value.map(Json.string) ?? .null }

   /// An array of whole numbers.
   public static func integers(_ values: some Sequence<Int>) -> Json { .array(JsonArray(values.map(Json.int))) }

   /// An array of texts.
   public static func strings(_ values: some Sequence<String>) -> Json { .array(JsonArray(values.map(Json.string))) }
}

extension Json: Equatable
{
   /// Whether two values are the same; the order of an object's keys does not count.
   public static func == (a: Json, b: Json) -> Bool
   {
      switch (a, b)
      {
         case (.null, .null):
            return true

         case (.bool(let left), .bool(let right)):
            return left == right

         case (.int(let left), .int(let right)):
            return left == right

         case (.big(let left), .big(let right)):
            return left == right

         case (.double(let left), .double(let right)):
            return left == right

         case (.string(let left), .string(let right)):
            return left == right

         case (.array(let left), .array(let right)):
            return left == right

         case (.object(let left), .object(let right)):
            return left == right

         default:
            return false
      }
   }
}

// Literals, so manifests are written in code as they look in a file.
extension Json: ExpressibleByNilLiteral, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral,
                ExpressibleByFloatLiteral, ExpressibleByStringInterpolation, ExpressibleByArrayLiteral,
                ExpressibleByDictionaryLiteral
{
   public init(nilLiteral: ()) { self = .null }

   public init(booleanLiteral value: Bool) { self = .bool(value) }

   public init(integerLiteral value: Int) { self = .int(value) }

   public init(floatLiteral value: Double) { self = .double(value) }

   public init(stringLiteral value: String) { self = .string(value) }

   public init(arrayLiteral elements: Json...) { self = .array(JsonArray(elements)) }

   public init(dictionaryLiteral elements: (String, Json)...) { self = .object(JsonObject(elements)) }
}
