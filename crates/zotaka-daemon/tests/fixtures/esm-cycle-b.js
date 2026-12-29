import { a } from "./esm-cycle-a.js";

export const b = "B";

export function readA() {
  return a;
}
