const std = @import("std");

fn simulate(actors: usize, frames: usize) !i64 {
    const allocator = std.heap.c_allocator;
    var positions: std.ArrayList(i64) = .empty;
    defer positions.deinit(allocator);
    var velocities: std.ArrayList(i64) = .empty;
    defer velocities.deinit(allocator);
    var occupancy = [_]i64{0} ** 4096;
    var seed: i64 = 17;
    for (0..actors) |_| {
        seed = @rem(seed * 48271, 2147483647);
        try positions.append(allocator, @rem(seed, 4096));
        try velocities.append(allocator, 1 + @rem(seed, 3));
    }

    var checksum: i64 = 0;
    for (0..frames) |_| {
        @memset(&occupancy, 0);
        var pairs: i64 = 0;
        for (positions.items, velocities.items) |*cell, *velocity| {
            const dx = velocity.*;
            const next = @rem(@rem(cell.*, 64) + dx, 64) + @rem(cell.* - @rem(cell.*, 64) + 64, 4096);
            cell.* = next;
            const crowd = &occupancy[@intCast(next)];
            pairs += crowd.*;
            if (crowd.* > 0) velocity.* = 4 - dx;
            crowd.* += 1;
            checksum = @rem(checksum + next + dx, 2147483647);
        }
        checksum = @rem(checksum + pairs, 2147483647);
    }
    return checksum;
}

pub fn main() !void {
    var args = std.process.args();
    _ = args.skip();
    const actors = try std.fmt.parseInt(usize, args.next() orelse return error.MissingActors, 10);
    const frames = try std.fmt.parseInt(usize, args.next() orelse return error.MissingFrames, 10);
    if (actors < 1 or actors > 65536 or frames < 1 or frames > 10000) return error.InvalidSize;
    var buffer: [32]u8 = undefined;
    try std.fs.File.stdout().writeAll(try std.fmt.bufPrint(&buffer, "{d}\n", .{try simulate(actors, frames)}));
}
