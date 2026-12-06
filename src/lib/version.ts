/**
 * The app's version as shown to users: `v<version>` for releases and other
 * builds, `nightly-<commit>` for nightly builds (set at build time, see
 * vite.config.ts). Unit tests, which don't build with vite.config.ts, see "dev".
 */
export const appVersion: string = typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "dev";
