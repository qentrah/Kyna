import { readFileSync, writeFileSync } from "node:fs";

const count = Number(process.argv[2]);
const store = "tasks.json";
const tasks = [];
const save = () => writeFileSync(store, JSON.stringify(tasks));

for (let i = 0; i < count; i++) {
  tasks.push({ title: `Task ${i}`, done: false });
  save();
}
for (const step of [2, 6]) {
  for (let i = 0; i < count; i += step) {
    tasks[i].done = !tasks[i].done;
    save();
  }
}
console.log(JSON.stringify(JSON.parse(readFileSync(store, "utf8"))));
