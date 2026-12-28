using Jade.Core.Json;
using Xunit;

namespace Jade.Core.Tests;

public class JsonTests
{
   [Theory]
   [InlineData(1.0, "1.0")]
   [InlineData(-0.0, "-0.0")]
   [InlineData(0.1, "0.1")]
   [InlineData(100.0, "100.0")]
   [InlineData(1234.5, "1234.5")]
   [InlineData(0.0001, "0.0001")]
   [InlineData(0.00001, "1e-05")]
   [InlineData(1.5e-7, "1.5e-07")]
   [InlineData(1e15, "1000000000000000.0")]
   [InlineData(1e16, "1e+16")]
   [InlineData(-2.5e22, "-2.5e+22")]
   public void decimals_are_written_as_python_writes_them(double value, string text)
   {
      Assert.Equal(text, JsonText.format(value));
   }

   [Fact]
   public void whole_numbers_keep_their_type_and_size()
   {
      JsonArray list = Assert.IsType<JsonArray>(JsonText.parse("[1, 1.0, 123456789012345678901234567890]"));
      Assert.IsType<long>(list[0]);
      Assert.IsType<double>(list[1]);
      Assert.Equal("[1, 1.0, 123456789012345678901234567890]", JsonText.format(list));
   }

   [Fact]
   public void long_lines_break_and_key_order_stays()
   {
      JsonObject value = new() { ["b"] = JsonArray.repeat("0123456789", 12), ["a"] = 1L };
      string text = JsonText.format(value);
      Assert.StartsWith("{\n  \"b\": [\n    \"0123456789\",\n", text);
      Assert.EndsWith("\n  ],\n  \"a\": 1\n}", text);
   }

   [Fact]
   public void copies_share_nothing_that_changes()
   {
      JsonObject original = new() { ["list"] = new JsonArray([1L]) };
      JsonObject copy = JsonValues.copy_object(original);
      copy.array("list")!.Add(2L);
      Assert.False(JsonValues.same(original, copy));
      Assert.Single(original.array("list")!);
   }
}
