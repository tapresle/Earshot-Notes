export const SOFTWARE_TERMS: readonly string[] = [
  "async",
  "await",
  "nullable",
  "null",
  "boolean",
  "enum",
  "JSON",
  "YAML",
  "API",
  "endpoint",
  "payload",
  "query params",
  "params",
  "webhook",
  "OAuth",
  "localhost",
  "SQL",
  "regex",
  "schema",
  "middleware",
  "cron",
  "git",
  "GitHub",
  "npm",
  "TypeScript",
  "JavaScript",
  "Kubernetes",
  "refactor",
];

export function missingTerms(existing: readonly string[], preset: readonly string[]): string[] {
  const have = new Set(existing.map((term) => term.trim().toLowerCase()));
  return preset.filter((term) => !have.has(term.toLowerCase()));
}
