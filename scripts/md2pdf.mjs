// Converte documentos Markdown em um único PDF (via HTML + Microsoft Edge headless).
// uso: node scripts/md2pdf.mjs <saida.pdf> "<título>" <arquivo1.md> [arquivo2.md ...]
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
const require = createRequire(path.resolve("apps/desktop/package.json"));
const { marked } = require("marked");

const [, , out, title, ...files] = process.argv;
const css = `
body{font-family:"Segoe UI",Arial,sans-serif;font-size:11pt;color:#111;line-height:1.5;margin:0}
h1{color:#1d4ed8;border-bottom:2px solid #1d4ed8;padding-bottom:4px;page-break-before:always}
h1:first-of-type{page-break-before:avoid}
h2{color:#1e3a8a;margin-top:22px} table{border-collapse:collapse;width:100%;font-size:9.5pt;margin:8px 0}
th,td{border:1px solid #bbb;padding:4px 6px;vertical-align:top} th{background:#eef2ff}
code{background:#f3f4f6;padding:1px 4px;border-radius:3px;font-size:9pt} pre{background:#f3f4f6;padding:8px;white-space:pre-wrap;font-size:8.5pt}
img{max-width:100%;border:1px solid #ccc;margin:6px 0} blockquote{border-left:4px solid #eab308;margin:8px 0;padding:4px 12px;background:#fffbeb}
.cover{height:90vh;display:flex;flex-direction:column;justify-content:center;align-items:center;text-align:center}
.cover h1{border:0;font-size:30pt;page-break-before:avoid}`;
let body = `<div class="cover"><img src="${path.resolve("packages/documentation/brand/logo.svg")}" width="140" style="border:0"><h1>${title}</h1><p>CryptoMiner Hub 1.0.0 · ${new Date().toLocaleDateString("pt-BR")}</p></div>`;
for (const f of files) {
  const dir = path.dirname(path.resolve(f));
  let md = fs.readFileSync(f, "utf8");
  md = md.replace(/\]\((?!https?:)([^)#]+\.(png|svg))\)/g, (_, p) => `](file:///${path.resolve(dir, p).replace(/\\/g, "/")})`);
  let h = marked.parse(md);
  h = h.replace(/src="(?!https?:|file:)([^"]+)"/g, (_, p) => `src="file:///${path.resolve(dir, p).replace(/\\/g, "/")}"`);
  body += h;
}
const html = path.resolve(out.replace(/\.pdf$/, ".html"));
fs.writeFileSync(html, `<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><title>${title}</title><style>${css}</style></head><body>${body}</body></html>`);
const edge = ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Microsoft/Edge/Application/msedge.exe"].find(fs.existsSync);
execFileSync(edge, ["--headless=new", "--disable-gpu", "--no-pdf-header-footer", `--print-to-pdf=${path.resolve(out)}`, `file:///${html.replace(/\\/g, "/")}`], { stdio: "ignore" });
fs.unlinkSync(html);
console.log("PDF:", out, fs.statSync(out).size, "bytes");
