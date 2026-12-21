/**
 * Recovery feature (Issue 5 §5): crash + repair banners and the repair details
 * sheet. Imported once by `main.tsx`; the shell mounts `RecoveryBanners`.
 */
import { registerRecoveryScreens } from "./screens";

registerRecoveryScreens();

export { CrashBanner, RecoveryBanners, RepairBanner } from "./Banners";
export { installErrorReporting } from "./reportErrors";
