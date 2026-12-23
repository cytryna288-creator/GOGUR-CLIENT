// Creates the administrator key pair. Keep admin.key private and out of git.
import { generateKeyPairSync } from "node:crypto";
import { existsSync, writeFileSync } from "node:fs";

if (existsSync("admin.key")) {
  console.error("admin.key already exists; not overwriting.");
  process.exit(1);
}
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const raw = (key, type) => key.export({ format: "der", type }).subarray(-32).toString("hex");
writeFileSync("admin.key", raw(privateKey, "pkcs8") + "\n", { mode: 0o600 });
console.log("Private key saved to admin.key (back it up, never share it).");
console.log("Build the launcher with:\n  VOXEL_ADMIN_PUBKEY=" + raw(publicKey, "spki"));
