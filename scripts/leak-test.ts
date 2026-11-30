import { mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join } from "node:path";

import { type Leaks, leaksOf } from "./leaks";

const PLATFORM_ID = "leaktest";
const BUNDLE_ID = "dev.atahf.vmux";
const IS_MACOS = process.platform === "darwin";
const PAGE_IS_READY_WITHIN_MS = 60_000;
const STORAGE_SETTLES_FOR_MS = 3_000;
const VMUX_QUITS_WITHIN_MS = 30_000;
const BROWSER_QUITS_WITHIN_MS = 20_000;
const DISK_IMAGE_DETACHES_WITHIN_MS = 40_000;
const WEBKIT_FOLDER = join(homedir(), "Library", "WebKit", BUNDLE_ID);
const LASTS_A_YEAR = "max-age=31536000";

type Outcome = {
  leaks: Leaks;
  inWebKitWhileOpen: number;
  webKitWasOnTheDiskImage: boolean;
};

function isMounted(folder: string): boolean {
  try {
    return statSync(folder).dev !== statSync(dirname(folder)).dev;
  } catch {
    return false;
  }
}

type Scenario = {
  name: string;
  signsOutOnQuit: boolean;
};

const SCENARIOS: Scenario[] = [
  { name: "stays signed in", signsOutOnQuit: false },
  { name: "signs out on quit", signsOutOnQuit: true },
];

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function freshToken(): string {
  return crypto.randomUUID().replaceAll("-", "");
}

function homePage(token: string): string {
  return `<!doctype html>
<html>
  <head><meta charset="utf-8"><title>Leak test</title></head>
  <body>
    <form action="/visited/${token}" method="get">
      <input name="q" autocomplete="on" value="${token}">
    </form>
    <script>
      (async () => {
        const token = ${JSON.stringify(token)};
        localStorage.setItem("token", token);
        await new Promise((resolve, reject) => {
          const opening = indexedDB.open("leaktest", 1);
          opening.onupgradeneeded = () => opening.result.createObjectStore("tokens");
          opening.onerror = () => reject(opening.error);
          opening.onsuccess = () => {
            const writing = opening.result.transaction("tokens", "readwrite");
            writing.objectStore("tokens").put(token, "token");
            writing.oncomplete = resolve;
            writing.onerror = () => reject(writing.error);
          };
        });
        const cache = await caches.open("leaktest");
        await cache.put("/kept-by-the-page", new Response(token));
        await fetch("/cacheable/" + token);
        document.querySelector("form").requestSubmit();
      })().catch(() => fetch("/failed"));
    </script>
  </body>
</html>`;
}

const VISITED_PAGE = `<!doctype html>
<html>
  <head><meta charset="utf-8"><title>Visited</title></head>
  <body><script>fetch("/ready")</script></body>
</html>`;

function serveTheTestSite(token: string, ready: () => void, failed: () => void) {
  return Bun.serve({
    hostname: "127.0.0.1",
    port: 0,
    fetch(request) {
      const path = new URL(request.url).pathname;
      if (path === "/") {
        return new Response(homePage(token), {
          headers: {
            "content-type": "text/html; charset=utf-8",
            "set-cookie": `signin_${token}=1; Max-Age=31536000; Path=/; SameSite=Lax`,
          },
        });
      }
      if (path.startsWith("/cacheable/")) {
        return new Response(`cached ${token}`, {
          headers: { "content-type": "text/plain", "cache-control": LASTS_A_YEAR },
        });
      }
      if (path.startsWith("/visited/")) {
        return new Response(VISITED_PAGE, {
          headers: { "content-type": "text/html; charset=utf-8" },
        });
      }
      if (path === "/ready") ready();
      if (path === "/failed") failed();
      return new Response(null, { status: 204 });
    },
  });
}

function hubStateFor(home: string, scenario: Scenario): string {
  return JSON.stringify({
    platforms: [{ id: PLATFORM_ID, name: "Leak test", home }],
    activePlatformId: PLATFORM_ID,
    resumeWhereLeftOff: false,
    updateAutomatically: false,
    signOutOnQuitPlatformIds: scenario.signsOutOnQuit ? [PLATFORM_ID] : [],
  });
}

