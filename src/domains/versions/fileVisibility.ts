/** Internal MosaicPlus metadata is committed, but is not part of the document-facing UI. */
export function isInternalAppFile(path: string): boolean {
  const normalized = path.replace(/\\/g, "/").replace(/\/{2,}/g, "/");
  return normalized.split("/").some((segment) => segment.toLowerCase() === ".mosaicplus");
}
