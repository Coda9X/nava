import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const svgDir = path.join(rootDir, "node_modules", "@icons-d2", "svg", "svg");
const outFile = path.join(rootDir, "src", "js", "icons.js");

const ICON_MAP = {
  minimize: "minus-broken",
  maximize: "maximize-square-broken",
  restore: "minimize-square-broken",
  window: "window-frame-broken",
  close: "close-broken",
  dashboard: "widget-2-broken",
  playground: "microphone-broken",
  library: "folder-with-files-broken",
  models: "layers-minimalistic-broken",
  settings: "settings-broken",
  theme: "moon-broken",
  refresh: "restart-broken",
  cpu: "cpu-broken",
  ram: "server-minimalistic-broken",
  storage: "database-broken",
  download: "download-minimalistic-broken",
  upload: "upload-minimalistic-broken",
  proxy: "global-broken",
  stats: "chart-2-broken",
  file: "file-audio-broken",
  copy: "copy-broken",
  lock: "lock-broken",
  check: "check-broken",
  info: "info-circle-broken",
  bug: "bug-broken",
  trash: "trash-bin-trash-broken",
  grip: "grip-vertical-broken",
  mic: "microphone-2-broken",
};

function extractInnerSvg(raw) {
  const match = raw.match(/<svg[^>]*>([\s\S]*?)<\/svg>/i);
  if (!match) {
    throw new Error("Invalid SVG markup");
  }
  let inner = match[1].trim();
  const groupMatch = inner.match(/^<g[^>]*>([\s\S]*?)<\/g>$/i);
  if (groupMatch) {
    inner = groupMatch[1].trim();
  }
  inner = inner
    .replace(/stroke="#?[0-9a-fA-F]{3,6}"/g, 'stroke="currentColor"')
    .replace(/fill="#?[0-9a-fA-F]{3,6}"/g, 'fill="currentColor"')
    .replace(/\s+/g, " ")
    .replace(/>\s+</g, "><");
  return inner;
}

const entries = [];
for (const [key, iconName] of Object.entries(ICON_MAP)) {
  const svgPath = path.join(svgDir, `${iconName}.svg`);
  if (!fs.existsSync(svgPath)) {
    throw new Error(`Missing icon file: ${svgPath}`);
  }
  const raw = fs.readFileSync(svgPath, "utf8");
  const inner = extractInnerSvg(raw);
  entries.push(`  ${key}: '${inner.replace(/'/g, "\\'")}',`);
}

const output = `const iconPaths = {\n${entries.join("\n")}\n};\n\nexport function renderIcon(name, extraClass = "") {\n  const paths = iconPaths[name] || "";\n  const classes = extraClass ? \`icon \${extraClass}\` : "icon";\n  return \`<svg class="\${classes}" viewBox="0 0 24 24" aria-hidden="true">\${paths}</svg>\`;\n}\n\nexport function getIconInner(name) {\n  return iconPaths[name] || "";\n}\n`;

fs.writeFileSync(outFile, output, "utf8");
const bytes = Buffer.byteLength(output, "utf8");
console.log(`Generated ${outFile} (${Object.keys(ICON_MAP).length} icons, ${bytes} bytes)`);
