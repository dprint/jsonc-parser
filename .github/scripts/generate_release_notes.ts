import { generateChangeLog } from "jsr:@dprint/automation@0.17.0";

const version = Deno.args[0];
if (!version) {
  console.error("Usage: generate_release_notes.ts <version>");
  Deno.exit(1);
}

const changelog = await generateChangeLog({
  versionTo: version,
});

const body = changelog.trim().length > 0 ? changelog : "No notable changes.";
console.log(`## Changes\n\n${body}`);
