export function gigabytes(bytes: number): string {
  return `${(bytes / 1e9).toFixed(1)} GB`;
}

export function fileSize(bytes: number): string {
  if (bytes >= 1e9) return gigabytes(bytes);
  if (bytes >= 1e6) return `${Math.round(bytes / 1e6)} MB`;
  return "less than 1 MB";
}
