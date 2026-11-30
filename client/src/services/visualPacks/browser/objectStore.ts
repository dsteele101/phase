import type { VisualPackMedia, CatalogRoot } from "../types.ts";

/**
 * A content-addressed object store for visual pack images.
 *
 * This interface abstracts over the underlying storage mechanism (Cache Storage,
 * native filesystem, etc.) so the visual pack backend can work with any backend
 * without knowing the implementation details.
 */
export interface VisualPackObjectStore {
  /** Open/initialize the store. */
  open(): Promise<void>;

  /** Check if an object exists at the given path. */
  contains(path: string): Promise<boolean>;

  /** Verify cached object matches expected hash and size. */
  matches(path: string, expectedHash: CatalogRoot, expectedBytes: number): Promise<boolean>;

  /** Read an object's bytes from the store. */
  read(path: string): Promise<Uint8Array | null>;

  /** Write an object to the store, verifying its SHA-256 hash matches the path. */
  write(path: string, media: VisualPackMedia, bytes: Uint8Array): Promise<void>;

  /** Delete an object from the store. */
  delete(path: string): Promise<void>;

  /** Get a URL that can be used as an `<img>` src for the object at `path`. */
  url(path: string): string;

  /** Whether this store's data persists across browser restarts. */
  persistence(): Promise<"persisted" | "best_effort" | "unsupported">;

  /** Request persistent storage for this store. */
  requestPersistence(): Promise<"persisted" | "best_effort" | "unsupported">;

  /** Usage and quota information for this store. */
  storageOutlook(persistence: "persisted" | "best_effort" | "unsupported"): Promise<{
    usageBytes: number | null;
    quotaBytes: number | null;
    availableBytes: number | null;
    persistence: "persisted" | "best_effort" | "unsupported";
  }>;

  /** A unique identifier for this store instance, used for relocation detection. */
  storeId(): Promise<string>;

  /** Migrate all objects from another store into this one. */
  migrateFrom(source: VisualPackObjectStore, onProgress?: (copied: number, total: number) => void): Promise<void>;

  /** Close/release any resources held by this store. */
  close(): Promise<void>;
}

/** The cache path prefix used by all visual pack stores. */
export const CACHE_PATH_PREFIX = "/__visual-packs/sha256/";

/** Construct the cache path for a content-addressed object. */
export function syntheticCachePath(object: CatalogRoot, media: VisualPackMedia): string {
  return `${CACHE_PATH_PREFIX}${object}.${media === "image/jpeg" ? "jpg" : "svg"}`;
}

/** Extract the catalog root (SHA-256) from a cache path. */
export function catalogRootFromPath(path: string): CatalogRoot | null {
  if (!path.startsWith(CACHE_PATH_PREFIX)) return null;
  const rest = path.slice(CACHE_PATH_PREFIX.length);
  const dotIndex = rest.lastIndexOf(".");
  if (dotIndex <= 0) return null;
  const hash = rest.slice(0, dotIndex);
  if (!/^[0-9a-f]{64}$/.test(hash)) return null;
  return hash as CatalogRoot;
}
