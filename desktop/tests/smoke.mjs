// Exercise the compiled UI without issuing system commands or network probes.
import { JSDOM } from "jsdom";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { setTimeout as pause } from "node:timers/promises";
const { window } = new JSDOM('<div id="root"></div>', {
  url: "http://localhost",
  runScripts: "outside-only",
});
const events = [];
window.__TAURI_INTERNALS__ = {
  invoke: async (cmd, args) => {
    events.push([cmd, args]);
    if (cmd === "scan")
      return {
        linux: true,
        full: {
          metrics: {
            state: "HTTPS reachable",
            timestamp: 1750000000,
            latency_ms: args.offline ? null : 16,
            loss_pct: args.offline ? null : 0,
          },
          checks: [
            "interfaces",
            "routes",
            "dns_config",
            "tunnel_indicators",
            ...(args.offline ? [] : ["tcp", "https", "dns", "gateway"]),
          ].map((name, i) => ({
            name,
            status: i < 4 ? "info" : "pass",
            detail: "Sample detail",
          })),
          findings: [args.offline ? "Local inspection" : "No fault detected."],
        },
        summaries: Array(10).fill("Test fixture"),
      };
    if (cmd === "history")
      return [{ timestamp: 1750000000, state: "unverified" }];
    if (cmd === "repair_action")
      return args.confirm ? "Confirmed" : "Preview only";
    return "Saved.";
  },
};
const file = readdirSync("dist/assets").find((f) => f.endsWith(".js"));
window.eval(readFileSync("dist/assets/" + file, "utf8"));
async function until(test) {
  for (let i = 0; i < 100; i++) {
    if (test()) return;
    await pause(25);
  }
  throw Error("Timed out: " + window.document.body.textContent);
}
async function click(label) {
  const get = () =>
    [...window.document.querySelectorAll("button,label")].find(
      (n) => n.textContent.trim() === label && !n.disabled,
    );
  await until(get);
  get().click();
  await pause(40);
}
await until(() =>
  window.document
    .querySelector(".findings")
    ?.textContent.includes("Local inspection"),
);
assert.equal(events[0][1].offline, true);
await click("Local only");
await until(() => window.document.querySelector(".pass"));
await click("Diagnostics");
assert.equal(window.document.querySelectorAll("details").length, 8);
await click("Interfaces");
assert.equal(window.document.querySelectorAll("details").length, 3);
await click("Repairs");
await click("Preview");
await click("Cancel");
assert.equal(
  events.filter(([name, args]) => name === "repair_action" && args.confirm)
    .length,
  0,
);
await click("History");
await click("Clear history");
await click("Confirm");
await click("Privacy");
await click("Save to Downloads");
assert(
  events.some(([name, args]) => name === "export_report" && args.redacted),
);
await click("Overview");
await click("Local only");
assert.equal(events.at(-1)[1].offline, true);
window.close();
console.log("Desktop UI smoke test passed");
