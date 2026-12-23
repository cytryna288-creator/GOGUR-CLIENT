import { invoke } from "@tauri-apps/api/core";

export type Loader = "vanilla" | "fabric" | "quilt" | "forge" | "neoforge";
export type Settings = {
  language: "pl" | "en"; theme: string; ramMb: number; jvmArgs: string; gameDir: string;
  checkUpdates: boolean; showSnapshots: boolean; offlineName: string; selectedInstance: string | null;
};
export type Instance = {
  id: string; name: string; mcVersion: string; loader: Loader; loaderVersion: string; gameDir: string;
  ramMb: number | null; jvmArgs: string; javaPath: string; lastPlayed: number | null;
};
export type GameStatus = { state: "idle" | "preparing" | "running"; instanceId: string; stage: string; done: number; total: number; error: string | null };
export type ModFile = {
  fileName: string; enabled: boolean; size: number;
  meta: { id: string; name: string; version: string; description: string; loaders: string[] };
  issues: { level: "error" | "warning"; message: string }[];
};
export type Recommendation = { slug: string; name: string; description: string; loaders: string[] };
export type Account = { loggedIn: boolean; name: string; uuid: string; skinUrl: string; offlineAllowed: boolean; loginAvailable: boolean };
export type DeviceCode = { user_code: string; verification_uri: string };
export type NewsItem = { title: string; body: string; date: string; kind: string };
export type LauncherConfig = {
  revision: number; homeTitle: string; homeText: string; youtubeUrl: string; youtubeProxyUrl: string;
  discordUrl: string; discordText: string; news: NewsItem[];
};
export type Video = { id: string; title: string; published: string; thumbnail: string };
export type Feed = { videos: Video[]; source: string; stale: boolean; error: string | null };
export type UpdateInfo = { configured: boolean; current: string; available: string | null; notes: string };

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  resetSettings: () => invoke<Settings>("reset_settings"),
  appInfo: () => invoke<{ version: string; dataDir: string; os: string; arch: string }>("app_info"),
  clearCache: () => invoke<number>("clear_cache"),
  listInstances: () => invoke<Instance[]>("list_instances"),
  saveInstance: (instance: Instance) => invoke<Instance>("save_instance", { instance }),
  deleteInstance: (id: string, deleteFiles: boolean) => invoke<void>("delete_instance", { id, deleteFiles }),
  openFolder: (id: string, sub = "") => invoke<void>("open_instance_folder", { id, sub }),
  gameVersions: () => invoke<{ id: string; type: string }[]>("game_versions"),
  loaderVersions: (loader: Loader, game: string) => invoke<string[]>("loader_versions", { loader, game }),
  play: (instanceId: string, offline: boolean) => invoke<void>("play", { instanceId, offline }),
  stopGame: () => invoke<void>("stop_game"),
  gameStatus: () => invoke<GameStatus>("game_status"),
  listMods: (instanceId: string) => invoke<ModFile[]>("list_mods", { instanceId }),
  importMods: (instanceId: string, paths: string[]) => invoke<number>("import_mods", { instanceId, paths }),
  setModEnabled: (instanceId: string, fileName: string, enabled: boolean) => invoke<void>("set_mod_enabled", { instanceId, fileName, enabled }),
  removeMod: (instanceId: string, fileName: string) => invoke<void>("remove_mod", { instanceId, fileName }),
  copyMod: (fromId: string, toId: string, fileName: string) => invoke<void>("copy_mod", { fromId, toId, fileName }),
  recommendedMods: () => invoke<Recommendation[]>("recommended_mods"),
  installRecommended: (instanceId: string, slug: string) => invoke<string[]>("install_recommended", { instanceId, slug }),
  memoryInfo: () => invoke<{ totalMb: number; usedMb: number; recommendedMb: number }>("memory_info"),
  jvmProfiles: () => invoke<{ id: string; name: string; description: string; args: string }[]>("jvm_profiles"),
  readOptions: (instanceId: string) => invoke<Record<string, string>>("read_game_options", { instanceId }),
  writeOptions: (instanceId: string, options: Record<string, string>) => invoke<void>("write_game_options", { instanceId, options }),
  restoreOptions: (instanceId: string) => invoke<void>("restore_game_options", { instanceId }),
  account: () => invoke<Account>("account_info"),
  loginStart: () => invoke<DeviceCode>("login_start"),
  loginWait: () => invoke<void>("login_wait"),
  loginCancel: () => invoke<void>("login_cancel"),
  logout: () => invoke<void>("logout"),
  config: () => invoke<LauncherConfig>("launcher_config"),
  refreshConfig: () => invoke<LauncherConfig>("refresh_config"),
  youtubeFeed: (force: boolean) => invoke<Feed>("youtube_feed", { force }),
  openVideo: (id: string) => invoke<void>("open_video", { id }),
  openDiscord: () => invoke<void>("open_discord"),
  adminStatus: () => invoke<{ available: boolean; loggedIn: boolean }>("admin_status"),
  adminLogin: (keyFile: string) => invoke<void>("admin_login", { keyFile }),
  adminLogout: () => invoke<void>("admin_logout"),
  adminPublish: (config: LauncherConfig, exportTo: string) => invoke<void>("admin_publish", { config, exportTo }),
  adminSetYoutubeKey: (key: string) => invoke<void>("admin_set_youtube_key", { key }),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  cancelUpdate: () => invoke<void>("cancel_update"),
};
