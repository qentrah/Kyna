#include <cinttypes>
#include <cstdio>
#include <cstdlib>

static bool is_prime(std::int64_t n) {
    if (n < 2) return false;
    for (std::int64_t d = 2; d * d <= n; ++d) {
        if (n % d == 0) return false;
    }
    return true;
}

int main(int argc, char** argv) {
    if (argc != 2) return 1;
    const auto limit = std::strtoll(argv[1], nullptr, 10);
    if (limit > INT32_MAX) return 1;
    std::int64_t count = 0;
    for (std::int64_t n = 2; n <= limit; ++n) {
        if (is_prime(n)) ++count;
    }
    std::printf("%" PRId64 "\n", count);
}
