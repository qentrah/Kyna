#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <vector>

using Int = std::int64_t;

static Int simulate(Int actors, Int frames) {
    std::vector<Int> positions;
    std::vector<Int> velocities;
    std::vector<Int> occupancy(4096);
    Int seed = 17;
    for (Int i = 0; i < actors; ++i) {
        seed = (seed * 48271) % 2147483647;
        positions.push_back(seed % 4096);
        velocities.push_back(1 + seed % 3);
    }
    Int checksum = 0;
    for (Int tick = 0; tick < frames; ++tick) {
        for (auto &count : occupancy) count = 0;
        Int pairs = 0;
        for (Int i = 0; i < actors; ++i) {
            const Int cell = positions[i];
            const Int dx = velocities[i];
            const Int next = (cell % 64 + dx) % 64 + (cell - cell % 64 + 64) % 4096;
            positions[i] = next;
            const Int crowd = occupancy[next];
            pairs += crowd;
            occupancy[next] = crowd + 1;
            if (crowd > 0) velocities[i] = 4 - dx;
            checksum = (checksum + next + dx) % 2147483647;
        }
        checksum = (checksum + pairs) % 2147483647;
    }
    return checksum;
}

int main(int argc, char **argv) {
    if (argc != 3) return 1;
    const Int actors = std::strtoll(argv[1], nullptr, 10);
    const Int frames = std::strtoll(argv[2], nullptr, 10);
    if (actors < 1 || actors > 65536 || frames < 1 || frames > 10000) return 1;
    std::cout << simulate(actors, frames) << '\n';
}
