/** Keys in `storage.local` for extension reloads after an update. */
export const RELOAD_KEY = "reloadedForVersion";
/** Set by the panel when hello names another extension version; the background reloads on panel close. */
export const PENDING_RELOAD_KEY = "pendingReloadVersion";
/** Another protocol number means reload at once; this remembers which one was handled. */
export const PROTOCOL_RELOAD_KEY = "reloadedForProtocol";
