const std = @import("std");

fn isPrime(n: i64) bool {
    if (n < 2) return false;
    var d: i64 = 2;
    while (d * d <= n) : (d += 1) {
        if (@rem(n, d) == 0) return false;
    }
    return true;
}

pub fn main() !void {
    var args = std.process.args();
    _ = args.skip();
    const limit = try std.fmt.parseInt(i64, args.next() orelse return error.MissingLimit, 10);
    if (limit > 2147483647) return error.InvalidLimit;
    var count: i64 = 0;
    var i: i64 = 2;
    while (i <= limit) : (i += 1) {
        if (isPrime(i)) count += 1;
    }
    var buffer: [32]u8 = undefined;
    try std.fs.File.stdout().writeAll(try std.fmt.bufPrint(&buffer, "{d}\n", .{count}));
}
