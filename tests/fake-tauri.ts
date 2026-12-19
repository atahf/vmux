import type { HubState } from "@/lib/bindings.gen";
import type { PlatformIcons } from "@/lib/hub";

export type HubPage = "chrome" | "overlay" | "prompt";

export type Call = {
  cmd: string;
  args: Record<string, unknown>;
};

export type FakeTauriSetup = {
  page: HubPage;
  state: HubState;
  icons: PlatformIcons;
  replies: Record<string, unknown>;
};

type Callback = (message: unknown) => void;

export type FakeTauri = {
  calls: Call[];
  replies: Record<string, unknown>;
  emit: (event: string, payload: unknown) => void;
};

declare global {
  interface Window {
    fakeTauri: FakeTauri;
    __TAURI_INTERNALS__: unknown;
  }
}

export function installFakeTauri(setup: FakeTauriSetup): void {
  const callbacks = new Map<number, Callback>();
  const listeners = new Map<string, number[]>();
  let nextCallbackId = 1;
  const calls: Call[] = [];
  const replies = { ...setup.replies };
  const answers: Record<string, () => unknown> = {
    get_state: () => setup.state,
    get_icons: () => setup.icons,
  };

  const emit = (event: string, payload: unknown): void => {
    for (const id of listeners.get(event) ?? []) callbacks.get(id)?.({ event, id, payload });
  };

  window.__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: setup.page },
    },
    transformCallback: (callback: Callback, once = false): number => {
      const id = nextCallbackId++;
      callbacks.set(id, (message) => {
        if (once) callbacks.delete(id);
        callback(message);
      });
      return id;
    },
    unregisterCallback: (id: number): void => {
      callbacks.delete(id);
    },
    convertFileSrc: (path: string): string => path,
    invoke: (cmd: string, args: Record<string, unknown> = {}): Promise<unknown> => {
      if (cmd === "plugin:event|listen") {
        const event = String(args.event);
        const handler = Number(args.handler);
        listeners.set(event, [...(listeners.get(event) ?? []), handler]);
        return Promise.resolve(handler);
      }
      if (cmd === "plugin:event|unlisten") return Promise.resolve(null);
      calls.push({ cmd, args: JSON.parse(JSON.stringify(args)) as Record<string, unknown> });
      const answer = answers[cmd];
      if (answer) return Promise.resolve(answer());
      return Promise.resolve(replies[cmd] ?? null);
    },
  };

  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (event: string, id: number): void => {
      listeners.set(
        event,
        (listeners.get(event) ?? []).filter((listening) => listening !== id),
      );
    },
  };

  window.fakeTauri = { calls, replies, emit };
}
