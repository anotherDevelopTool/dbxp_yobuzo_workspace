/**
 * Detects whether an environment / profile / org / host string represents Production.
 * Matches common forms like "prod", "production", "yobuzo-prod", "new-prod-readonly", etc.
 */
export function isProdEnv(...values) {
  for (const raw of values) {
    if (!raw) continue;
    const s = String(raw).trim().toLowerCase();
    if (!s) continue;
    if (
      s === "prod" ||
      s === "production" ||
      /(?:^|[-_./\s])prod(?:uction)?(?:$|[-_./\s])/.test(s)
    ) {
      return true;
    }
  }
  return false;
}