async function outputOf(command: string[]): Promise<{ ok: boolean; text: string }> {
  const run = Bun.spawn(command, { stdout: "pipe", stderr: "pipe" });
  const [stdout, stderr] = await Promise.all([
    new Response(run.stdout).text(),
    new Response(run.stderr).text(),
  ]);
  return { ok: (await run.exited) === 0, text: `${stdout}${stderr}`.trim() };
}

const QUIT_FROM_THE_MENU = `tell application "System Events" to tell process "vmux"
  set frontmost to true
  click menu item "Quit vmux" of menu 1 of menu bar item "vmux" of menu bar 1
end tell`;

async function quitFromTheMenu(): Promise<boolean> {
  const quit = await outputOf(["osascript", "-e", QUIT_FROM_THE_MENU]);
  if (!quit.ok) console.error(`osascript: ${quit.text}`);
  return quit.ok;
}

function executableIn(app: string): string {
  return app.endsWith(".app") ? join(app, "Contents", "MacOS", "vmux") : app;
}

function foldersVmuxWritesTo(dataFolder: string): Record<string, string> {
  if (!IS_MACOS) return { "": dataFolder };
  const library = join(homedir(), "Library");
  return {
    "": dataFolder,
    "~/Library/WebKit": join(library, "WebKit", BUNDLE_ID),
    "~/Library/Caches": join(library, "Caches", BUNDLE_ID),
    "~/Library/HTTPStorages": join(library, "HTTPStorages", BUNDLE_ID),
    "~/Library/Saved Application State": join(
      library,
      "Saved Application State",
      `${BUNDLE_ID}.savedState`,
    ),
  };
}

async function powershell(command: string): Promise<string> {
  const run = Bun.spawn(["powershell", "-NoProfile", "-NonInteractive", "-Command", command], {
    stdout: "pipe",
    stderr: "ignore",
  });
  const output = await new Response(run.stdout).text();
  await run.exited;
  return output.trim();
}

async function closeTheMainWindowOf(pid: number): Promise<boolean> {
  return (await powershell(`(Get-Process -Id ${pid}).CloseMainWindow()`)) === "True";
}

async function browserProcessesUsing(folder: string): Promise<number> {
  const escaped = folder.replaceAll("'", "''");
  const count = await powershell(
    `@(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*${escaped}*' }).Count`,
  );
  return Number(count) || 0;
}

async function until(
  condition: () => boolean | Promise<boolean>,
  withinMs: number,
): Promise<boolean> {
  const deadline = Date.now() + withinMs;
  while (Date.now() < deadline) {
    if (await condition()) return true;
    await sleep(500);
  }
  return false;
}

