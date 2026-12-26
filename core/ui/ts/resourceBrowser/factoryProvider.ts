const FACTORY_PROVIDERS = new Set(["built-in", "builtin", "factory", "factory-archives"]);

/** What comes with the app, which has no Edit. IsFactoryProvider in core/src/uiclient/LibraryManager is the same rule. */
export function isFactoryProvider(provider: string | null | undefined): boolean {
  return FACTORY_PROVIDERS.has((provider ?? "").trim().toLowerCase());
}
