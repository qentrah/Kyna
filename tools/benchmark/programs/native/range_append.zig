const std = @import("std");

fn checksum(n: i64) !i64 {
    const allocator = std.heap.c_allocator;
    var ids: std.ArrayList(i64) = .empty;
    defer ids.deinit(allocator);
    var i: i64 = 0;
    while (i < n) : (i += 1) try ids.append(allocator, i);
    var total: i64 = 0;
    for (ids.items) |id| total += id;
    return total;
}

pub fn main() !void {
    var args = std.process.args();
    _ = args.skip();
    const n = try std.fmt.parseInt(i64, args.next() orelse return error.MissingCount, 10);
    var buffer: [32]u8 = undefined;
    try std.fs.File.stdout().writeAll(try std.fmt.bufPrint(&buffer, "{d}\n", .{try checksum(n)}));
}
