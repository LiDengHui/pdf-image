export function derivedOutputPath(
  file: string,
  suffix = "_cropped.png",
): string {
  const sep = file.includes("\\") ? "\\" : "/";
  const dirEnd = Math.max(file.lastIndexOf("\\"), file.lastIndexOf("/"));
  const dir = dirEnd >= 0 ? file.slice(0, dirEnd) : ".";
  const name = file.split(/[\\/]/).pop() || "image";
  const stem = name.replace(/\.[^.]+$/, "");
  return `${dir}${sep}${stem}${suffix}`;
}