async function run(vmux: string, scenario: Scenario): Promise<Outcome> {
  const folder = mkdtempSync(join(tmpdir(), "vmux-leak-test-"));
  const token = freshToken();
  let pageIsReady = false;
  let pageFailed = false;
  const site = serveTheTestSite(
    token,
    () => (pageIsReady = true),
    () => (pageFailed = true),
  );
  try {
    const startingState = join(folder, "starting-state.json");
    writeFileSync(startingState, hubStateFor(`${site.url.origin}/`, scenario));
    const app = Bun.spawn([executableIn(vmux)], {
      env: { ...process.env, VMUX_USER_DATA: folder, VMUX_STARTING_STATE: startingState },
      stdout: "ignore",
      stderr: "ignore",
    });
    const ready = await until(() => pageIsReady || pageFailed, PAGE_IS_READY_WITHIN_MS);
    if (!ready || pageFailed) {
      app.kill();
      throw new Error(`[${scenario.name}] the test page did not finish writing its data`);
    }
    await sleep(STORAGE_SETTLES_FOR_MS);
    const webKitWasOnTheDiskImage = IS_MACOS && isMounted(WEBKIT_FOLDER);
    if (IS_MACOS) {
      const access = await outputOf(["stat", "-f", "%Su:%Sg %Sp", WEBKIT_FOLDER]);
      console.log(`[${scenario.name}] WebKit's folder while open: ${access.text}`);
    }
    const inWebKitWhileOpen = IS_MACOS
      ? leaksOf(token, { "~/Library/WebKit": WEBKIT_FOLDER }).inSiteStorage.length
      : 0;
    const askedToQuit = IS_MACOS ? await quitFromTheMenu() : await closeTheMainWindowOf(app.pid);
    if (!askedToQuit) {
      app.kill();
      throw new Error(`[${scenario.name}] vmux could not be asked to quit`);
    }
    const quit = await Promise.race([app.exited.then(() => true), sleep(VMUX_QUITS_WITHIN_MS)]);
    if (!quit) {
      app.kill();
      throw new Error(`[${scenario.name}] vmux did not quit`);
    }
    if (IS_MACOS) {
      await until(() => !isMounted(WEBKIT_FOLDER), DISK_IMAGE_DETACHES_WITHIN_MS);
    } else {
      await until(async () => (await browserProcessesUsing(folder)) === 0, BROWSER_QUITS_WITHIN_MS);
    }
    const leaks = leaksOf(token, foldersVmuxWritesTo(folder));
    return { leaks, inWebKitWhileOpen, webKitWasOnTheDiskImage };
  } finally {
    await site.stop(true);
    rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
  }
}

function problemsOnMacos({ leaks, inWebKitWhileOpen, webKitWasOnTheDiskImage }: Outcome): string[] {
  const problems: string[] = [];
  if (!webKitWasOnTheDiskImage)
    problems.push("WebKit's folder was not on the encrypted disk image");
  if (inWebKitWhileOpen === 0) {
    problems.push("the token never reached WebKit's folder, so the scan proves nothing");
  }
  if (leaks.inSiteStorage.length + leaks.elsewhere.length > 0) {
    problems.push("the token is on disk after the disk image was detached");
  }
  return problems;
}

function problemsWith(scenario: Scenario, outcome: Outcome): string[] {
  if (IS_MACOS) return problemsOnMacos(outcome);
  const { leaks } = outcome;
  const problems: string[] = [];
  if (leaks.elsewhere.length > 0) problems.push("the token is outside cookies and site storage");
  if (scenario.signsOutOnQuit && leaks.inSiteStorage.length > 0) {
    problems.push("the token outlasted signing out");
  }
  if (!scenario.signsOutOnQuit && leaks.inSiteStorage.length === 0) {
    problems.push("the token is missing from site storage, so the scan proves nothing");
  }
  return problems;
}

const vmux = process.argv[2];
if (!vmux) throw new Error("Usage: bun scripts/leak-test.ts <path to vmux.exe or vmux.app>");
if (IS_MACOS && !process.env.CI) {
  throw new Error(
    "On macOS WebKit keeps the data of every vmux in ~/Library, so this test runs only in CI",
  );
}

let failed = false;
for (const scenario of SCENARIOS) {
  const outcome = await run(vmux, scenario);
  const { leaks } = outcome;
  if (IS_MACOS) {
    console.log(
      `[${scenario.name}] while open: WebKit's folder ${outcome.webKitWasOnTheDiskImage ? "was" : "was not"} on the disk image, ${outcome.inWebKitWhileOpen} files in it held the token`,
    );
  }
  console.log(
    `[${scenario.name}] scanned ${leaks.filesScanned} files: ${leaks.inSiteStorage.length} in cookies or site storage, ${leaks.elsewhere.length} elsewhere`,
  );
  for (const path of leaks.inSiteStorage) console.log(`  site storage: ${path}`);
  for (const path of leaks.elsewhere) console.log(`  elsewhere: ${path}`);
  for (const problem of problemsWith(scenario, outcome)) {
    console.error(`[${scenario.name}] ${problem}`);
    failed = true;
  }
}
if (failed) process.exit(1);
