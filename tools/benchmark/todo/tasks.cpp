#include <boost/json/src.hpp>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>

namespace json = boost::json;
constexpr auto store = "tasks.json";

void save(const json::array& tasks) {
    auto encoded = json::serialize(tasks);
    std::ofstream file;
    file.exceptions(std::ios::badbit | std::ios::failbit);
    file.open(store, std::ios::binary);
    file.write(encoded.data(), encoded.size());
    file.close();
}

int main(int argc, char** argv) {
    if (argc != 2) return 1;
    const int count = std::stoi(argv[1]);
    json::array tasks;
    for (int i = 0; i < count; ++i) {
        tasks.emplace_back(json::object{{"title", "Task " + std::to_string(i)}, {"done", false}});
        save(tasks);
    }
    for (int step : {2, 6}) {
        for (int i = 0; i < count; i += step) {
            auto& done = tasks[i].as_object().at("done").as_bool();
            done = !done;
            save(tasks);
        }
    }
    std::ifstream file(store, std::ios::binary);
    std::string encoded{std::istreambuf_iterator<char>(file), {}};
    std::cout << json::serialize(json::parse(encoded)) << '\n';
}
