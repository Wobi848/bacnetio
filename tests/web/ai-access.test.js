// The status bar chip of AI access (docs/concept-ai.md): none while off, "on" while on, and the
// device by name while a call of the AI runs.

import { spawnSync } from "node:child_process";
import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { aiChipHtml, aiProposalChipHtml, bridgeCommand } = await import("../../web/ai-access.js");
const { setLanguage } = await import("../../web/i18n.js");

const chip = (ai) => aiChipHtml({ ai, scan: { devices: [{ instance: 1001, name: "AHU-01" }] } }).replace(/<[^>]*>/g, "");

test("the chip says whether AI access is on and what the AI is reading", () => {
  setLanguage("en");
  assert.equal(chip(null), "");
  assert.equal(chip({ on: false, reading: null }), "");
  assert.equal(chip({ on: true, reading: null }), "AI access on");
  assert.equal(chip({ on: true, reading: { tool: "read_device", device: 1001 } }), "AI: reading AHU-01 …");
  assert.equal(chip({ on: true, reading: { tool: "trend", device: 7 } }), "AI: reading #7 …");
  assert.equal(chip({ on: true, reading: { tool: "search", device: null } }), "AI: reading …");
});

test("a chip in the warning colour counts the AI's proposals while AI access is on", () => {
  setLanguage("en");
  const proposals = [{ id: 3 }, { id: 4 }];
  assert.equal(aiProposalChipHtml({ ai: { on: true, proposals: [] } }), "");
  assert.equal(aiProposalChipHtml({ ai: { on: false, proposals } }), "");
  assert.match(aiProposalChipHtml({ ai: { on: true, proposals: [{ id: 3 }] } }), /class="chip warn".*data-id="3">AI proposes 1 write</);
  assert.match(aiProposalChipHtml({ ai: { on: true, proposals } }), />AI proposes 2 writes</);
});

test("the command for an AI program names this program, its port and a data folder of its own", () => {
  assert.equal(bridgeCommand({ program: "/usr/bin/bacnetio", data_dir: null }, "8081"), "/usr/bin/bacnetio mcp --web-port 8081");
  assert.equal(
    bridgeCommand({ program: "C:\\Program Files\\bacnetio.exe", data_dir: "D:\\plants" }, "8082"),
    '"C:\\Program Files\\bacnetio.exe" mcp --web-port 8082 --data-dir "D:\\plants"',
  );
  // nothing known of the program: the name, as on the PATH
  assert.equal(bridgeCommand({ program: null, data_dir: null }, "8081"), "bacnetio mcp --web-port 8081");
});

test("a path with a dollar sign, backtick, quote or exclamation mark reaches a POSIX shell unchanged", { skip: process.platform === "win32" }, () => {
  for (const program of ["/home/a b/bacnetio", "/opt/$HOME/bacnetio", "/opt/`id`/bacnetio", '/opt/say "hi"/bacnetio', "/opt/it's/bacnetio", "/opt/wow!/bacnetio", "/opt/back\\slash/bacnetio"]) {
    const command = bridgeCommand({ program, data_dir: null }, "8081");
    const words = spawnSync("sh", ["-c", `printf '%s\\n' ${command}`], { encoding: "utf8" }).stdout.trimEnd().split("\n");
    assert.deepEqual(words, [program, "mcp", "--web-port", "8081"], command);
  }
});

test("a Windows path without a dollar sign or backtick stays in double quotes, which cmd and PowerShell both take", () => {
  assert.equal(bridgeCommand({ program: "C:/Users/a b/bacnetio.exe", data_dir: "\\\\server\\share\\plants" }, "8081"), '"C:/Users/a b/bacnetio.exe" mcp --web-port 8081 --data-dir "\\\\server\\share\\plants"');
});

test("a Windows path with a dollar sign or a backtick is in single quotes, which PowerShell takes literally", () => {
  assert.equal(
    bridgeCommand({ program: "C:\\Users\\o'brien\\$HOME\\bacnetio.exe", data_dir: "D:\\plant`s" }, "8081"),
    "'C:\\Users\\o''brien\\$HOME\\bacnetio.exe' mcp --web-port 8081 --data-dir 'D:\\plant`s'",
  );
});

test("What the AI did lists the latest five calls with what came of them, and leads to the activity", async () => {
  const { aiCallsHtml, newlyEnded } = await import("../../web/ai-access.js");
  setLanguage("en");
  const call = (id, extra = {}) => ({ id, time: 1765000000 + id, tool: "read_property", device: 1001, result: "ok", problem: false, ...extra });
  const calls = [1, 2, 3, 4, 5, 6].map((id) => call(id)).concat(call(7, { tool: "read_device", result: "partly: 2 of 40 failed", problem: true }));
  const html = aiCallsHtml({ ai: { calls }, scan: { devices: [{ instance: 1001, name: "AHU-01" }] } });
  assert.equal((html.match(/<dt>/g) ?? []).length, 5);
  assert.match(html, /<span class="mono">read_device<\/span> AHU-01 · <span class="err">partly: 2 of 40 failed<\/span>/);
  assert.match(html, /data-act="ai-show-activity">Show all in Activity</);
  assert.match(aiCallsHtml({ ai: { calls: [call(1, { tool: "propose_write", decision: "declined" })] }, scan: {} }), /declined by you/);
  assert.match(aiCallsHtml({ ai: { calls: [] }, scan: {} }), /has not read anything yet/);
  // the page takes in what a call read once it ended, each call once
  const running = call(8, { result: "running" });
  assert.deepEqual(newlyEnded(null, [call(1), running]).map((ended) => ended.id), [1]);
  assert.deepEqual(newlyEnded(new Set([1]), [call(1), call(8)]).map((ended) => ended.id), [8]);
});
