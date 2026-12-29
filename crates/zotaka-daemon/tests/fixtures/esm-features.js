import { label } from "app-lib";

const extra = await import("pkg/util.js");
document.getElementById("static").textContent = "static:" + label;
document.getElementById("dynamic").textContent = "dynamic:" + extra.tag;
document.getElementById("meta").textContent = "meta:" + import.meta.url;
document.getElementById("resolved").textContent = "resolve:" + import.meta.resolve("app-lib");
