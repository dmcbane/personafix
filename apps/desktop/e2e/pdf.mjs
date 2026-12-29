import { writeFileSync } from "node:fs";

/** Writes a PDF with invented texts. `pages`: the lines of each, with the size of the letters and the place from the
 * left and from below. `signs`: in ZapfDingbats. `first`: the page that has the label 1, counted from 0; without it there are no labels. */
export function writePdf(file, pages, { first } = {}) {
  const text = (s) => s.replace(/[\\()]/g, "\\$&").replace(/[^\x20-\x7e]/g, "?");
  const labels = first === undefined ? "" : `/PageLabels << /Nums [0 << /S /r >> ${first} << /S /D >>] >>`;
  const kids = pages.map((_, i) => `${4 + i * 2} 0 R`).join(" ");
  const objects = [
    `<< /Type /Catalog /Pages 2 0 R ${labels} >>`,
    `<< /Type /Pages /Kids [${kids}] /Count ${pages.length} >>`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  pages.forEach((lines, i) => {
    const drawn = lines.map(({ size = 12, x = 72, y, say, signs }) => `BT /${signs ? "Z" : "F"} ${size} Tf ${x} ${y} Td (${text(say)}) Tj ET`).join("\n");
    objects.push(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F 3 0 R /Z ${4 + pages.length * 2} 0 R >> >> /Contents ${5 + i * 2} 0 R >>`);
    objects.push(`<< /Length ${drawn.length} >>\nstream\n${drawn}\nendstream`);
  });
  // A font that isn't in the file, and that no system has: it has to come from the app.
  objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /ZapfDingbats >>");
  let out = "%PDF-1.4\n";
  const at = objects.map((o, i) => {
    const start = out.length;
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
    return start;
  });
  const table = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n${at.map((n) => `${String(n).padStart(10, "0")} 00000 n \n`).join("")}`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${table}\n%%EOF\n`;
  writeFileSync(file, out, "latin1");
}
