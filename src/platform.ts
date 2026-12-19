/** Small platform helpers so shortcuts and labels read naturally on Windows, Linux and macOS. */
export const isMac = /Mac|iPhone|iPad/.test(navigator.userAgent);
export const isWindows = navigator.userAgent.includes("Windows");

/** The modifier key shown in shortcut hints: "⌘" on macOS, "Ctrl+" elsewhere. */
export const MOD = isMac ? "⌘" : "Ctrl+";

/** Name of the system file manager, for "Show in …" menu items. */
export const FILE_MANAGER = isMac ? "Finder" : isWindows ? "Explorer" : "folder";
