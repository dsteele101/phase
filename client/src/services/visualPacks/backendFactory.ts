import type { VisualPackBackend } from "./backend.ts";
import { ScryfallBrowserVisualPackBackend } from "./browser/scryfallBackend.ts";
import { CacheStorageObjectStore } from "./browser/cacheStorageObjectStore.ts";

export async function createVisualPackBackend(_isTauri: boolean): Promise<VisualPackBackend | null> {
  if (typeof indexedDB === "undefined" || typeof caches === "undefined") {
    return null;
  }
  const store = new CacheStorageObjectStore();
  await store.open();
  return ScryfallBrowserVisualPackBackend.create(store);
}
