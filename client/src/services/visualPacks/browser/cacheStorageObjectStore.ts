import { sha256 } from "../scryfallBackend.ts";
import type { VisualPackObjectStore } from "./objectStore.ts";
import type { VisualPackMedia, CatalogRoot } from "../types.ts";

const CACHE_NAME = "phase-visual-pack-scryfall-images-v1";

/** Cache Storage implementation of VisualPackObjectStore. */
export class CacheStorageObjectStore implements VisualPackObjectStore {
  private cache: Cache | null = null;
  private storeIdCache: string | null = null;

  async open(): Promise<void> {
    await this.getCache();
  }

  private async getCache(): Promise<Cache> {
    if (!this.cache) {
      this.cache = await caches.open(CACHE_NAME);
    }
    return this.cache;
  }

  async contains(path: string): Promise<boolean> {
    const cache = await this.getCache();
    const response = await cache.match(path);
    return response !== undefined;
  }

  async matches(path: string, expectedHash: CatalogRoot, expectedBytes: number): Promise<boolean> {
    const cache = await this.getCache();
    const response = await cache.match(path);
    if (!response) return false;
    const bytes = new Uint8Array(await response.arrayBuffer());
    return bytes.byteLength === expectedBytes && (await sha256(bytes)) === expectedHash;
  }

  async read(path: string): Promise<Uint8Array | null> {
    const cache = await this.getCache();
    const response = await cache.match(path);
    if (!response) return null;
    return new Uint8Array(await response.arrayBuffer());
  }

  async write(path: string, media: VisualPackMedia, bytes: Uint8Array): Promise<void> {
    const cache = await this.getCache();
    const hash = await sha256(bytes);
    const expectedRoot = catalogRootFromPath(path);
    if (expectedRoot !== null && hash !== expectedRoot) {
      throw new Error(`SHA-256 mismatch: expected ${expectedRoot}, got ${hash}`);
    }
    await cache.put(path, new Response(bytes, {
      headers: {
        "Content-Type": media,
        "Content-Length": String(bytes.byteLength),
        "Cache-Control": "public, max-age=31536000, immutable",
      },
    }));
  }

  async delete(path: string): Promise<void> {
    const cache = await this.getCache();
    await cache.delete(path);
  }

  url(path: string): string {
    return path;
  }

  async persistence(): Promise<"persisted" | "best_effort" | "unsupported"> {
    try {
      const manager = navigator.storage;
      if (!manager) return "unsupported";
      return (await manager.persisted()) ? "persisted" : "best_effort";
    } catch {
      return "unsupported";
    }
  }

  async requestPersistence(): Promise<"persisted" | "best_effort" | "unsupported"> {
    try {
      const manager = navigator.storage;
      if (!manager) return "unsupported";
      if (await manager.persisted()) return "persisted";
      return (await manager.persist()) ? "persisted" : "best_effort";
    } catch {
      return "unsupported";
    }
  }

  async storageOutlook(persistence: "persisted" | "best_effort" | "unsupported"): Promise<{
    usageBytes: number | null;
    quotaBytes: number | null;
    availableBytes: number | null;
    persistence: "persisted" | "best_effort" | "unsupported";
  }> {
    let usageBytes: number | null = null;
    let quotaBytes: number | null = null;
    try {
      const report = await navigator.storage?.estimate();
      if (typeof report?.usage === "number") usageBytes = report.usage;
      if (typeof report?.quota === "number") quotaBytes = report.quota;
    } catch {
      // Reported as "would not say" below, exactly like an absent API.
    }
    const availableBytes = usageBytes === null || quotaBytes === null ? null : Math.max(quotaBytes - usageBytes, 0);
    return { usageBytes, quotaBytes, availableBytes, persistence };
  }

  async storeId(): Promise<string> {
    if (this.storeIdCache) return this.storeIdCache;
    this.storeIdCache = `cache:${CACHE_NAME}:${location.origin}`;
    return this.storeIdCache;
  }

  async migrateFrom(source: VisualPackObjectStore, onProgress?: (copied: number, total: number) => void): Promise<void> {
    // For Cache Storage, we can't easily enumerate all entries from another store
    // without knowing their paths. This is a limitation of the Cache API.
    // The caller should provide the list of paths to migrate.
    // This implementation is a no-op; the actual migration is handled at a higher level.
    return;
  }

  async close(): Promise<void> {
    this.cache = null;
  }
}

function catalogRootFromPath(path: string): CatalogRoot | null {
  const CACHE_PATH_PREFIX = "/__visual-packs/sha256/";
  if (!path.startsWith(CACHE_PATH_PREFIX)) return null;
  const rest = path.slice(CACHE_PATH_PREFIX.length);
  const dotIndex = rest.lastIndexOf(".");
  if (dotIndex <= 0) return null;
  const hash = rest.slice(0, dotIndex);
  if (!/^[0-9a-f]{64}$/.test(hash)) return null;
  return hash as CatalogRoot;
}
