import json
import sys
from pathlib import Path

store = Path("tasks.json")
tasks = []


def save():
    store.write_text(json.dumps(tasks, separators=(",", ":")), encoding="utf-8")


for i in range(int(sys.argv[1])):
    tasks.append({"title": f"Task {i}", "done": False})
    save()

for step in (2, 6):
    for i in range(0, len(tasks), step):
        tasks[i]["done"] = not tasks[i]["done"]
        save()

print(json.dumps(json.loads(store.read_text(encoding="utf-8")), separators=(",", ":")))
