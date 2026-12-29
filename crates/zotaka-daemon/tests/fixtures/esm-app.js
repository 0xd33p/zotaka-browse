import { heading, formatItem } from "./esm-data.js";

const response = await fetch("/esm-list.json");
const data = await response.json();
const app = document.getElementById("app");
const title = document.createElement("h2");
title.textContent = heading + " (" + data.items.length + ")";
const list = document.createElement("ul");
for (const item of data.items) {
  const entry = document.createElement("li");
  entry.textContent = formatItem(item);
  list.appendChild(entry);
}
app.appendChild(title);
app.appendChild(list);
document.getElementById("status").textContent = "Loaded " + data.items.length;
document.title = "ESM Rendered";
